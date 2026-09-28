#!/usr/bin/env python3
"""Exercise Pomy's real tray protocol in test-wayland.sh's private desktop."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import uuid

from gi.repository import Gio, GLib
from PIL import Image

data, pid = Path(sys.argv[1]), int(sys.argv[2])
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)


def call(destination, path, interface, method, parameters=None):
    return bus.call_sync(destination, path, interface, method, parameters, None,
                         Gio.DBusCallFlags.NONE, 5000, None).unpack()


def windows():
    def count(node):
        return int(node.get("app_id") == "org.pomy.Pomy") + sum(
            count(child) for child in node.get("nodes", []) + node.get("floating_nodes", []))
    tree = subprocess.check_output(["swaymsg", "-t", "get_tree", "-r"], text=True)
    return count(json.loads(tree))


def wait_windows(expected):
    # Require stability: showing an existing Wayland window briefly recreates it.
    stable = 0
    for _ in range(40):
        os.kill(pid, 0)
        stable = stable + 1 if windows() == expected else 0
        if stable >= 4:
            return
        time.sleep(0.2)
    raise AssertionError(f"Tray activation should leave {expected} Pomy windows")


def probe():
    return json.loads(subprocess.check_output([
        "target/desktop/debug/examples/background_probe", str(data / "pomy.db")], text=True))


def contains_note(notes, text):
    return any(note["markdown"] == text for note in notes.values())


def click(x, y, artifact):
    environment = os.environ.copy()
    environment["POMY_PRIVATE_POINTER"] = "1"
    subprocess.run(
        ["target/desktop/debug/examples/drag_pointer", str(x), str(y), str(x), str(y), artifact],
        check=True,
        env=environment,
    )


for _ in range(40):
    items, = call("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher",
                  "org.freedesktop.DBus.Properties", "Get",
                  GLib.Variant("(ss)", ("org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")))
    if items:
        break
    time.sleep(0.2)
else:
    raise AssertionError("Pomy did not register its tray icon")
assert len(items) == 1, f"Expected only the private Pomy tray icon: {items}"
destination, _, path = items[0].partition("/")
path = "/" + path if path else "/StatusNotifierItem"
menu_path, = call(destination, path, "org.freedesktop.DBus.Properties", "Get",
                  GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "Menu")))


def activate():
    call(destination, path, "org.kde.StatusNotifierItem", "Activate", GLib.Variant("(ii)", (0, 0)))


def icon_pixmap():
    pixmaps, = call(destination, path, "org.freedesktop.DBus.Properties", "Get",
                    GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "IconPixmap")))
    return tuple((width, height, bytes(pixels))
                 for width, height, pixels in pixmaps)


def wait_phase(expected, timeout=6):
    for _ in range(timeout * 5):
        state = probe()
        tooltip, = call(destination, path, "org.freedesktop.DBus.Properties", "Get",
                        GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "ToolTip")))
        if state["phase"] == expected and expected in str(tooltip):
            return state
        time.sleep(0.2)
    raise AssertionError(f"Tray action should publish {expected}; last state was {state}, tooltip {tooltip}")


def save_icon(pixmaps, filename):
    width, height, argb = max(pixmaps, key=lambda pixmap: pixmap[0] * pixmap[1])
    rgba = bytes(channel for offset in range(0, len(argb), 4)
                 for channel in (argb[offset + 1], argb[offset + 2],
                                 argb[offset + 3], argb[offset]))
    Image.frombytes("RGBA", (width, height), rgba).save(filename)


def assert_opaque_center(pixmaps, label):
    width, height, argb = max(pixmaps, key=lambda pixmap: pixmap[0] * pixmap[1])
    center_x, center_y = width / 2, height / 2
    radius = min(width, height) * 7 / 32
    for y in range(height):
        for x in range(width):
            if (x + 0.5 - center_x) ** 2 + (y + 0.5 - center_y) ** 2 <= radius ** 2:
                alpha = argb[(y * width + x) * 4]
                assert alpha == 255, f"{label} tray icon should fill its center like a pie chart"


def menu(label):
    _, layout = call(destination, menu_path, "com.canonical.dbusmenu", "GetLayout",
                     GLib.Variant("(iias)", (0, -1, [])))
    matches = [item for item in layout[2] if item[1].get("label") == label]
    assert len(matches) == 1, f"Missing tray menu action: {label}"
    call(destination, menu_path, "com.canonical.dbusmenu", "Event",
         GLib.Variant("(isvu)", (matches[0][0], "clicked", GLib.Variant("i", 0), 0)))


ready = wait_phase("Ready")
icon_ready = icon_pixmap()
save_icon(icon_ready, "artifacts/tray-ready.png")
menu("Start / resume")
time.sleep(1)
before = probe()
assert before["phase"] == "Running" and before["session"], "Tray menu should start focus"
activate()
wait_windows(0)
icon_before = icon_pixmap()
save_icon(icon_before, "artifacts/tray-running-before.png")
icon_deadline = time.monotonic() + 6
icon_after = icon_before
while time.monotonic() < icon_deadline:
    time.sleep(0.2)
    icon_after = icon_pixmap()
    if icon_after != icon_before:
        break
assert icon_after != icon_before, "Running tray icon should update while Pomy is hidden"
assert_opaque_center(icon_after, "Running")
save_icon(icon_after, "artifacts/tray-running-after.png")
subprocess.run(["grim", "artifacts/tray-running.png"], check=True)
if time.monotonic() < icon_deadline:
    time.sleep(icon_deadline - time.monotonic())
after = probe()
assert after["phase"] == "Running", "Hiding from the tray must not pause focus"
assert after["session"] == before["session"], "Toggling must preserve the session"
assert after["duration_ms"] > before["duration_ms"], "Focus must advance while hidden"
activate()
wait_windows(1)
activate()
wait_windows(0)
activate()
wait_windows(1)
menu("Show Pomy")
wait_windows(1)
activate()
wait_windows(0)
note_marker = f"Tray quick note {uuid.uuid4()}"
note_first, note_second = note_marker[:-12], note_marker[-12:]
menu("Quick note")
wait_windows(1)
time.sleep(1.5)
subprocess.run(["wtype", "-s", "1000", note_first, "-s", "1000"], check=True)
time.sleep(0.5)
# Reopening the tray action during composition must preserve the current draft.
menu("Quick note")
wait_windows(1)
time.sleep(1.5)
subprocess.run(["wtype", "-s", "1000", note_second, "-s", "1000"], check=True)
for _ in range(40):
    if contains_note(probe().get("quick_notes", {}), note_marker):
        break
    time.sleep(0.25)
else:
    raise AssertionError("Tray Quick note draft was not saved as a separate quick note")
activate()
wait_windows(0)
time.sleep(2)
after_note = probe()
assert after_note["phase"] == "Running", "Quick note must leave the focus timer running"
assert after_note["session"] == before["session"], "Quick note must preserve the active session"
assert contains_note(after_note.get("quick_notes", {}), note_marker), "Quick note must persist while hidden"
menu("Quick note")
wait_windows(1)
subprocess.run(["grim", "artifacts/tray-quick-note.png"], check=True)
sway = ["swaymsg", "output", "HEADLESS-1", "mode"]
subprocess.run(sway + ["760x560"], check=True, capture_output=True)
time.sleep(1)
subprocess.run(["grim", "artifacts/tray-quick-note-narrow.png"], check=True)
subprocess.run(sway + ["1280x900"], check=True, capture_output=True)
time.sleep(1)
# Dismiss the note modal before using the sidebar route.
click(875, 654, "artifacts/tray-quick-note-done-click.png")
time.sleep(1)
menu("Settings")
wait_windows(1)
# Waybar reserves 16px at the top of this private desktop; Notes is centered at y=374.
click(100, 374, "artifacts/tray-notes-click.png")
subprocess.run(["grim", "artifacts/tray-notes-list.png"], check=True)
click(75, 858, "artifacts/tray-notes-light-click.png")
menu("Quick note")
wait_windows(1)
time.sleep(1)
subprocess.run(["grim", "artifacts/tray-quick-note-light.png"], check=True)
# Explicitly close the tray note before changing sidebar routes. Waybar reserves
# 16px at the top of this private desktop, so these are screen coordinates.
click(875, 654, "artifacts/tray-quick-note-light-done-click.png")
time.sleep(1)
menu("Settings")
wait_windows(1)
# A normal window close must also leave the next tray activation ready to show.
subprocess.run(["swaymsg", '[app_id="org.pomy.Pomy"] kill'], check=True, capture_output=True)
wait_windows(0)
activate()
wait_windows(1)
subprocess.run(["grim", "artifacts/tray-settings.png"], check=True)
activate()
wait_windows(0)
menu("Pause")
paused = wait_phase("Paused")
assert paused["phase"] == "Paused", "Tray Pause should pause focus"
assert paused["session"] == before["session"], "Pausing must preserve the session"
icon_paused = icon_pixmap()
assert icon_paused != icon_after, "Paused tray icon should differ from the running icon"
assert_opaque_center(icon_paused, "Paused")
save_icon(icon_paused, "artifacts/tray-paused.png")
subprocess.run(["grim", "artifacts/tray-paused-screen.png"], check=True)
time.sleep(1.2)
assert icon_pixmap() == icon_paused, "Paused tray icon should remain stable"
menu("Start / resume")
resumed = wait_phase("Running")
assert resumed["phase"] == "Running", "Tray Start / resume should resume focus"
assert resumed["session"] == before["session"], "Resuming must preserve the session"
icon_resume_start = icon_pixmap()
assert icon_resume_start != icon_paused, "Resumed tray icon should differ from the paused icon"
save_icon(icon_resume_start, "artifacts/tray-resumed.png")
subprocess.run(["grim", "artifacts/tray-resumed-screen.png"], check=True)
icon_resumed = icon_resume_start
for _ in range(30):
    time.sleep(0.2)
    icon_resumed = icon_pixmap()
    if icon_resumed != icon_resume_start:
        break
assert icon_resumed != icon_resume_start, "Resumed tray icon should show advancing progress"
assert_opaque_center(icon_resumed, "Resumed")
save_icon(icon_resumed, "artifacts/tray-resumed-progress.png")
menu("Finish / skip")
finished = wait_phase("Completed")
assert finished["phase"] == "Completed", "Tray Finish / skip should complete focus"
assert finished["session"] is None, "Finishing should close the completed session"
icon_finished = icon_pixmap()
assert icon_finished != icon_paused, "Completed tray icon should differ from the paused icon"
assert icon_finished == icon_ready, "Completed tray icon should return to the Ready icon"
save_icon(icon_finished, "artifacts/tray-completed.png")
subprocess.run(["grim", "artifacts/tray-completed-screen.png"], check=True)
time.sleep(1.2)
assert icon_pixmap() == icon_finished, "Completed tray icon should remain stable"
menu("Start / resume")
next_session = wait_phase("Running")
assert next_session["session"] and next_session["session"] != before["session"]
icon_short_break = icon_pixmap()
assert_opaque_center(icon_short_break, "Short break")
save_icon(icon_short_break, "artifacts/tray-short-break.png")
menu("Quit")
for _ in range(50):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        break
    time.sleep(0.1)
else:
    raise AssertionError("Tray Quit should stop Pomy while hidden")
assert windows() == 0
after = probe()
assert after["phase"] == "Paused" and after["session"] == next_session["session"]
print("Tray countdown, pause/resume/finish icons, show/hide, Quick note focus/draft/persistence, Notes/light views, Settings, and background Quit verified")
