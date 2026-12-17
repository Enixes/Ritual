# Your first day with Ritual

[← Ritual for Mac](../README.md) · [Shortcuts](#keyboard-shortcuts) · [Files and backups](#inside-your-notes-folder) · [Recovery](#recover-your-writing)

Start with a sentence and give it room to grow. This tour follows a plan to record the sounds of a neighbourhood before breakfast. You can try it with nothing more than a keyboard and an empty folder.

The pictures use sample writing in the current Mac build. The [first alpha](../releases/v0.1.0-alpha.1.md) includes the writing and planning steps. Its setup ends with Voice capture.

## Make a little space

On first launch, the handwritten signature settles into the setup sidebar. Choose **Skip setup** to keep your current settings. To revisit any step, press **⌘,** for Writing settings and choose **Open setup…**.

![Ritual setup showing the three writing surfaces and a handwritten underline preview](screenshots/setup.png)

1. **Appearance** lets you preview Warm Paper, Frosted Glass and White Paper. Warm Paper and Frosted Glass follow your Mac’s light or dark appearance. White Paper keeps blue ink on white. Turn **Animate margins** off for quieter pages.
2. **Notes folder** starts with a local folder. Choose **Open Existing Folder…** to work directly in a Markdown folder, including its subfolders. For a first run with an existing library, use a copy.
3. **Quick Note** sets the shortcut you’ll use from other apps. The default is **⌃⌥N**.
4. **Voice capture** lets you [try a disposable recording](voice.md#try-it-without-saving). You can skip this step and keep writing with the keyboard.
5. **Note insights** offers [optional summaries and task suggestions](voice.md#review-note-insights). This step is new since the first alpha.

Choose **Start writing**. On later launches you can type through the signature. macOS **Reduce Motion** skips the opening animation and marker sound. **Reduce Transparency** gives Frosted Glass a solid background.

## Start in Today

Press **⌘1**. In **What’s on your mind?**, write _The milk bottles clink in pairs. Start the piece there._ Press **Return**.

The line appears under **On your mind**. Open **Daily note** to see its timestamp in `Daily/YYYY-MM-DD.md`. If you want more space, return to **Today** and choose **Turn into note**. Ritual moves the thought into a separate file and leaves a link in the journal. In the editor, Command-click the generated link to follow it.

## Give a thought its own page

Press **⌘N** and paste this into a fresh note.

```md
# The city before breakfast

The first sound is always the milk bottles. Two soft clinks, a pause, and then a bicycle bell somewhere down the lane.

What would a map of this neighbourhood look like if you could only _listen_ to it?

## Saturday’s sound walk

Start at the flower market before the shutters go up. Walk toward the river. Leave a minute of quiet between recordings.

- [x] Trace the route on paper
- [ ] Charge the recorder
- [ ] Ask Mira to bring spare headphones
```

![A White Paper note with a serif heading, an italic word and three Markdown checkboxes](screenshots/notes.png)

Move the cursor between lines to reveal the Markdown underneath the heading, emphasis and checkboxes. Frontmatter, links, code fences and task annotations stay in the source. Collapse the sidebar with the button beside the toolbar title.

- **Naming** happens on the first save. Ritual uses the first nonempty line, strips leading heading marks and shortens the filename if needed. You’ll get `The city before breakfast.md`, then `The city before breakfast 2.md` for a second note with the same title. Editing the heading later leaves the filename alone.
- **Saving** happens after a short pause and before switching notes, closing the writing window or quitting. Press **⌘S** to save immediately. A blank new page creates no file.
- **Finding your place** starts with **Resume** in Today or **⌘2** for Notes. Ritual remembers the caret, scroll position and sidebar. Press **⌘F** to search filenames, paths and note text.

## Catch an idea from another app

While looking at a map, press **⌃⌥N**. Write a line, then try **Escape**. The next time you open Quick Note in this folder, your draft is waiting.

<p align="center"><img src="screenshots/quick.png" width="500" alt="Quick Note with a draft titled A map you can listen to and the Save note button"></p>

Press **⌘Return** to save a standalone note and return to the previous app. It appears in the library and Today. Your main note keeps its place.

Closing the writing window leaves Ritual in the menu bar. Click the handwritten **r** for **Quick Note**, **Open Ritual** or **Quit Ritual**. To keep both shortcuts available after login, enable **Writing settings → Voice capture → Start Ritual at login**. You can leave the microphone off.

## Make a plan and look back

1. Press **⌘3**, choose **Backlog** and click _Charge the recorder_. Set **Scheduled** to the day before the walk and choose **Save**.
2. Press **⌘4** and choose that day. The dot marks thoughts, the square marks a plan or deadline, and the check marks completed work. Choose **Add task** to plan something else for the selected day.
3. Check off the task in Ritual. Open its source link to see the updated checkbox in the original note. The completion belongs to the day you actually finished it.

![December in Calendar with a selected Thursday, its thoughts and the tasks scheduled for that day](screenshots/calendar.png)

Back in **Today**, **Looking back** links to yesterday and surfaces unfinished work. Open **Reflection**, write one thing you want to remember and choose **Save reflection**. You can revisit the day from Calendar.

[Explore task filters, deadlines and repeat rules →](../TASKS.md)

## Inside your notes folder

Open **Writing settings → Reveal in Finder**. The default folder is `~/Library/Application Support/app.ritual.desktop/Notes`. Ritual calls the selected folder your _vault_. These are ordinary UTF-8 Markdown files and PNGs, readable by other applications.

```text
Field notes/
├── The city before breakfast.md
├── A map you can listen to.md
├── Walks/
│   └── The flower market.md
├── Daily/
│   └── 2026-12-17.md
├── Attachments/
│   └── Ritual/
│       └── <capture-id>.png
└── .ritual/
    └── history/
        ├── catalog.json
        └── <note-id>/
            └── 2026-12-17.md
```

**Daily pages** use the Mac’s local calendar. The journal gathers thoughts, tasks, links and reflections. If you edit a daily page by hand, keep your own writing outside the block between `<!-- ritual:day:start -->` and `<!-- ritual:day:end -->`. Ritual updates the links and completions there when you leave the page.

**History** keeps one version per note per edited day. A later save that day replaces that day’s version. Opening an existing folder leaves past daily pages alone.

**Estimated dates** help place existing files on the calendar. Ritual looks for a date such as `2026-12-17` in the frontmatter fields `created`, `date`, `created_at` or `createdAt`. Otherwise it uses the file’s creation date, falling back to its modification date. An estimate has no saved version of the earlier text.

**Backups** should include the whole folder. Save your drafts first, then copy the folder with its original structure. Keep `Attachments/Ritual/` for relative image links and the hidden `.ritual/history/` for the date trail. History stores Markdown, so restoring an older version won’t bring back a missing PNG.

> [!IMPORTANT]
> Earlier versions can contain passages or entire notes you’ve deleted. A sync or backup service may copy hidden history and clippings. To share one note, inspect its contents and send only the file and attachments you intend to share.

**Local app data** lives separately. Ritual keeps settings in `writing.json` alongside the default Notes folder. Unsaved text and reading positions use local app storage. Pending [voice drafts](voice.md#recover-a-spoken-thought) use a separate `Voice/` folder. Copying a vault to another Mac carries the saved files.

## Recover your writing

| What happened                   | What to do                                                                                                                                                         |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Another editor changed the file | Choose **Save as Copy** to keep both versions. **Use Disk Version** replaces your local edits with the file on disk.                                               |
| You need an earlier passage     | Open the note, choose **History** and select a day. Use **Copy text** or **Restore as new note**. The original stays in place.                                     |
| A note was moved or removed     | Search the library by a phrase. For an older version, open its writing day in **Calendar** and choose **Saved version**.                                           |
| The folder is unavailable       | Reconnect the drive or choose **Locate folder…**. Ritual can save pending editor text as a new file in the chosen folder. A voice retry needs the original folder. |
| You see **Draft retained**      | Fix the save error and press **⌘S**. A pending editor draft can reopen directly in Notes. Keep a separate copy if local recovery storage is full.                  |
| You see **History pending**     | Check that the folder is writable and the daily markers are intact, then choose **Retry**.                                                                         |

## Keyboard shortcuts

**⌘** Command · **⌃** Control · **⌥** Option

| Where                           | Keys                              | Action                              |
| ------------------------------- | --------------------------------- | ----------------------------------- |
| Any app while Ritual is running | **⌃⌥N**                           | Open Quick Note                     |
| Any app with voice enabled      | **Hold ⌃⌥Space**                  | Speak and release to save           |
| Quick Note                      | **⌘Return** or **⌘S**             | Save and return to the previous app |
| Quick Note                      | **Escape**                        | Tuck the draft away                 |
| Today’s thought field           | **Return**                        | Add a timestamped thought           |
| Main window                     | **⌘1** · **⌘2** · **⌘3** · **⌘4** | Today · Notes · Tasks · Calendar    |
| Main window                     | **⌘N** · **⌘S**                   | Start a note · Save now             |
| Main window                     | **⌘F**                            | Search the library                  |
| Main window                     | **⌘O**                            | Open an existing folder             |
| Main window                     | **⌘,**                            | Toggle Writing settings             |

For a shortcut conflict, edit **Quick Note shortcut** in Writing settings and choose **Apply shortcut**. For voice, use **Change shortcut**. Choose a different combination for each.

[Voice capture and Note insights](voice.md) · [Tasks](../TASKS.md) · [Build on a Mac](development.md)
