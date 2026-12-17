# Tasks in Ritual for Mac

[← Ritual](README.md) · [Writing guide](docs/guide.md) · [Voice capture](docs/voice.md)

Write `- [ ] Send the weekly report to Mira` in any note. Once it saves, press **⌘3** and choose **Backlog**. Click the task text to edit it, or click the filename to jump to the checkbox in the original note.

## Plan Wednesday, deliver Friday

**Scheduled** is when you want to work on the report. **Deadline** is when Mira needs it. You can use either date or both.

1. In **Backlog**, click _Send the weekly report to Mira_.
2. Set **Scheduled** to Wednesday and **Deadline** to Friday. Choose **Save**.
3. Press **⌘4** and select either day in Calendar. Both show the same task.

![A sample task in Upcoming with the report scheduled for Wednesday 6 January and due Friday 8 January](docs/screenshots/tasks.png)

The task reaches **Today** on Wednesday and stays there until you check it off or change the dates. If you finish on Thursday, Thursday’s journal records the completion and links back to the original note.

You can also start in Calendar. Select a day and choose **Add task**. Ritual fills in the schedule for you. Open **Details** beside the date to set a deadline, priority or repeat interval.

## Find a task

Press **⌘3**. **Find a task** searches the current filter by description and file path. Start with **All tasks** if you’re unsure where to look.

| Filter    | What appears                                    | Default schedule for a new task |
| --------- | ----------------------------------------------- | ------------------------------- |
| Today     | Open tasks scheduled or due today or earlier    | Today                           |
| Upcoming  | Open tasks whose earliest date is in the future | Tomorrow                        |
| Backlog   | Open tasks with no dates                        | None                            |
| Completed | Checked tasks grouped by completion date        | —                               |
| All tasks | Every open and completed task                   | None                            |

The **Today dashboard** (**⌘1**) also shows deadlines in the next three days under **Due soon** if the task isn’t already on today’s list. In the current source build, **Added today · Unscheduled** shows open, undated checkboxes in today’s daily note. They remain in **Backlog** after midnight.

## From spoken thought to checkbox

> These voice commands and Note insights are new since [the first Mac alpha](releases/v0.1.0-alpha.1.md). They’re available when you build the current source.

| What you say                               | What Ritual does                                                                  |
| ------------------------------------------ | --------------------------------------------------------------------------------- |
| “Remind me tomorrow morning to call Mira.” | Schedules the call for tomorrow and keeps “morning” in the description.           |
| “Add a task to send the report by Friday.” | Sets a Friday deadline and leaves the schedule open.                              |
| “Remind me to buy stamps.”                 | Adds an undated task to Backlog.                                                  |
| “I had a task to revise the report.”       | Saves the voice note. Choose **Make task** beside it in Today to edit and add it. |

With [voice capture](docs/voice.md) enabled, hold **⌃⌥Space** and start with a direct English command. **Task added** confirms the save. The original transcript stays separate. **Writing settings → Voice capture → Add tasks from spoken commands** is on by default and works without Apple Intelligence. Times stay in the text. Ritual doesn’t send timed alerts.

Direct commands use the local recording day. Say **Friday** on a Wednesday for a date two days away, or **next Friday** for nine days away. Weeks start on Monday. A phrase like “next week” stays in the description, so set the date yourself.

### Review a suggestion

Optional **Note insights** can suggest tasks from typed and spoken notes. In **Today → Suggested tasks**, click the quote to read the source. Choose **Review task** to adjust the wording and dates, then **Add task** to save. **Dismiss** leaves the note alone.

Suggestions interpret dates relative to the writing day. They can also recognize phrases such as “in two weeks” or “kal subah” (tomorrow morning). Check the date against the quote, especially when switching languages. If you see **Check** beside a phrase, choose the date yourself.

## Work in Markdown

A checkbox you type stays in its original file. Ritual puts tasks created through **Add task** under `## Tasks` in the scheduled day’s `Daily/YYYY-MM-DD.md`. Without a scheduled date, it uses today’s page, even for a future deadline. Rescheduling edits the line in place.

```md
- [ ] Collect quotes for [[Weekly report]]
- [ ] Send the report to Mira [scheduled:: 2027-01-06] [due:: 2027-01-08]
- [ ] Review the budget [scheduled:: 2027-01-31] [priority:: high] [repeat:: monthly]
```

Use one line per task. Ritual recognizes `-`, `*` and `+` bullets at any indentation, with `[ ]` for open and `[x]` or `[X]` for complete. It skips frontmatter, fenced code, the generated section of daily notes and `.ritual/history/`.

- **Priority** accepts `high`, `normal` or `low`. Omit it for normal.
- **Repeat** accepts `daily`, `weekly` or `monthly`. Completing a repeat in Ritual inserts the next open occurrence below the original line and skips missed dates. A monthly task anchored to January 31 falls on February’s last day, then March 31. Completed repeating occurrences stay checked.
- **Completion** in Ritual adds a timestamp such as `[completed:: 2027-01-07T14:30:00+05:30]`. An imported checked box without a timestamp appears under **Completed → Date unknown**.

Leave Ritual’s task ID comments and repeat anchors in place when editing elsewhere. If another editor changes the source note while a task is open, Ritual stops the edit. Reopen the latest note, check the line and try again.

[Windows compatibility notes](WINDOWS_HANDOFF.md)
