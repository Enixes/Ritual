# Ritual v0.1

Ritual is a Windows-first, local personal context ledger and Markdown companion. Press a global shortcut to capture the foreground window, find it later, and promote the evidence into a note in your own vault.

## Build

Requirements: Windows 10 or 11, Rust stable with the MSVC target, Node.js 20+, Tauri 2 Windows prerequisites, and Tesseract 5 for OCR. Ritual looks on `PATH` and in the standard `Program Files/Tesseract-OCR` location. OCR is optional at runtime; screenshot, metadata, UI Automation extraction, and all other flows work without it. Settings shows whether local OCR is available.

```powershell
npm install
npm run tauri dev
```

For an installer: `npm run tauri build`. On Windows, the app uses WebView2 through Tauri.

## First run

1. Open **Settings**, choose an existing Markdown vault, and set app permissions. Unknown apps default to **Ask**.
   If Windows has already claimed a shortcut, Ritual stays open and shows a banner so you can change it.
2. Press `Ctrl+Shift+Space` while another window is active. Review and save the capture. The capture shortcut can be changed in Settings.
   A small floating confirmation offers **Annotate**, **Open**, and **Delete** without requiring the main window to be in front.
3. Use `Ctrl+Alt+Space` for global search, or search from the main app. Choose **All**, **Recall**, or **Knowledge**.
   Search also accepts `app:edge`, `before:2026-10-03`, and `after:2026-10-01` filters.
4. Open a capture in Inbox, annotate it, and promote or link it to a note.
5. Today shows captures in time order. `Daily/YYYY-MM-DD.md` in the vault contains a generated ledger section.

Closing the main window leaves Ritual in the system tray so its global shortcuts keep working. The tray menu can reopen the window, pause or resume capture, or quit.

Region capture is available from the app toolbar. Drag across the preview of the foreground window and save the selection. The selection is cropped before it enters the archive.

## Architecture

- `src-tauri/src/platform.rs`: Windows foreground window screenshot and bounded best-effort UI Automation text.
- `src-tauri/src/crypto.rs`: AES-256-GCM file encryption; the archive key is wrapped with Windows DPAPI. Startup fails if protection fails. There is no plaintext archive mode.
- `src-tauri/src/store.rs`: encrypted records, PNG blobs, derivatives, settings, and a token index with prefix search. The index is decrypted only in memory and rebuilt from encrypted records and derivatives after mutations.
- `src-tauri/src/knowledge.rs`: existing Markdown vault access, note writing, and deterministic daily ledger projection.
- `src-tauri/src/export.rs`: portable, user-requested plaintext export with a manifest written last.
- `src-tauri/src/lib.rs`: typed commands and capture workflow.
- `src/`: React interface.

The main archive and index are in the Windows per-user app data folder. The chosen Markdown vault is intentionally ordinary Markdown and remains under the user's control.

The archive holds an exclusive process lock while Ritual runs, so a second instance cannot write to the same files.

## Security and privacy

All saved captures, screenshot bytes, UIA/OCR text, settings, and search content are encrypted with AES-256-GCM. File paths are authenticated as associated data. Windows DPAPI protects the random archive key for the current user. The app has no network feature and the interface loads no remote assets. No screenshot or OCR plaintext is staged in a temporary file.

DPAPI does not protect against malware already running as the same Windows user. Deletion removes the record, media, derivatives, and index entry and regenerates the daily ledger; filesystem snapshots or SSD wear leveling can retain old encrypted bytes. A user-requested export is plaintext by design and should be stored accordingly.

UI Automation is bounded and best effort. Password elements are skipped where UIA marks them as such. Some apps expose no useful text. Tesseract OCR runs asynchronously when installed locally; the current installer does not bundle it. Capture succeeds if OCR is unavailable.

Ritual refuses a capture when Windows cannot identify the foreground executable, because it cannot apply that app's Allow/Ask/Deny policy reliably.

## Test

```powershell
npm run build
cd src-tauri
cargo test
```

The Rust tests check authenticated encryption, encrypted search, deletion, and byte-stable ledger projection. The full capture acceptance path needs a Windows desktop and is not testable on Linux.

## Scope

v0.1 excludes continuous recording, audio, video, clipboard watching, AI, embeddings, semantic search, agents, plugins, MCP, sync, mobile, integrations, and long-term biography views.

See [EXPORT.md](EXPORT.md) for the portable export schema.
