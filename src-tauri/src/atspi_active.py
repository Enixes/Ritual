"""Return one active AT-SPI top-level window for portal-backed Wayland capture.

An ambiguous or incomplete result intentionally produces no output. The caller
must identify an executable before applying a per-app capture policy.
"""

import json
import sys

try:
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    desktop = Atspi.get_desktop(0)
    active = []
    for app_index in range(min(desktop.get_child_count(), 256)):
        app = desktop.get_child_at_index(app_index)
        pid = app.get_process_id()
        if pid <= 0:
            continue
        for window_index in range(min(app.get_child_count(), 128)):
            window = app.get_child_at_index(window_index)
            states = window.get_state_set()
            if not states.contains(Atspi.StateType.ACTIVE):
                continue
            title = window.get_name() or ""
            component = window.get_component_iface()
            if component is None:
                continue
            rect = component.get_extents(Atspi.CoordType.SCREEN)
            if not title or rect.width <= 0 or rect.height <= 0:
                continue
            active.append(
                {
                    "pid": pid,
                    "application": app.get_name() or "",
                    "title": title,
                    "x": rect.x,
                    "y": rect.y,
                    "width": rect.width,
                    "height": rect.height,
                }
            )
            if len(active) > 1:
                sys.exit(1)

    if len(active) == 1:
        sys.stdout.write(json.dumps(active[0]))
except Exception:
    pass
