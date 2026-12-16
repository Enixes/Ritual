# Tasks in an existing Markdown vault

The Mac ledger and the Windows compatibility app share the Markdown task format. On Mac, press **⌘3** for Today, Upcoming, Backlog, Completed, and All tasks. Use **Add task** and open **Details** to set a plan date, deadline, priority, or repeat interval.

Ritual reads single-line Markdown checkboxes (`- [ ]`, `- [x]`, `* [ ]`, and `+ [ ]`) at any nesting level in `.md` files. Checkboxes inside fenced code blocks are ignored. Opening a vault does not rewrite its notes. Undated open tasks appear in Backlog.

Ritual writes new tasks under `## Tasks` in `Daily/YYYY-MM-DD.md`. It adds inline metadata only when you create or edit a task:

```md
- [ ] Draft proposal [[Project brief]] [scheduled:: 2026-10-05] [due:: 2026-10-07] [priority:: high] [repeat:: weekly] [anchor:: 2026-10-05] <!-- ritual:task id=0199... -->
```

`scheduled` is the day you intend to work on it; `due` is its deadline. Today includes open tasks whose scheduled or due date is today or earlier. Calendar shows a task on both dates when they differ. Priority is `high`, `normal` (omitted), or `low`; repeat is `daily`, `weekly`, or `monthly`. Dates use the local calendar in `YYYY-MM-DD` format. The ID comment keeps links stable when a note changes. Task text can contain ordinary `[[wikilinks]]` and `[[ritual:capture:<id>]]` links. On Mac, the source name opens the note at the checkbox line.

Completing a task checks it and adds `[completed:: 2026-10-05T14:30:00+05:30]`. The calendar uses the recorded completion timestamp. Pre-existing checked boxes without timestamps remain under Date unknown. A repeating task also appends its next open occurrence to its source note, preserving the original recurrence anchor and skipping missed dates. Monthly repeats that begin on the 31st use the last day of shorter months and return to the 31st when possible. Completed repeating occurrences cannot be reopened; the completed line preserves their history.

On Mac, the daily page links to edited notes and records completed tasks inside the generated day block. The journal and its optional `## Reflection` remain ordinary Markdown. A changed source revision stops the task edit so you can reload the latest note. Daily versions, including historical task text, live in `.ritual/history/` and stay out of the live checklist.

## Windows compatibility

The dashboard reads `## Highlights` and `## Improve tomorrow` from a marked reflection block in the daily note. You can edit it in Ritual or as Markdown. Today's improvement focus is yesterday's `Improve tomorrow` text. The capture ledger uses a separate managed block in the same daily note. Ritual checks the note before saving a task or reflection and asks you to reload when another editor changed it.

Ritual does not write a plaintext task cache outside the vault. Existing Markdown files remain the task source of truth; capture records and their search index stay encrypted in application data.
