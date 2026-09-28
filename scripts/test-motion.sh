#!/bin/sh
# Run with: dbus-run-session -- sh scripts/test-motion.sh
# Keep the compositor, Pomy process, input devices, and database private to this run.
set -eu

for pomy_tool in sway swaymsg grim wtype cargo python3; do
    command -v "$pomy_tool" >/dev/null 2>&1 || {
        printf 'Missing required motion validation tool: %s\n' "$pomy_tool" >&2
        exit 1
    }
done

pomy_run=$(mktemp -d /tmp/pomy-wayland.XXXXXX)
chmod 700 "$pomy_run"
export XDG_RUNTIME_DIR="$pomy_run"
export WLR_BACKENDS=headless WLR_RENDERER=gles2 WLR_RENDERER_ALLOW_SOFTWARE=1 LIBGL_ALWAYS_SOFTWARE=1 WLR_LIBINPUT_NO_DEVICES=1
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=sway
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK
printf '%s\n' 'output HEADLESS-1 mode 1280x900' 'default_border none' 'seat seat0 fallback true' > "$pomy_run/sway.conf"
sway -c "$pomy_run/sway.conf" > "$pomy_run/sway.log" 2>&1 &
pomy_compositor=$!
pomy_app=
pomy_keyboard=
pomy_recorder=
pomy_pointer=
pomy_attempt=0
trap 'if [ -n "$pomy_pointer" ]; then kill "$pomy_pointer" 2>/dev/null || true; wait "$pomy_pointer" 2>/dev/null || true; fi; if [ -n "$pomy_recorder" ]; then kill "$pomy_recorder" 2>/dev/null || true; wait "$pomy_recorder" 2>/dev/null || true; fi; if [ -n "$pomy_keyboard" ]; then kill "$pomy_keyboard" 2>/dev/null || true; wait "$pomy_keyboard" 2>/dev/null || true; fi; if [ -n "$pomy_app" ]; then kill "$pomy_app" 2>/dev/null || true; wait "$pomy_app" 2>/dev/null || true; fi; kill "$pomy_compositor" 2>/dev/null || true; wait "$pomy_compositor" 2>/dev/null || true; rm -rf "$pomy_run"' EXIT

while [ "$pomy_attempt" -lt 150 ]; do
    for pomy_socket in "$pomy_run"/wayland-*; do
        if [ -S "$pomy_socket" ]; then export WAYLAND_DISPLAY="${pomy_socket##*/}"; fi
    done
    if [ -n "${WAYLAND_DISPLAY:-}" ]; then break; fi
    pomy_attempt=$((pomy_attempt + 1))
    sleep 0.1
done
if [ -z "${WAYLAND_DISPLAY:-}" ]; then cat "$pomy_run/sway.log"; exit 1; fi
for pomy_ipc in "$pomy_run"/sway-ipc.*.sock; do export SWAYSOCK="$pomy_ipc"; done

cargo test -p pomy-platform --test native_wayland --locked --target-dir target/desktop -j 2 -- --ignored
cargo build -p pomy --locked --target-dir target/desktop -j 2
cargo build -p pomy --example activity_labels_fixture --locked --target-dir target/desktop -j 2
cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2

pomy_artifact_root=${POMY_MOTION_ARTIFACT_DIR:-artifacts}
mkdir -p "$pomy_artifact_root"
pomy_stamp=$(date +%Y%m%d-%H%M%S)
pomy_captures="$pomy_artifact_root/motion-demo-$pomy_stamp"
mkdir -m 700 "$pomy_captures"
target/desktop/debug/examples/activity_labels_fixture "$pomy_run/data/pomy.db"
"${POMY_BINARY:-target/desktop/debug/pomy}" --data-dir "$pomy_run/data" --smoke-seconds 90 > "$pomy_run/app.log" 2>&1 &
pomy_app=$!
pomy_attempt=0
while [ "$pomy_attempt" -lt 150 ]; do
    if swaymsg -t get_tree -r | python3 -c 'import json,sys; tree=json.load(sys.stdin); walk=lambda n: n.get("app_id") == "org.pomy.Pomy" or any(walk(c) for c in n.get("nodes", []) + n.get("floating_nodes", [])); sys.exit(0 if walk(tree) else 1)'; then
        break
    fi
    if ! kill -0 "$pomy_app" 2>/dev/null; then cat "$pomy_run/app.log"; exit 1; fi
    pomy_attempt=$((pomy_attempt + 1))
    sleep 0.2
