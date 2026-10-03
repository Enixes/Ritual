# Linux v0.1 acceptance run

Run on both X11 and Hyprland Wayland with ImageMagick or `grim` installed respectively. Also run on GNOME and KDE Wayland when their Screenshot portal advertises the version 3 Active Window target. Those sessions require Python 3 with PyGObject/AT-SPI to identify the focused app. Install Tesseract 5 for the OCR check.

1. Launch with an empty app data folder. Create an archive passphrase, quit, relaunch, and verify the archive remains locked until the correct passphrase is entered. A wrong passphrase must reveal no records.
2. Choose an existing Markdown vault. Set one test app to **Allow** and another to **Deny**; leave a third at the default **Ask**. Verify the capture, region, and search global shortcuts, including the Wayland portal permission prompt where applicable. Close and reopen the main window from the tray, then pause and resume capture.
3. Capture the allowed app. Verify screenshot, app, title, timestamp, and bounds. The denied app and paused state must create no record. The Ask flow must show a preview before saving. Try the floating confirmation's Open, Annotate, and Delete actions.
4. Press the region shortcut while another app is active. Drag a selection and confirm the animated outline follows it; cancel with Escape and verify no record appears. Repeat using arrow keys to move and Shift + arrow keys to resize, then save with Enter. Confirm the screenshot contains only that region and the saved bounds and type are correct. Verify reduced-motion preference stops the animation.
5. Confirm Tesseract availability in Settings. Capture distinct visible text, wait for OCR, search for it under Recall, and inspect the derived artifact. Repeat with an app that exposes AT-SPI text if available.
6. Search in the app and global overlay under All, Recall, and Knowledge. Check `app:`, `before:`, and `after:` filters.
   In the main app, use `/` or Ctrl K to search, arrow keys to choose a result, and Enter to open it. Use `1`/`2`/`3` for the primary views, `J`/`K` for list navigation, and `?` for the keyboard guide. Confirm typing in the note editor does not trigger navigation shortcuts.
7. Annotate and promote a capture, edit and save Markdown, follow its `[[ritual:capture:<id>]]` link, and link another capture to an existing note.
8. Open Today and `Daily/YYYY-MM-DD.md`; check ordering, annotation, and byte-stable regeneration when records have not changed.
9. Restart offline. Delete a capture, restart again, and check that record, image, text derivatives, search result, and daily ledger entry are gone.
10. Export. Inspect the manifest and compare a screenshot SHA-256 with its record. Open exported Markdown independently of Ritual.
11. Inspect the app data folder: records, media, derivatives, settings, and index are `.enc` files. `archive.key.argon2` contains salt and an encrypted check, not plaintext capture data. Confirm no readable screenshot or extracted text was staged there.

For portal-backed Wayland, verify that the first permission prompt either produces the correct app and window or fails without saving. Retry after permission is granted. Confirm the portal's temporary screenshot is removed after capture. If the portal lacks Active Window or AT-SPI cannot identify the focused app, capture must stop with an error and save no record. GNOME and KDE Wayland are release gaps until this run passes on both desktops.
