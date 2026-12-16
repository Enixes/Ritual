# Mac writing release checks

Run `npm test`, then `npm run tauri build -- --bundles app`. Launch the resulting Ritual.app from Finder. Use a disposable Markdown folder for the following checks.

1. Start in a fresh profile. Watch the signature land above the setup steps. Preview and replay the marks for all three themes with Animate margins turned off. With Reduce Motion enabled, check that the preview shows the finished mark. Keep or change the folder and set a Quick Note shortcut. Quit before finishing and confirm setup returns with saved choices. Select Start writing and type while setup fades. Press Return and confirm that the first character is saved. Relaunch and verify Today opens with the composer focused. Test Skip setup and reopening setup from Writing settings. On a subsequent launch, type immediately during the opening stroke. Check the first character. Press ⌘N and test autosave, the first-line filename, and the absence of a file for an untouched blank note.
2. Open a folder containing nested notes, frontmatter, task metadata, fenced code, and mixed line endings. Edit one paragraph and compare the original and saved bytes elsewhere in the file.
3. Create two notes with the same first line. Check both files, the suffix, sidebar search, and stable filenames after changing a first line.
4. Put the caret mid-note, scroll, collapse the sidebar, and quit immediately after typing. Reopen, select Resume, and verify the text and session. Repeat with the red close button, the Dock, and in rapid note switching.
5. Modify an open file in another editor. Test both conflict actions. Make the folder temporarily unavailable and check draft recovery and locating the folder. An unsuccessful save must leave the writing recoverable.
6. From another app press ⌃⌥N, type, and press Escape. Reopen, resume, and save with ⌘Return. Verify one file, previous-app focus, and the unchanged selection in Ritual. Test the menu-bar fallback and rebinding to an available shortcut.
7. Quit and relaunch. Watch the centered Ritual signature write all six letters, dot the i, and cross the t. After the periwinkle highlight lands, watch the same signature shrink into the sidebar while the note appears. Check the landing in a narrow and a wide window. With the sidebar collapsed, the signature should fade and the sidebar should stay closed. Listen for one short marker sound at the start of the highlight. Repeat while typing during the pen stroke and with Reduce Motion enabled. Both should show the finished mark immediately and skip the sound.
8. Compare the Dock icon, the sidebar signature, the Quick Note header, and the monochrome menu-bar icon in light and dark mode. Opening Quick Note or revealing the library should leave the launch sound silent. Check sidebar transitions, editor contrast, and keyboard navigation.

9. Select Frosted Glass and move both the library and Quick Note over differently colored windows. Check that their editor and sidebar pick up the changing backdrop, including when unfocused. Enable Reduce Transparency and verify both surfaces become solid.

## Ledger acceptance

1. Import nested Markdown with frontmatter, ordinary checkboxes, code fences, and mixed line endings. Check that estimated dates create no past daily files. Type a thought on Today, promote it, and open the resulting note from the journal. Check its History and restore a version as a separate file.
2. Edit a standalone note rapidly, save a Quick Note and a voice capture, then open the daily file. Check for one link per note, distinct capture types, and no entry for generated context. Edit outside the automatic section while another note arrives. Leave the journal and check that both changes survive.
3. Repeat across local midnight, sleep, a timezone change, a leap day and a year boundary. Check that the last saved version for each writing day remains readable. Rename a note outside Ritual and check the link after refocusing. Delete the note and check that its saved version remains accessible from Calendar.
4. Test all five task filters and search. Create a task for a future date, set a different deadline, complete a recurring task, and open its source. Check that Calendar shows both dates and the completion day. Edit the source externally before submitting a task change and confirm the stale edit fails safely.
5. Break a day marker in a disposable daily page. Save another note, verify the original is safe, then repair the marker and retry. Check the three themes, small windows, Reduce Motion, and a vault with at least 1,000 notes. Confirm snapshots never appear in Notes, Tasks, or search.

## Hold a thought

The native smoke check uses temporary files and requests no microphone or screen permission. Run the last line on a Mac with English (US) speech assets to exercise the first and last words.

```sh
xcrun swiftc -swift-version 5 -parse-as-library src-tauri/src/mac/Voice.swift scripts/test-voice.swift -o "$TMPDIR/ritual-voice-checks"
"$TMPDIR/ritual-voice-checks"
"$TMPDIR/ritual-voice-checks" --speech
```

For live acceptance, use the packaged app on macOS 26 or later with a disposable vault.

1. Skip voice setup. Check that no device permission dialogs appear. Enable Hold to speak in Writing settings and allow the microphone. Try a disposable thought. Verify feedback and no note, image, or audio left behind. Test a conflicting shortcut and rebind both shortcuts.
2. Leave an unsaved sentence in Ritual, then focus a browser form. Hold ⌃⌥Space and speak immediately. Release after the final word and continue typing in the form. Check both ends of the transcript, one file, unchanged focus, and the original caret and scroll in Ritual. Test a silent tap and two successive holds. Verify that the microphone indicator turns off after release.
3. Enable pointer clipping. Test a chart and text, then scroll and move the mouse while talking. Verify one crop at the starting point, no ink panel in the image, correct scale, and an operable relative link in Ritual and another Markdown editor. Repeat on a second display, near an edge, in full screen, in all three themes, and with Reduce Motion.
4. Disable Apple Intelligence and try offline with assets installed. Deny screen permission and check for a transcript alone. With Apple Intelligence available, open and edit the new note while context is pending. Check that the suggestion remains separate. Repeat with an external edit.
5. Interrupt transcription and reopen, or disconnect the vault before release. Confirm the local recovery draft survives relaunch. Restore the original folder, retry, and verify one note and no leftover audio. Also try Discard. Close the writing window and repeat a capture. Opt in to login, sign out and in, and check for quiet startup and working shortcuts.