done
if [ "$pomy_attempt" -eq 150 ]; then cat "$pomy_run/app.log"; printf 'Pomy window did not appear\n' >&2; exit 1; fi

# Keep a virtual keyboard registered while taking screenshots and sending keys.
wtype -s 90000 &
pomy_keyboard=$!
sleep 0.5

if command -v wf-recorder >/dev/null 2>&1; then
    wf-recorder -f "$pomy_captures/motion-demo.webm" > "$pomy_run/recorder.log" 2>&1 &
    pomy_recorder=$!
    sleep 0.5
else
    printf 'wf-recorder is unavailable; saving native Wayland screenshots only.\n'
fi

POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 142 110 142 "$pomy_captures/01-timer.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 184 110 184 "$pomy_captures/02-boards.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 228 110 228 "$pomy_captures/03-history.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 270 110 270 "$pomy_captures/04-activity.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 314 110 314 "$pomy_captures/05-logger.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 356 110 356 "$pomy_captures/06-notes.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 426 110 426 "$pomy_captures/07-settings.png"

# Capture a native frame near each sidebar transition and another after it settles.
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 216 44 216 44 "$pomy_captures/08-sidebar-collapse-settled.png" &
pomy_pointer=$!
sleep 1.12
grim "$pomy_captures/09-sidebar-collapse-transition.png"
sleep 0.16
grim "$pomy_captures/09b-sidebar-collapse-transition.png"
wait "$pomy_pointer"
pomy_pointer=
grim "$pomy_captures/10-sidebar-collapsed.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 76 44 76 44 "$pomy_captures/11-sidebar-expand-settled.png" &
pomy_pointer=$!
sleep 1.12
grim "$pomy_captures/12-sidebar-expand-transition.png"
sleep 0.16
grim "$pomy_captures/12b-sidebar-expand-transition.png"
wait "$pomy_pointer"
pomy_pointer=
grim "$pomy_captures/13-sidebar-expanded.png"

# Open and cancel the board composer; the database is disposable for this run.
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 184 110 184 "$pomy_captures/14-boards-return.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1190 54 1190 54 "$pomy_captures/15-board-modal-open.png"
wtype -s 250 -k Escape -s 400
grim "$pomy_captures/16-board-modal-cancelled.png"

# Visit Settings, enable Reduce motion, save it, and capture the saved state.
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 110 426 110 426 "$pomy_captures/17-settings-return.png"
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1219 178 1219 178 "$pomy_captures/18-reduce-motion-toggle.png"
sleep 0.25
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 538 835 538 835 "$pomy_captures/19-reduce-motion-save.png"
sleep 0.5
grim "$pomy_captures/20-reduce-motion-saved.png"

if [ -n "$pomy_recorder" ]; then
    kill "$pomy_recorder" 2>/dev/null || true
    wait "$pomy_recorder" 2>/dev/null || true
    pomy_recorder=
fi
kill "$pomy_keyboard" 2>/dev/null || true
wait "$pomy_keyboard" 2>/dev/null || true
pomy_keyboard=

# Quit only the Pomy instance launched in this private Sway session.
wtype -s 300 -M ctrl -k q -m ctrl -s 500
pomy_attempt=0
while kill -0 "$pomy_app" 2>/dev/null; do
    [ "$pomy_attempt" -lt 50 ] || { printf 'The private motion-demo Pomy did not close\n' >&2; exit 1; }
    sleep 0.1
    pomy_attempt=$((pomy_attempt + 1))
done
pomy_app=
cat "$pomy_run/app.log"
python3 - "$pomy_run/data/pomy.db" <<'PY'
import json
import sqlite3
import sys

with sqlite3.connect(sys.argv[1]) as connection:
    row = connection.execute("SELECT payload FROM app_state WHERE id = 1").fetchone()
if row is None or json.loads(row[0])["preferences"].get("reduce_motion") is not True:
    raise SystemExit("Reduce motion did not persist in the disposable database")
print("Verified reduce motion is saved in the disposable database.")
PY
printf 'Native motion captures saved under %s\n' "$pomy_captures"
