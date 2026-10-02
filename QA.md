# Windows acceptance run

Run on a fresh Windows 10/11 user profile with Tesseract 5 installed on `PATH` for the OCR check.

1. Launch Ritual, choose an existing Markdown vault, and confirm `Ctrl+Shift+Space` and `Ctrl+Alt+Space` register. Set one test app to **Allow** and another to **Deny**.
   Close the main window, reopen it from the tray, and verify the shortcuts still work while it is hidden. Pause and resume from the tray.
2. Capture the allowed app with the global shortcut. Confirm the original screenshot, app name, window title, timestamp, and bounds in the inspector. Confirm the denied app creates no record. Pause capture and confirm the shortcut saves nothing.
   While the main window is hidden, check the floating confirmation's **Open**, **Annotate**, and **Delete** actions, then let another confirmation dismiss itself after 15 seconds.
3. Capture a selected region from the toolbar. Confirm the saved screenshot contains only the selected area and its bounds and `capture_type` are correct.
4. Confirm Settings reports Tesseract as available. Put distinct visible text on screen, capture it, and wait for OCR. Search for that text under **Recall** and inspect the OCR provenance. Repeat with an app that exposes UI Automation text.
5. Search from the main app and the global overlay with **All**, **Recall**, and **Knowledge**. Check `app:`, `before:`, and `after:` filters.
6. Annotate a capture, promote it into a note, edit and save Markdown, follow its `[[ritual:capture:<id>]]` link, and link another capture to an existing note.
7. Open Today and `Daily/YYYY-MM-DD.md`. Confirm ordering, annotation, and byte-for-byte stable regeneration when no records change.
8. Quit and restart offline. Confirm all records and notes remain available. Delete one capture, restart, and confirm its record, image, extracted text, search result, and daily ledger entry are gone.
9. Export. Inspect `manifest.json`, compare a media file's SHA-256 with its record, and open the exported Markdown independently of Ritual.
10. Inspect Ritual's app data folder while captures exist. Records, media, derivatives, settings, and the search index should be `.enc` files; the archive key should be DPAPI wrapped. No readable screenshot or extracted text should be present there.

The Linux build validates the shared Rust core and frontend. Native capture, DPAPI, global shortcuts, installer, and OCR need this Windows pass before release.
