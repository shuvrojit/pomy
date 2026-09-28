#!/usr/bin/env python3
"""Verify foreground app usage persists while Pomy is Ready and windowless."""
import json
import os
import re
import subprocess
import sys
import time

database, probe, pomy_pid, pomy_binary, data_dir = sys.argv[1:]
pomy_pid = int(pomy_pid)
zenity = None


def sway_tree():
    result = subprocess.run(
        ["swaymsg", "-t", "get_tree", "-r"],
        check=True,
        capture_output=True,
        text=True,
        timeout=5,
    )
    return json.loads(result.stdout)


def nodes(tree):
    yield tree
    for key in ("nodes", "floating_nodes"):
        for child in tree.get(key, []):
            yield from nodes(child)


def pomy_windows():
    return [node for node in nodes(sway_tree()) if node.get("app_id") == "org.pomy.Pomy"]


def wait_for(predicate, description, timeout=15):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        time.sleep(0.1)
    raise RuntimeError(f"Timed out waiting for {description}")


def probe_usage():
    result = subprocess.run(
        [probe, database, "--probe"],
        check=True,
        capture_output=True,
        text=True,
        timeout=10,
    )
    data = json.loads(result.stdout)
    assert data["phase"] == "Ready" and data["session"] is None, (
        "The timer started during usage capture"
    )
    return data


def zenity_rows(data):
    return [
        row
        for row in data["usage"]
        if re.search(r"zenity", row.get("name") or "", re.I)
    ]


def verify_zenity_rows(data):
    rows = zenity_rows(data)
    assert rows, f"No Zenity app usage was recorded: {data['usage']}"
    assert any(row["duration_ms"] > 0 and row["target"] is None for row in rows), rows
    assert all(row["title"] is None for row in rows), rows
    return sum(row["duration_ms"] for row in rows)


def close_zenity():
    global zenity
    if zenity is not None and zenity.poll() is None:
        zenity.terminate()
        zenity.wait(timeout=5)
    zenity = None


try:
    if not pomy_windows():
        raise RuntimeError("The private Sway Pomy window is missing")

    zenity = subprocess.Popen(
        [
            "/usr/bin/zenity",
            "--info",
            "--title=Pomy usage smoke",
            "--text=Private application usage capture check",
            "--no-wrap",
        ]
    )
    wait_for(
        lambda: any(
            node.get("focused") is True
            and re.search(
                r"zenity", node.get("app_id", "") or "", re.I
            )
            for node in nodes(sway_tree())
        ),
        "the private Zenity dialog to receive focus",
    )
    # Usage is checkpointed asynchronously. Wait for persisted observations
    # instead of assuming one checkpoint lands within a fixed sleep.
    wait_for(
        lambda: any(row["duration_ms"] > 0 for row in zenity_rows(probe_usage())),
        "the first persisted Zenity observation",
    )
    before = probe_usage()
    before_duration = verify_zenity_rows(before)

    subprocess.run(
        ["swaymsg", '[app_id="org.pomy.Pomy"] kill'],
        check=True,
        capture_output=True,
        text=True,
        timeout=5,
    )
    wait_for(lambda: not pomy_windows(), "the Pomy window to close")
    os.kill(pomy_pid, 0)
    wait_for(
        lambda: sum(row["duration_ms"] for row in zenity_rows(probe_usage()))
        > before_duration,
        "Zenity usage to increase with the Pomy window hidden",
    )
    hidden = probe_usage()
    hidden_duration = verify_zenity_rows(hidden)
    assert hidden_duration > before_duration, (
        f"Zenity usage did not keep growing with the Pomy window hidden: "
        f"{before_duration} ms -> {hidden_duration} ms"
    )

    close_zenity()
    subprocess.run(
        [pomy_binary, "--data-dir", data_dir],
        check=True,
        timeout=8,
    )
    wait_for(
        lambda: any(node.get("focused") is True for node in pomy_windows()),
        "the existing Pomy window to reopen through its data directory",
    )
    os.kill(pomy_pid, 0)
    print(
        "Recorded title-free, unassigned Zenity usage with the timer Ready; "
        f"usage continued while Pomy had no window ({hidden_duration} ms)."
    )
finally:
    close_zenity()
