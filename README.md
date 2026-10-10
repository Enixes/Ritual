# Ritual v0.1

Ritual is a Linux-first, local daily task and Markdown companion. Open an existing vault, plan today's work, review what you accomplished, and use notes and selected screen captures as context. macOS and Windows are planned after the Linux release.

Ritual's source code is licensed under [MPL-2.0](LICENSE). Third-party dependencies retain their own licenses.

The keyboard-first interaction direction and evidence-backed question flow are described in [VISION.md](VISION.md).

## Linux support and build

The Linux capture backends are **X11** and **Hyprland Wayland**. On X11, Ritual uses EWMH window identity and ImageMagick `import`; on Hyprland it uses `hyprctl` and `grim`. KDE Wayland uses AT-SPI identity and [Spectacle's active-window mode](https://github.com/KDE/spectacle/blob/master/src/CommandLineOptions.h). GNOME Wayland attempts [GNOME Shell's focused-window screenshot method](https://github.com/GNOME/gnome-shell/blob/main/data/dbus-interfaces/org.gnome.Shell.Screenshot.xml), then a Screenshot portal with the version 3 **Active Window** target. Both desktop tools stage screenshots in private memory-backed storage. Ritual refuses capture if identity is unavailable, dimensions differ, or the active window changes. The current [GNOME](https://github.com/GNOME/xdg-desktop-portal-gnome/blob/main/src/screenshot.c) and [KDE](https://github.com/KDE/xdg-desktop-portal-kde/blob/master/src/screenshot.h) screenshot backends implement version 2. GNOME Shell may also deny its direct screenshot method, so GNOME Wayland remains a release gap; KDE also needs a live acceptance run. In a Wayland session, Ritual prefers a native Wayland window even when GTK defaults to X11. Wayland shortcuts use the desktop's GlobalShortcuts portal and may require its permission prompt. X11 shortcuts use Tauri's global shortcut plugin.

Install Node.js 20+, stable Rust, the [Tauri 2 Linux prerequisites](https://v2.tauri.app/start/prerequisites/), and either ImageMagick (`import`) for X11, `hyprctl` and `grim` for Hyprland, Spectacle for KDE Wayland, or `gdbus` for GNOME Wayland. Non-Hyprland Wayland capture requires Python 3 with PyGObject/AT-SPI for active-window identity. KDE and GNOME also require `/dev/shm` for private screenshot staging. Install Tesseract 5 for optional local OCR; AT-SPI text extraction is optional on X11 and Hyprland. The portal may ask for screenshot permission.

```sh
npm ci
npm run tauri dev
```

`npm run tauri build` produces an AppImage. The archive and encrypted search index are stored in the per-user application data folder. The selected vault remains ordinary Markdown in its chosen location.

## First run

1. Create a passphrase of at least 12 characters. Ritual asks for it at every launch. There is no plaintext archive mode or password recovery; keep the passphrase safe.
2. Open **Settings** and choose an existing Markdown vault. After unlock, **Tasks** is the home view. Ritual reads checkboxes throughout that vault; undated tasks appear in Backlog. Press `N` to add a task, `J`/`K` to move, and Space to complete the selected task. The detail panel supports scheduled and due dates, priority, recurrence, and links to notes or captures. See [TASKS.md](TASKS.md) for the Markdown format.
3. Review yesterday's completed tasks and highlights on the dashboard, then write an improvement focus for tomorrow. Open **Calendar** to see dated tasks with their daily and linked notes.
4. Unknown applications default to **Ask** for capture. Set individual apps to Allow, Ask, or Deny. Press `Ctrl+Shift+Space` while another window is active to capture it, or `Ctrl+Shift+R` to select a region: drag across the preview or adjust the subtle highlighted area with arrows, then press Enter. Both shortcuts are configurable. Settings shows whether each desktop shortcut is pending, bound, denied, or unavailable and has a Rebind action.
5. Search from the main app or press `Ctrl+Alt+Space` for the global overlay. Use **All**, **Recall**, or **Knowledge**; tasks have direct results in All and Knowledge. `app:`, `before:`, and `after:` filters are supported.
6. Open a capture in Inbox. Press `E` to annotate, `P` to promote it into a new Markdown note, `L` to link an existing note, or `Delete` to remove it after confirmation. `Ctrl+S` saves an annotation or note. In Notes, press `N` to create a note. Switching views saves a changed Markdown draft before navigation. The capture ledger remains in `Daily/YYYY-MM-DD.md`.

Closing the main window leaves Ritual in the tray. The tray can reopen the window, pause or resume capture, or quit.

## Security and architecture

Records, screenshots, accessibility/OCR text, settings, and the search index are AES-256-GCM encrypted. File paths are authenticated as associated data. On Linux, Argon2id derives the archive key from the passphrase; the key check stores only an authenticated encrypted marker and salt. Ritual refuses to capture while locked or when the active executable cannot be identified. X11 and Hyprland screenshot bytes move through pipes without plaintext staging files. On other Wayland desktops, the operating system's Screenshot portal can write a plaintext PNG before returning its file URI; Ritual reads and removes that file before saving an encrypted record. A requested export is intentionally plaintext.

- `src-tauri/src/platform.rs`: active-window identity, screenshot, and bounded accessibility extraction.
- `src-tauri/src/crypto.rs`: authenticated encryption and Linux passphrase derivation.
- `src-tauri/src/store.rs`: encrypted archive, derivatives, settings, and search index.
- `src-tauri/src/knowledge.rs`: vault access and deterministic daily projection.
- `src-tauri/src/export.rs`: portable export with a manifest written last.
- `src-tauri/src/lib.rs`: capture workflow, policy checks, commands, and shortcuts.
- `src/`: React interface.

Deletion removes the record, media, derivatives, and index entry and regenerates the daily ledger. Existing filesystem snapshots and SSD wear leveling can retain old encrypted bytes. OCR runs asynchronously and does not prevent a capture when unavailable. The local archive has an exclusive process lock.

## Tests

```sh
npm run build
cd src-tauri
cargo test --locked
xvfb-run -a env -u WAYLAND_DISPLAY -u HYPRLAND_INSTANCE_SIGNATURE cargo test --locked x11_active_window_capture_preserves_identity_and_bounds -- --ignored
```

The X11 test needs Xvfb, ImageMagick, and xauth. The Hyprland live capture test is also available with `cargo test --locked active_window_capture_stays_in_memory_and_has_matching_metadata -- --ignored` in an active Hyprland session. The same live test can run on a Wayland desktop whose Screenshot portal advertises Active Window. See [QA.md](QA.md) for the complete manual acceptance run and [EXPORT.md](EXPORT.md) for the export schema.

## Scope

This release excludes continuous recording, audio, video, clipboard watching, AI, embeddings, semantic search, agents, plugins, MCP, sync, mobile, external calendar connections, time blocking, and biography views.
