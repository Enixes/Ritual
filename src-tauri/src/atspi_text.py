"""Best-effort, bounded AT-SPI text extraction for the active Linux window."""

import sys

try:
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    pid = int(sys.argv[1])
    title = sys.argv[2]
    desktop = Atspi.get_desktop(0)
    selected = None
    for app_index in range(min(desktop.get_child_count(), 256)):
        app = desktop.get_child_at_index(app_index)
        if app.get_process_id() != pid:
            continue
        for window_index in range(min(app.get_child_count(), 128)):
            window = app.get_child_at_index(window_index)
            name = window.get_name() or ""
            if name == title or (title in name and len(title) >= 8):
                selected = window
                break
        break

    if selected is not None:
        parts = []
        stack = [selected]
        visited = 0
        remaining = 16_000
        while stack and visited < 256 and remaining > 0:
            item = stack.pop()
            visited += 1
            try:
                if item.get_role() == Atspi.Role.PASSWORD_TEXT:
                    continue
                states = item.get_state_set()
                if not states.contains(Atspi.StateType.SHOWING):
                    continue
                text_iface = item.get_text_iface()
                if text_iface is not None:
                    count = min(text_iface.get_character_count(), remaining)
                    if count > 0:
                        value = text_iface.get_text(0, count).strip()
                        if value:
                            parts.append(value)
                            remaining -= len(value)
                for child_index in range(min(item.get_child_count(), 128) - 1, -1, -1):
                    stack.append(item.get_child_at_index(child_index))
            except Exception:
                continue
        sys.stdout.write("\n".join(parts))
except Exception:
    pass
