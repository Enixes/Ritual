# Ritual handoff: continue on Windows

This file is the continuation plan for the next development session. The source of truth is the `Enixes/Ritual` GitHub repository. Linux remains the first supported platform; Windows is the next port, followed by macOS.

## Current state

- The task-first daily PKM workflow is implemented: Tasks dashboard, Markdown checkbox scanning and edits, scheduling, due dates, priorities, recurrence, daily reflections, month/week calendar, task links to notes and captures, and task results in All and Knowledge search.
- Linux capture storage remains encrypted. The selection overlay uses a translucent green highlight and respects reduced motion.
- X11 active-window capture passed its Xvfb regression. The full test suite and production frontend build passed before the latest portal app-ID adjustment.
- The Hyprland shortcut error was `org.freedesktop.portal.ErrorNotAllowed: An app id is required`. The shortcut worker now registers the configured Tauri app ID with `org.freedesktop.host.portal.Registry` on the same D-Bus connection before calling GlobalShortcuts. **Retest this on Linux after pulling the commit:** unlock Ritual, open Settings, confirm all shortcuts report bound, then press the region shortcut from another application and verify the picker opens and a record is saved. The portal registration may still require Ritual's matching desktop entry (`app.ritual.desktop.desktop`) to be installed; if the registry rejects that ID, add or generate the matching desktop entry and retry.
- No changes have been published to a release. Keep AI, embeddings, agents, MCP, sync, audio/video, continuous recording, clipboard watching, and external calendars out of v0.1.

## Windows work order

1. Pull the latest repository commit and run `npm ci`, `npm test`, and `npm run build` on Windows. Install the Rust MSVC toolchain and WebView2 prerequisites needed by Tauri 2.
2. Audit platform-gated Rust code and Tauri plugins. Keep Linux and X11/Wayland behavior compiling while introducing Windows-specific capture behind the platform module boundary.
3. Implement active-window identity and screenshot capture with Windows APIs. Preserve executable/application identity, title, timestamp, bounds, region crop coordinates, and the existing Ask/Allow/Deny and pause checks. Stage screenshot bytes only in memory or protected temporary storage, then persist them through the encrypted archive path.
4. Verify global hotkeys and rebind/status behavior on Windows, including collision handling and clean registration on unlock/restart. Do not silently claim a shortcut is bound if registration fails.
5. Run Windows tests for capture identity/bounds, region crops, archive unlock/encryption, delete removing derivatives and index entries, export, vault task parsing/edits, recurrence month ends, dashboard rollover, calendar links, and keyboard navigation.
6. Build and launch the Windows app. Walk the complete loop in an existing Markdown vault: unlock, Tasks first, add/edit/complete/schedule, Today dashboard, Calendar, note/capture linking, search, capture hotkey, selected-region capture, encrypted persistence, delete, export, lock, and restart.
7. Update `README.md`, `QA.md`, and `VISION.md` with only verified Windows support. Keep the existing Linux checks in `QA.md` and run them again on a Hyprland desktop after the app-ID fix.

## Handoff prompt

On the Windows PC, open the `Enixes/Ritual` repository and continue from this file. First verify the latest commit and run the existing checks; then implement and verify the Windows capture backend as described above. Preserve the current Linux-first scope and encrypted-by-default storage.
