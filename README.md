<p align="center">
  <img src="src-tauri/icons/icon.png" width="96" alt="">
</p>

<h1 align="center">Ritual for Mac</h1>

<p align="center">
  A Markdown notebook for the thought you just had and the day it belongs to.
</p>

<p align="center">
  <a href="https://github.com/Enixes/Ritual/releases/tag/v0.1.0-alpha.1"><strong>Download the Mac alpha</strong></a> ·
  <a href="docs/guide.md">Take a tour</a> ·
  <a href="docs/voice.md">Try voice capture</a> ·
  <a href="#build-on-a-mac">Build from source</a>
</p>

Write a line in **Today**, press **⌃⌥N** from another app, or hold **⌃⌥Space** and speak. Ritual keeps your notes, tasks and daily journal in one folder of ordinary Markdown files. Come back by date, even when you’ve forgotten the title.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/today-dark.png">
  <img src="docs/screenshots/today.png" alt="Today in Ritual. Notes for a Saturday sound walk sit beside a checklist, with a link to resume The city before breakfast.">
</picture>

> [!NOTE]
> **Which version should I use?** The [Apple silicon alpha](releases/v0.1.0-alpha.1.md) includes writing, Quick Note, voice capture, Tasks and Calendar. It’s ad hoc signed and hasn’t been notarized by Apple, so macOS may block it. **Build the current source** for the speech language picker, spoken task commands, Note insights and the new listening animation. The screenshots show that build with sample notes.

## From one line to a Saturday plan

You’re planning a sound walk. What does the neighbourhood sound like before breakfast?

**Catch a detail.** In **Today** (⌘1), type _The milk bottles clink in pairs. Start the piece there._ Press **Return**. The line gets a timestamp in the day’s journal. Choose **Turn into note** when you want a whole page. A link stays behind.

**Sketch the route.** Press **⌘N** to start _The city before breakfast_. The first line names the file. The editor shows Markdown syntax on the line you’re working on and styles the rest as you write. **Resume** takes you back to the sentence you left.

**Pack for Saturday.** Write `- [ ] Charge the recorder` in the note. Open **Tasks** (⌘3), find it in **Backlog** and schedule it for Friday. Open **Calendar** (⌘4) to see it beside Friday’s writing. Check it off and Ritual updates the original line.

[Walk through your first day](docs/guide.md) · [See how dates and repeats work](TASKS.md)

## Hold a thought

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/screenshots/listening.png">
    <img src="docs/screenshots/listening.gif" width="690" alt="The ink circle around Ritual’s handwritten r responds to speech, then becomes a page or a checked box. Shown in Warm Paper, Frosted Glass and White Paper.">
  </picture>
</p>

Point at something, hold **⌃⌥Space**, speak and release. The ink beside your pointer responds to your voice. Ritual saves the transcript, optionally with one clipping of what you pointed at. Your browser keeps focus.

- **“Remind me to ask Mira for headphones tomorrow.”** Ritual saves your words and adds a scheduled task. Direct English commands work without Apple Intelligence.
- **“We should ask the baker tomorrow if we can record.”** Ritual saves a note. Choose **Make task** in Today, or review a suggestion if you’ve enabled **Note insights**.

Voice and insights are separate opt-ins on supported Macs running macOS 26 or later. Apple’s on-device model can summarize recent writing and suggest tasks from typed or spoken notes. Each suggestion includes the words it came from.

[Set up voice and insights](docs/voice.md) · [Try Hindi + English](docs/voice.md#speak-hindi-and-english-together) · [Find a missing task](docs/voice.md#i-spoke-a-note-where-is-my-task)

## Take your writing with you

Choose **Open Existing Folder…** to use an existing Markdown folder or start with Ritual’s local one. **Writing settings → Reveal in Finder** shows the files. No account is required.

While trying the alpha, start with a copy of your notes. Ritual writes daily pages and updates checkboxes in place. The hidden `.ritual/history/` folder can retain text you later delete. If you sync the folder, that history and any pointer clippings may travel with it.

[Folder layout, backups and recovery](docs/guide.md#inside-your-notes-folder) · [Keyboard shortcuts](docs/guide.md#keyboard-shortcuts)

## Build on a Mac

Use Node.js 22.14 or later, stable Rust and Xcode or Command Line Tools with the macOS 26 SDK or later. Quit any other copy of Ritual from the menu bar first. Closing the writing window leaves the app running.

Run these commands from the repository root.

```sh
npm ci
npm run tauri build -- --bundles app
open src-tauri/target/release/bundle/macos/Ritual.app
```

[Development guide](docs/development.md) · [Mac release checklist](QA.md) · [Product direction](VISION.md) · [Windows compatibility](WINDOWS_HANDOFF.md)

## Feedback and credits

[Report an issue](https://github.com/Enixes/Ritual/issues) with your macOS version, build or commit, and steps to reproduce it. Please use sample text and keep private clippings out of reports.

Ritual is licensed under the [Mozilla Public License 2.0](LICENSE). The opening marker sound uses one stroke from [1_Highlighter.wav by 15GPanskaZacekSamuel](https://freesound.org/people/15GPanskaZacekSamuel/sounds/461809/), trimmed and mixed to mono under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
