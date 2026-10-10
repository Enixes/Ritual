# Tasks in an existing Markdown vault

Ritual reads single-line Markdown checkboxes (`- [ ]`, `- [x]`, `* [ ]`, and `+ [ ]`) at any nesting level in `.md` files. Checkboxes inside fenced code blocks are ignored. Opening a vault does not rewrite its notes. Undated open tasks appear in Backlog.

Ritual writes new tasks under `## Tasks` in `Daily/YYYY-MM-DD.md`. It adds inline metadata only when you create or edit a task:

```md
- [ ] Draft proposal [[Project brief]] [scheduled:: 2026-10-05] [due:: 2026-10-07] [priority:: high] [repeat:: weekly] [anchor:: 2026-10-05] <!-- ritual:task id=0199... -->
```

`scheduled` is the day you intend to work on it; `due` is its deadline. Today includes open tasks whose scheduled or due date is today or earlier. Calendar shows a task on both dates when they differ. Priority is `high`, `normal` (omitted), or `low`; repeat is `daily`, `weekly`, or `monthly`. Dates use the local calendar in `YYYY-MM-DD` format. The ID comment keeps links stable when a note changes. Task text can contain ordinary `[[wikilinks]]` and `[[ritual:capture:<id>]]` links. The source note and linked notes appear with that task in Calendar.

Completing a task checks it and adds `[completed:: 2026-10-05T14:30:00+05:30]`. The dashboard counts tasks completed yesterday or today only when this timestamp exists; it does not guess when a pre-existing checked box was completed. A repeating task also appends its next open occurrence to its source note, preserving the original recurrence anchor and skipping missed dates. Monthly repeats that begin on the 31st use the last day of shorter months and return to the 31st when possible. Completed repeating occurrences cannot be reopened; the completed line preserves their history.

The dashboard reads `## Highlights` and `## Improve tomorrow` from a marked reflection block in the daily note. You can edit it in Ritual or as Markdown. Today's improvement focus is yesterday's `Improve tomorrow` text. The capture ledger uses a separate managed block in the same daily note. Ritual checks the note before saving a task or reflection and asks you to reload when another editor changed it.

Ritual does not write a plaintext task cache outside the vault. Existing Markdown files remain the task source of truth; capture records and their search index stay encrypted in application data.
