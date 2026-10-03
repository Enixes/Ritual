# Ritual product vision

Ritual is a fast, keyboard-first thought companion. It helps a person keep evidence from their work, find it later, and turn selected moments into durable knowledge. The interface should feel calm, sparse, and quick, with the speed and keyboard fluency users expect from tools such as Superhuman.

## Interaction principles

- The primary loop is **invoke → select → save → find → think**. Every step should be reachable without a pointer.
- Global shortcuts bring Ritual to the current task. In-app shortcuts move through Today, Inbox, Notes, search, and common actions. Show the relevant shortcut next to each action and provide one discoverable shortcut guide.
- Keep the main surface visually quiet: a small set of views, one clear selection, and only the actions that matter for that selection. Search and capture should open quickly and return focus to the task.
- Motion should communicate state. A selected screen region gets a restrained animated rainbow outline while the user adjusts it. Honor reduced-motion preferences.
- A capture is a record with timestamp, source application, window title, bounds, screenshot, and extracted text where available. The user can inspect, correct, link, promote, export, or delete it.
- App permissions and pause apply before capture. Store sensitive capture data and its search index encrypted; do not save a plaintext archive or index as a fallback.

## Selection capture

One global shortcut opens a screenshot of the active window for region selection. A pointer drag selects the area; arrow keys move the selection, Shift with arrow keys resizes it, Enter saves, and Escape cancels. The animated outline makes the chosen evidence visible before it becomes a record. The saved record retains its source and original screen bounds. OCR runs after encrypted persistence.

## Questions over evidence

A later opt-in LLM integration should let the user ask questions about selected records and request cues or connections. Each answer should link back to the exact capture or note it used. The user chooses which records are in scope and whether any content leaves the device. The deterministic record and Markdown vault remain useful without an LLM.

The v0.1 release focuses on capture, encrypted recall, and Markdown knowledge. LLM answers, embeddings, agents, and semantic search are outside that release until explicitly added to its scope.
