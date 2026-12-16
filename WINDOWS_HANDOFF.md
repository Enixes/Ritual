# Windows compatibility

macOS is the primary writing release. The Windows compatibility build retains the existing task, capture, and archive workflows. Its runtime starts in `src-tauri/src/windows.rs`, uses Windows UI Automation and DPAPI, and bundles through the Windows-specific Tauri configuration.

On Windows, run the repository tests and build with `npm run tauri build -- --bundles nsis`. The Windows compatibility workflow checks the installer separately from the Mac release.
