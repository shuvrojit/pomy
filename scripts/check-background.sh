#!/bin/sh
# Called only by test-wayland.sh, inside its private compositor and data directory.
set -eu
pomy_background_data=$1
pomy_background_pid=$2
pomy_background_binary=$3

pomy_window_count() {
    swaymsg -t get_tree -r | python3 -c 'import json,sys; walk=lambda n: int(n.get("app_id") == "org.pomy.Pomy") + sum(walk(c) for c in n.get("nodes", []) + n.get("floating_nodes", [])); print(walk(json.load(sys.stdin)))'
}
pomy_wait_windows() {
    pomy_expected=$1
    pomy_attempt=0
    while [ "$pomy_attempt" -lt 60 ]; do
        if [ "$(pomy_window_count)" -eq "$pomy_expected" ]; then return; fi
        sleep 0.1
        pomy_attempt=$((pomy_attempt + 1))
    done
    printf 'Expected %s Pomy windows\n' "$pomy_expected" >&2
    exit 1
}

# Focus now follows eleven sidebar controls, three modes, and the task picker.
set -- -s 1000
pomy_tab=0
while [ "$pomy_tab" -lt 16 ]; do
    set -- "$@" -k Tab -s 750
    pomy_tab=$((pomy_tab + 1))
done
wtype "$@" -k Return -s 1000
target/desktop/debug/examples/background_probe "$pomy_background_data/pomy.db" > "$pomy_background_data/before.json"
python3 - "$pomy_background_data/before.json" <<'PY'
import json, sys
state = json.load(open(sys.argv[1]))
assert state['phase'] == 'Running' and state['session'], 'The fixture did not start focus'
PY

swaymsg '[app_id="org.pomy.Pomy"] kill' > /dev/null
pomy_wait_windows 0
kill -0 "$pomy_background_pid" || { printf 'Closing the window stopped Pomy\n' >&2; exit 1; }
sleep 6
target/desktop/debug/examples/background_probe "$pomy_background_data/pomy.db" > "$pomy_background_data/background.json"
python3 - "$pomy_background_data/before.json" "$pomy_background_data/background.json" <<'PY'
import json, sys
before, after = (json.load(open(path)) for path in sys.argv[1:])
assert after['phase'] == 'Running', 'Closing the window paused the timer'
assert after['session'] == before['session'], 'Closing replaced the session'
assert after['duration_ms'] > before['duration_ms'], 'Focus stopped advancing in the background'
PY

"$pomy_background_binary" --data-dir "$pomy_background_data"
pomy_wait_windows 1
kill -0 "$pomy_background_pid"
grim artifacts/background-reopened.png

# A second close/reopen catches event-loop reuse and duplicate-instance problems.
swaymsg '[app_id="org.pomy.Pomy"] kill' > /dev/null
pomy_wait_windows 0
"$pomy_background_binary" --data-dir "$pomy_background_data"
pomy_wait_windows 1
kill -0 "$pomy_background_pid"
# Quit through Settings, so desktops without a tray have a visible exit action.
swaymsg output HEADLESS-1 mode 760x560 > /dev/null
wtype -s 1000 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Return -s 1000
wtype -s 1000 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750
grim artifacts/background-settings.png
wtype -s 750 -k Return -s 1000
pomy_wait_windows 0
pomy_attempt=0
while kill -0 "$pomy_background_pid" 2>/dev/null; do
    [ "$pomy_attempt" -lt 50 ] || { printf 'Quit did not stop Pomy\n' >&2; exit 1; }
    sleep 0.1
    pomy_attempt=$((pomy_attempt + 1))
done
target/desktop/debug/examples/background_probe "$pomy_background_data/pomy.db" > "$pomy_background_data/quit.json"
python3 - "$pomy_background_data/before.json" "$pomy_background_data/quit.json" <<'PY'
import json, sys
before, after = (json.load(open(path)) for path in sys.argv[1:])
assert after['phase'] == 'Paused', 'Quit must pause and save the timer'
assert after['session'] == before['session'], 'Reopening replaced the session'
PY
printf 'Background timer, repeated relaunch, single instance, and explicit Quit verified\n'
