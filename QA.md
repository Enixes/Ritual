# Mac release checklist

Test the **current source build**. The [first Mac alpha](releases/v0.1.0-alpha.1.md) predates the language picker, spoken task commands, Note insights and the new listening panel.

Use a fresh Mac test profile, a disposable Markdown folder and sample material for clippings. Keep private content out of bug reports.

[Build](#build-and-verify) · [Writing](#open-and-write) · [Recovery](#protect-the-writing) · [Ledger](#follow-a-day) · [Voice](#hold-a-thought) · [Insights](#review-note-insights)

## Build and verify

Install the [Mac build tools](docs/development.md). From the repository root, run these commands in one terminal and stop at the first failure.

```sh
npm ci
npm test

checks="$(mktemp -d "${TMPDIR:-/tmp}/ritual-checks.XXXXXX")"
mac=src-tauri/src/mac
xcrun swiftc -swift-version 5 -parse-as-library "$mac/Listening.swift" scripts/test-listening.swift -o "$checks/listening"
xcrun swiftc -swift-version 5 -parse-as-library "$mac/Voice.swift" "$mac/Listening.swift" scripts/test-voice.swift -o "$checks/voice"
xcrun swiftc -swift-version 5 -parse-as-library "$mac/Voice.swift" "$mac/Listening.swift" scripts/test-insights.swift -o "$checks/insights"
"$checks/listening"
"$checks/voice"
"$checks/insights"

npm run tauri build -- --bundles app
app=src-tauri/target/release/bundle/macos/Ritual.app
codesign --verify --deep --strict "$app"
/usr/libexec/PlistBuddy -c 'Print :NSMicrophoneUsageDescription' "$app/Contents/Info.plist"
codesign -d --entitlements - --xml "$app" > "$checks/entitlements.plist"
/usr/libexec/PlistBuddy -c 'Print :com.apple.security.device.audio-input' "$checks/entitlements.plist"
```

- [ ] The repository and native checks pass without recording live audio.
- [ ] Verify the ad hoc signature, microphone usage message and `true` audio input entitlement. Check notarization separately for public distribution.
- [ ] For release, check the version, architecture and ZIP checksum against the [Mac workflow](.github/workflows/macos.yml). Record the commit, macOS version, Mac model and speech language.

Run the optional checks below when available. Record skips separately from passes.

| Command                       | What to look for                                                                                                                                       |
| ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `"$checks/listening" --panel` | In a macOS 26+ desktop session, both simulated confirmations appear. The second capture survives the first dismissal. Look for `Same front app: true`. |
| `"$checks/voice" --speech`    | With English (US) speech assets installed, the first and last words survive transcription.                                                             |
| `"$checks/voice" --mixed`     | With the Lekha voice and Hindi + English model installed, both languages appear in one transcript.                                                     |
| `"$checks/insights" --model`  | With Apple Intelligence ready, the model quotes evidence, distinguishes plans from deadlines, leaves a speculative idea alone and produces a recap.    |

Quit any running copy via **Quit Ritual**, then open the new `Ritual.app` from Finder. Closing the window leaves the previous process and shortcuts running.

## Open and write

- [ ] The signature writes all six letters, dots the i, crosses the t and lands in the setup sidebar. The highlight gets one short marker sound.
- [ ] With **Animate margins** off, preview and replay all three themes. Set the folder and Quick Note shortcut. Quit during setup and verify saved choices on relaunch. Test **Skip setup** and **Writing settings → Open setup…**.
- [ ] Leave voice and insights off. Expect no permission prompts. Select **Start writing**, type during the fade and press Return. Even the first character should reach Today and `Daily/YYYY-MM-DD.md`.
- [ ] Relaunch at narrow and wide sizes. Today takes focus. The signature lands in the sidebar or fades if collapsed. Typing before the highlight skips the remaining motion and sound without losing a character.
- [ ] In light and dark modes, compare the Dock, menu bar, Quick Note and sidebar marks. Check keyboard navigation and contrast. White Paper stays light.
- [ ] Frosted Glass reflects changing backdrops in both windows, even when unfocused. Reduce Transparency makes it solid. Reduce Motion shows finished marks immediately and skips the startup sound.

## Protect the writing

- [ ] An empty **⌘N** draft creates no file. Create two notes headed `# River`. Let the first autosave and press **⌘S** on the second. Expect `River.md` and `River 2.md`. Editing a heading leaves its filename unchanged.
- [ ] Edit one paragraph in a nested note with frontmatter, checkboxes, task annotations, links, fences and mixed LF/CRLF endings. Verify active-line syntax and unchanged bytes elsewhere. Search by filename, path and body with **⌘F**.
- [ ] Switch notes rapidly after typing. Quit with the caret mid-paragraph, the note scrolled and the sidebar collapsed. Relaunch and choose **Resume**. Verify the text, caret, scroll and sidebar. Repeat with the red close button and Dock reopen.
- [ ] In separate external edit conflicts, try **Save as Copy** and **Use Disk Version**. Both preserve the external file. Disconnect the folder during a write, verify draft retention and recover via **Locate folder…**.
- [ ] From another app, press **⌃⌥N**, type and press Escape. Reopen and save with **⌘Return**. Expect one file, focus back in the other app and the main note untouched. Try the menu bar and a new shortcut. Quick Note and sidebar opening stay silent.

## Follow a day

- [ ] Open a folder with at least 1,000 notes. Imported dates appear as estimates without creating past daily pages. Check **Notes**, **Tasks** and search for accidental matches from `.ritual/history/`.
- [ ] Use **Turn into note** on a thought. Command-click the resulting journal link. In **History**, open a writing day, copy the read-only text and choose **Restore as new note**. The original stays intact.
- [ ] Save repeated edits, a Quick Note and later a voice note. Check the journal for one link per note, distinct capture types and no extra entry for generated context. Edit outside the managed block while a note arrives. Both changes should survive leaving the page.
- [ ] In a disposable daily page, remove the `<!-- ritual:day:end -->` marker. Save another note and verify Ritual preserves the damaged page. Restore the marker and choose **Retry**.
- [ ] Check [task filters and search](TASKS.md). Schedule a recurring task, give it a different deadline, open its source and complete it. Verify both dates, completion and next occurrence in Calendar. Verify stale task edits fail after external changes.
- [ ] Test midnight, sleep and a timezone change. Include leap day and year-end in date checks. Verify the last saved version per writing day. Rename a note externally and refocus Ritual to check its link. Remove the live file and open its saved version from Calendar.

## Hold a thought

Follow [voice setup](docs/voice.md) on a supported Mac with macOS 26 or later. Leave **Note insights** off.

- [ ] Choosing a **Speech language** while voice is off triggers no download or permission prompt. Relaunch, verify the selection and enable **Hold to speak**. Switch languages. An interrupted download should leave the previous language usable.
- [ ] Use **Try a disposable thought** for a task command. Expect feedback and no saved task, note, image or audio. Test a conflict with Quick Note, rebind and verify both shortcuts.
- [ ] Leave an edit in Ritual, focus a browser form and hold **⌃⌥Space**. Speak immediately, release and keep typing. Check both ends of the transcript, one file, mic off, browser focus and the original caret and scroll. Repeat offline with installed assets. Try Hindi and English in one hold when available.
- [ ] Vary volume and pause. **Listening** starts with audio. The circle and underline respond to syllables, then settle at **Writing…**. After the write, look for a page beside **Note saved** or a checkmark beside **Task added**. A silent tap creates nothing. Errors and disposable tests show no save confirmation.
- [ ] Start a second capture during the first confirmation. Check all three themes, dark mode, Animate margins off and Reduce Motion. The panel stays still with Reduce Motion and clears without hiding the next capture.
- [ ] With **Include a pointer clipping** on, hold over text or a chart, scroll and move the pointer. The single 480 × 320-point PNG retains the original view and excludes the panel. Open it in Ritual and another Markdown editor. Test all corners, full screen, Retina and a second display. Denying screen access should still save speech.

### Spoken tasks

Enable **Add tasks from spoken commands** and keep Note insights off. Each direct request saves its original transcript and one checkbox.

| Say this                                   | Verify                                                                                             |
| ------------------------------------------ | -------------------------------------------------------------------------------------------------- |
| “Remind me to buy stamps.”                 | One unscheduled task appears in Today under **Added today** and in **Backlog**.                    |
| “Remind me tomorrow to call Mira.”         | Calendar shows a plan for tomorrow.                                                                |
| “Add a task to send the report by Friday.” | Friday is the deadline.                                                                            |
| “I had a task to buy stamps.”              | Only a note appears. Choose **Make task**, edit the wording and open the linked task after saving. |

- [ ] Turn spoken commands off and repeat a direct request. Only the voice note should appear. Re-enable the switch before testing task write failures.

### Recovery and background capture

- [ ] Interrupt transcription or disconnect the vault before release. Relaunch, restore the original folder and choose **Retry**. Expect one note and no remaining recording. Test **Discard** with a separate draft.
- [ ] Block writes to `Daily/` and speak a task command. The transcript survives the failure. Restore access and retry. Confirm exactly one voice note and one checkbox.
- [ ] Close the writing window and test both shortcuts. Enable **Start Ritual at login**, sign out and back in, then check for quiet menu-bar startup and working shortcuts.

## Review note insights

- [ ] Enable **Use Apple Intelligence** with voice off. Check persistence across launch. If the model is unavailable, verify the explanation, **Check again** and ordinary writing.
- [ ] Enable voice and **turn off spoken commands** to isolate model suggestions. Enter “I need to send the draft to Mira by Friday” in Today. Save a speculative idea in Quick Note and dictate “Remind me to call Rahul tomorrow morning.” Check the recap, topics, source links, verbatim quotes, Friday deadline and tomorrow’s plan. Confirm Tasks stays unchanged until approval.
- [ ] Dismiss one suggestion and edit and approve another. Relaunch and verify one Markdown checkbox, the right Calendar date and unchanged prose. Check for duplicate suggestions from previously added spoken tasks. Change a source externally before approval and confirm the stale suggestion cannot write a task.
- [ ] Open or edit a voice note while clipping context is pending. Any generated text should appear separately. Repeat with an external edit and another capture during generation.
- [ ] After midnight, verify yesterday’s recap and that “tomorrow” from yesterday resolves to today. Check a mixed-language thought, an ambiguous date, a long note, frontmatter, fenced code and existing checkboxes. Switch folders and turn insights off mid-review. Previews should clear and approved tasks should stay in the original folder.

Return to the [Ritual overview](README.md) or [report an issue](https://github.com/Enixes/Ritual/issues) with the build, steps, expected result and actual result.
