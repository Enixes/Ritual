# Ritual for Mac

[Download the first Mac alpha](https://github.com/Enixes/Ritual/releases/tag/v0.1.0-alpha.1) · [Installation and known limitations](releases/v0.1.0-alpha.1.md)

Ritual opens to Today, a daily journal of your thoughts, writing, and commitments. Press Return to save a thought, choose Resume to return to your last sentence, or press **⌃⌥N** to write from another app.

## Start writing

On the first launch, choose your writing surface, notes folder, Quick Note shortcut, and optional voice capture, or select **Skip setup** to start with your current settings. You can revisit these choices with **Open setup…** in Writing settings. The first nonempty line names the file. Ritual saves after a short pause and keeps that filename as you edit. The sidebar searches names, paths, and note text. Click **Open Existing Folder…** to work with your own Markdown vault, including nested folders.

The writing settings in the toolbar show the current folder and let you reveal it in Finder or change the Quick Note shortcut. By default, notes live in `~/Library/Application Support/app.ritual.desktop/Notes`. Notes are ordinary UTF-8 files. Dirty drafts and reading positions stay locally in the app's webview storage.

| Shortcut | Action |
| --- | --- |
| ⌘1 / ⌘2 / ⌘3 / ⌘4 | Today / Notes / Tasks / Calendar |
| ⌘N | Start a standalone note |
| ⌘S | Save the current note |
| ⌘F | Search the library |
| ⌘, | Open writing settings |
| ⌃⌥N | Open Quick Note from another app |
| Hold ⌃⌥Space | Speak a thought and release to save it when voice capture is enabled |
| ⌘Return | Save a quick note and return to the previous app |
| Escape | Tuck away the quick draft |

The editor styles Markdown while you write. Move the cursor onto a line to work with its syntax. If a file changes outside Ritual, choose **Save as Copy** to keep your version or **Use Disk Version** to load the external edit.

## Your daily ledger

**Today** brings your timeline, voice clippings, commitments, yesterday’s unfinished work, and reflection together. A thought entered here becomes a timestamped line in `Daily/YYYY-MM-DD.md`. Choose **Turn into note** to move it into a standalone file and leave a link in the journal. Quick Note and voice capture already create standalone files.

**Notes** returns to the previous note, caret, and scroll position. Select **History** to browse writing days, open a read-only version, copy its text, or restore it as a new note. Command-click a generated note link in a daily page to open its source.

**Tasks** finds Markdown checkboxes throughout the vault. Click the task text to edit it, the checkbox to complete it, or the source name to jump to the original line. The [task guide](TASKS.md) covers dates, repeats, and completion history.

**Calendar** shows writing days, plans, deadlines, and completions. Choose a day to read its journal, see a past version, or plan a task. Dates use the Mac’s local calendar. Existing notes get a labeled estimate from frontmatter or file metadata. Importing them does not create historical daily pages.

### What stays in your folder

Ritual updates its links and completions between `<!-- ritual:day:start -->` and `<!-- ritual:day:end -->`. Write your own material outside those markers. If you’re editing that daily note, automatic updates wait until you leave it.

**Earlier text remains in the vault.** The hidden `.ritual/history/` folder contains a catalog and one Markdown version per edited day. A later save on the same day replaces that day’s version. Versions can include text you subsequently deleted. A sync or backup service that includes hidden folders may copy this history. Include it when moving a vault to preserve the date trail. Screenshots are linked separately and are not duplicated in snapshots.

## Hold a thought

On a supported Mac running macOS 26 or later, open **Writing settings → Voice capture** and turn on **Hold to speak**. Allow microphone access and let Ritual prepare the speech language for your Mac. The first download may need an internet connection. Choose **Try a disposable thought** to check the shortcut without saving a note.

Point at something in another app, hold **⌃⌥Space**, speak, and release. A small ink mark responds when the microphone is listening. **Saved** means the Markdown file and any available clipping have reached the selected folder. Closing the writing window keeps both shortcuts available. **Start Ritual at login** opens quietly in the menu bar.

**Include a pointer clipping** is a separate opt-in. It requires Screen Recording access and captures one 480 × 320-point region per hold. The region shifts inward near a display edge. Images live under `Attachments/Ritual/` and use relative Markdown links. Click the preview to open the PNG. Anything visible there, including sensitive text, can become part of the note. If the folder syncs, its images sync with it.

Speech processing stays on the Mac. Ritual saves the transcript first. When supported, Apple Intelligence can add a short Context paragraph using the image or text recognized locally by Vision. A note opened or changed during generation gets a separate suggestion. If transcription or saving fails, use **Retry** or **Discard** above the editor. Pending recordings live in `~/Library/Application Support/app.ritual.desktop/Voice` until saved or discarded. Restore the original notes folder before retrying a failed write.

## Build on a Mac

Install Xcode Command Line Tools with the macOS 26 SDK or later (SDK 27 for image input), Node.js 22.14 or later, and stable Rust. In the project folder run:

```sh
npm ci
npm run tauri dev
```

To test and build the local app:

```sh
npm test
npm run tauri build -- --bundles app
open src-tauri/target/release/bundle/macos/Ritual.app
```

The Mac workflow builds and tests the writing release. The React editor and the Quick Note window share a Rust vault backend through Tauri. The existing Windows compatibility project has its own startup path. [Mac acceptance checks](QA.md) · [Product direction](VISION.md) · [License](LICENSE)

The opening highlight uses one stroke from “1_Highlighter.wav” by 15GPanskaZacekSamuel, trimmed and mixed to mono. [Original recording on Freesound](https://freesound.org/people/15GPanskaZacekSamuel/sounds/461809/) · [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)
