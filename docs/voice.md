# Hold a thought

[← Ritual for Mac](../README.md) · [Voice setup](#try-it-without-saving) · [Spoken tasks](#i-spoke-a-note-where-is-my-task) · [Note insights](#review-note-insights) · [Recovery](#recover-a-spoken-thought)

Point at something, hold **⌃⌥Space** (Control–Option–Space), speak and release. Ritual saves one Markdown note in your selected folder. The app you were using keeps keyboard focus. The microphone is idle between holds.

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="screenshots/listening.png">
    <img src="screenshots/listening.gif" width="690" alt="Ritual’s ink loop follows the voice, then resolves into a page for Note saved or a checked box for Task added.">
  </picture>
</p>

_The native listening panel in all three themes, shown with simulated speech levels._

> [!NOTE]
> The [first Mac alpha](../releases/v0.1.0-alpha.1.md) uses the system language when supported. It includes voice notes and optional clippings. The language picker, new panel, spoken tasks and Note insights described here need a [build of the current source](development.md).

## Try it without saving

Voice capture requires macOS 26 or later and a Mac that supports on-device speech transcription. Apple Intelligence is optional.

1. In setup or **Writing settings** (⌘,), open **Voice capture**.
2. Pick a **Speech language**. The list comes from your Mac. **On this Mac** shows installed languages. **Available to download** shows other supported choices.
3. Enable **Hold to speak** and allow microphone access. Wait for macOS to prepare the language. You may need an internet connection for this first download.
4. Choose **Try a disposable thought**. Hold **⌃⌥Space**, say _“The first sound is a bicycle bell”_ and release. Check the transcript in settings. Ritual deletes this test, including any clipping, without creating a note or task.
5. Use the shortcut again from another app to save a real thought. Press **⌘1** in Ritual and look under **On your mind**.

To rebind the shortcut, select **Change shortcut** and press the new combination, including at least one modifier. **Escape** cancels. Keep a different combination for [typed Quick Note](guide.md#catch-an-idea-from-another-app).

### Speak Hindi and English together

Choose **Hindi + English (Beta)** if it appears in **Speech language**. Try _“Kal subah Mira ko call karna hai about the sound walk.”_ Check a disposable transcript before relying on names or dates. Hindi may appear in Latin letters.

Each recording keeps the language selected when the hold began. Changing the picker affects future recordings. Mixed-language transcription and direct task commands have different coverage. Use an English command for automatic tasks or **Make task** to review a mixed-language thought yourself.

## Read the ink

| Beside the pointer  | What it means                                                                                           |
| ------------------- | ------------------------------------------------------------------------------------------------------- |
| **Listening**       | Audio is flowing. Your voice moves the circle around the handwritten r and the ink line under the word. |
| **Writing…**        | You released the shortcut. The microphone has stopped and Ritual is preparing the note.                 |
| **Note saved**      | The loop becomes a page. Your transcript and any captured clipping are on disk.                         |
| **Task added**      | The loop becomes a checked box. Both the voice note and the requested task are saved.                   |
| **Draft in Ritual** | Open Ritual to see what needs attention and [recover the thought](#recover-a-spoken-thought).           |

A silent tap fades away without a note. **Animate margins** adds a second pen stroke and a flourish. macOS **Reduce Motion** keeps the mark still and shows the status in words.

## I spoke a note. Where is my task?

Start with the confirmation you saw. **Task added** means a checkbox already exists. In Today, click **Task added** beside the voice note to open it. For a future date, check **Tasks → Upcoming** or **Calendar**. With no date, look in **Backlog**.

**Note saved** means the transcript is ready. Open **Today** and choose **Make task** beside an unlinked voice note from today. Edit the wording, choose a date and select **Add task**. For an older note, add a Markdown checkbox in the note or use **Tasks → Add task**.

To create tasks automatically, leave **Writing settings → Voice capture → Add tasks from spoken commands** on. It starts enabled. Begin a fresh recording with a direct English request.

| Say this                                             | What gets saved alongside the transcript                    |
| ---------------------------------------------------- | ----------------------------------------------------------- |
| “Remind me to charge the recorder tomorrow.”         | A task scheduled for tomorrow                               |
| “Add a task to print the route by Friday.”           | A task with a Friday deadline                               |
| “Remind me to buy batteries.”                        | An undated task in Backlog                                  |
| “We should ask the baker tomorrow if we can record.” | No automatic task. You can make one or review a suggestion. |

Direct commands work offline once the speech language is installed. Ritual reads the **transcript**, so a misheard opening can change the result. Imported notes, typed sentences and old recordings never execute a new command. A time such as _at 9 am_ stays in the description. Ritual doesn’t send timed alerts.

[How schedules, deadlines and repeats work →](../TASKS.md)

## Keep what you pointed at

Turn on **Include a pointer clipping** to request Screen Recording access. Reopen Ritual if macOS asks. With this option enabled, Ritual captures one **480 × 320-point** region at the start of each hold. Near a display edge, the region shifts inward. The listening panel is excluded.

For example, point to the bend in a route and say _“Start recording at this corner.”_ The spoken words come first. An ordinary relative Markdown link below them points to a PNG under `Attachments/Ritual/`. Click the thumbnail in Today or move the caret off the image line in Notes and click the preview to open the original.

> [!IMPORTANT]
> The whole rectangle can include messages, names or other private information. Leave clippings off for sensitive work. Images are plain files and can sync with the rest of your notes. With screen access denied, voice notes still work.

With **Note insights** enabled, Ritual saves the note and image first. Apple’s on-device model can then add a short **Context** paragraph describing what you meant. On systems and builds with image support it can read the crop directly. Otherwise Apple Vision reads text in the crop, starting near the pointer. A chart without text may get no caption.

If you open or edit the note while this runs, look for **Context available**. Read the separate suggestion, copy any part you want and choose **Dismiss**. Your edits stay in place.

## Review Note insights

In setup or **Writing settings → Note insights**, enable **Use Apple Intelligence**. Ritual recommends it on compatible Macs and leaves it off until you choose it. It requires macOS 26 or later with Apple Intelligence ready. You can use it on typed notes with both voice and screen access off.

![Today in dark mode with a sample summary, two sources and a suggested task to ask the baker for permission to record](screenshots/insights-dark.png)

_An example with sample notes and an illustrative summary. Actual suggestions depend on your writing and the model._

1. Save a thought, Quick Note, longer note or voice note. Open **Today**. Ritual reviews saved writing from today and yesterday, skipping existing checkboxes, fenced code and generated journal links.
2. Read the recap and topics. Expand **Sources** to open the originals. Short voice notes can also show a **Cleaned transcript** preview. Titles and previews leave the saved wording and filename intact.
3. Under **Suggested tasks**, click the quote to see its source. Choose **Review task** to edit the proposed wording and dates. Relative dates use the writing day. Verify them against the quote, especially for mixed-language notes.
4. Choose **Add task** to save a checkbox in a daily note, or **Dismiss** to leave the files alone. This review applies to model suggestions. Direct spoken commands have their own switch.

Speech transcription, text recognition and model inference run on your Mac. Summaries and previews stay in memory. Turning insights off clears them. Ritual keeps local fingerprints of reviewed suggestions. Tasks you accepted and Context paragraphs already written remain in your files.

## Recover a spoken thought

Expand **Recover a spoken thought** or **voice updates** in the main window. Check the folder and any transcript shown before you choose **Retry** or **Discard**.

- **Transcription failed.** Check the original language under **Speech language**. If it’s missing, prepare it again, then retry the draft.
- **The folder was disconnected.** Restore access to the original path and select that folder in Ritual before retrying. The draft remembers its destination.
- **The note saved but the task failed.** Check that `Daily/` is writable. Retry the existing draft. Ritual reuses the original capture ID and filename. If the note changed elsewhere, check the latest text before adding the task by hand.
- **You no longer need the draft.** **Discard** removes the local recovery files. It leaves any note already saved in your folder.

Pending recordings, transcripts and temporary images can remain in `~/Library/Application Support/app.ritual.desktop/Voice/`. Ritual removes the temporary audio once the note and any clipping have been written. A later task error can therefore leave a recoverable transcript without audio.

### If the shortcut stays quiet

Open **Writing settings → Voice capture**. Check **Hold to speak**, the installed language, microphone permission and any shortcut warning. Choose **Change shortcut** if another app owns it. **Start Ritual at login** keeps the app available from the menu bar. If prompted, select **Approve in Login Items…**.

If only summaries are missing, check **Note insights → Check again**. A missing model won’t stop voice notes, clippings or explicit commands.

[Back to writing](guide.md) · [Check a Mac build](../QA.md#hold-a-thought)
