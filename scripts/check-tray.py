#!/usr/bin/env python3
"""Exercise Pomy's real tray protocol in test-wayland.sh's private desktop."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

from gi.repository import Gio, GLib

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


def menu(label):
    _, layout = call(destination, menu_path, "com.canonical.dbusmenu", "GetLayout",
                     GLib.Variant("(iias)", (0, -1, [])))
    matches = [item for item in layout[2] if item[1].get("label") == label]
    assert len(matches) == 1, f"Missing tray menu action: {label}"
    call(destination, menu_path, "com.canonical.dbusmenu", "Event",
         GLib.Variant("(isvu)", (matches[0][0], "clicked", GLib.Variant("i", 0), 0)))


menu("Start / resume")
time.sleep(1)
before = probe()
assert before["phase"] == "Running" and before["session"], "Tray menu should start focus"
activate()
wait_windows(0)
time.sleep(6)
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
assert after["phase"] == "Paused" and after["session"] == before["session"]
print("Tray show/hide cycles, reopening after close, continued focus, Show/Settings, and background Quit verified")
