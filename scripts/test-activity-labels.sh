#!/bin/sh
# Run with: dbus-run-session -- sh scripts/test-activity-labels.sh
# All UI interaction and the database stay inside this private headless session.
set -eu
pomy_run=$(mktemp -d /tmp/pomy-wayland.XXXXXX)
chmod 700 "$pomy_run"
export XDG_RUNTIME_DIR="$pomy_run"
export WLR_BACKENDS=headless WLR_RENDERER=gles2 WLR_RENDERER_ALLOW_SOFTWARE=1 LIBGL_ALWAYS_SOFTWARE=1 WLR_LIBINPUT_NO_DEVICES=1
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=sway
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK
printf '%s\n' 'output HEADLESS-1 mode 1280x900' 'default_border none' 'seat seat0 fallback true' > "$pomy_run/sway.conf"
sway -c "$pomy_run/sway.conf" > "$pomy_run/sway.log" 2>&1 &
pomy_compositor=$!
trap 'if [ -n "${pomy_typing_keyboard:-}" ]; then kill "$pomy_typing_keyboard" 2>/dev/null || true; wait "$pomy_typing_keyboard" 2>/dev/null || true; fi; if [ -n "${pomy_keyboard:-}" ]; then kill "$pomy_keyboard" 2>/dev/null || true; wait "$pomy_keyboard" 2>/dev/null || true; fi; if [ -n "${pomy_app:-}" ]; then kill "$pomy_app" 2>/dev/null || true; fi; kill "$pomy_compositor" 2>/dev/null || true' EXIT
pomy_attempt=0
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
sleep 1
mkdir -p artifacts

# Reach Activity through the existing visible sidebar controls.
wtype -s 500 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Tab -s 500 -k Return -s 750
grim artifacts/activity-labels-dark.png

# The first application row is the long-name layout sample. Keep this
# coordinate beside the capture sequence so it follows the visible row.
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 965 840 965 840 artifacts/activity-labels-classify-click.png
sleep 1
grim artifacts/activity-labels-classify-dark.png
# Keep a private virtual keyboard registered during pointer focus and typing.
wtype -s 15000 &
pomy_keyboard=$!
sleep 0.5
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 650 374 650 374 artifacts/activity-labels-class-focused-click.png
wtype -M ctrl -k a -m ctrl Work -s 15000 &
pomy_typing_keyboard=$!
sleep 1
grim artifacts/activity-labels-class-focused.png
kill "$pomy_typing_keyboard" 2>/dev/null || true
wait "$pomy_typing_keyboard" 2>/dev/null || true
pomy_typing_keyboard=
kill "$pomy_keyboard" 2>/dev/null || true
wait "$pomy_keyboard" 2>/dev/null || true
pomy_keyboard=
wtype -s 500 -k Escape -s 500

POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/activity-labels-light-theme-click.png
sleep 1
grim artifacts/activity-labels-light.png
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 965 840 965 840 artifacts/activity-labels-classify-light-click.png
sleep 1
grim artifacts/activity-labels-classify-light.png
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 650 374 650 374 artifacts/activity-labels-class-focused-light-click.png
sleep 1
grim artifacts/activity-labels-class-focused-light.png

swaymsg output HEADLESS-1 mode 760x560 > /dev/null
sleep 1
grim artifacts/activity-labels-classify-narrow.png
wtype -s 500 -k Escape -s 500
grim artifacts/activity-labels-narrow.png
POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 707 474 707 474 artifacts/activity-labels-search-narrow-focus-click.png
sleep 1
grim artifacts/activity-labels-search-narrow-focused.png
wtype -s 500 -M ctrl -k q -m ctrl -s 1000
pomy_attempt=0
while kill -0 "$pomy_app" 2>/dev/null; do
    [ "$pomy_attempt" -lt 50 ] || { printf 'Quit did not stop the Activity labels smoke Pomy\n' >&2; exit 1; }
    sleep 0.1
    pomy_attempt=$((pomy_attempt + 1))
done
pomy_app=
cat "$pomy_run/app.log"
