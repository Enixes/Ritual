# Windows compatibility

[**Ritual for Mac**](README.md) is the primary release. The [Mac guide](docs/guide.md) covers Today, Quick Note, voice capture and the Markdown folder.

The Windows build has its own workspace with **Tasks**, **Calendar**, **Notes** and a capture **Inbox**. It shares the Markdown checkbox format with the Mac app. Voice capture and Apple Intelligence are Mac features.

## Capture a window or region

| Windows default    | Action                               |
| ------------------ | ------------------------------------ |
| `Ctrl+Shift+Space` | Capture the active window            |
| `Ctrl+Shift+R`     | Select a region of the active window |
| `Ctrl+Alt+Space`   | Open search                          |

For a new app, Ritual defaults to **Ask**. Check the screenshot, then choose **Save capture** or **Cancel**. Set **Allow**, **Ask** or **Deny** for each app under **Settings → App permissions**. Use the tray menu to pause or resume capture across all apps.

In **Inbox**, add an annotation or link a capture to a note. Full-window captures can include accessibility text from Windows UI Automation. For local OCR, install Tesseract 5 with English language data and choose **Settings → Local OCR → Check again**.

## Know where the files go

- **Capture archive.** Ritual encrypts screenshots, records and extracted text in its app data folder. Windows DPAPI protects the archive key.
- **Markdown vault.** Choose a folder under **Settings → Markdown vault**. Notes are plaintext. Daily pages can include app names, window titles, annotations and links to capture IDs.
- **Portable copy.** [Export your data](EXPORT.md) writes plaintext files, including screenshots. To move notes to a Mac, copy the vault and use **Open Existing Folder…** there. Keep the export for any screenshots referenced by `[[ritual:capture:…]]` links.

## Build the Windows installer

Run these commands from the repository root on Windows with Node.js 22, stable Rust and the Windows build tools for Tauri.

```powershell
npm ci
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles nsis
```

The [Windows workflow](.github/workflows/windows.yml) uploads `src-tauri/target/release/bundle/nsis/*.exe` as the `ritual-windows-installer` artifact. The [Windows entry point](src-tauri/src/windows.rs) and [installer configuration](src-tauri/tauri.windows.conf.json) are separate from the Mac release.
