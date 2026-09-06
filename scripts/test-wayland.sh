#!/bin/sh
# Run with: dbus-run-session -- sh scripts/test-wayland.sh
# This creates and stops only its own headless compositor.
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
trap 'kill "$pomy_compositor" 2>/dev/null || true' EXIT
pomy_attempt=0
while [ "$pomy_attempt" -lt 50 ]; do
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
if [ "${POMY_UI_SMOKE:-0}" = 1 ]; then
    "${POMY_BINARY:-target/desktop/debug/pomy}" --data-dir "$pomy_run/data" --smoke-seconds 45 > "$pomy_run/app.log" 2>&1 &
    pomy_app=$!
    sleep 3
    mkdir -p artifacts
    grim artifacts/timer.png
    # A virtual keyboard belongs only to this isolated Wayland connection.
    # Headless seats have no pointer device, so navigate accessible buttons by Tab.
    wtype -s 1000 -k Tab -s 1000
    pomy_previous=timer
    for pomy_page in boards history settings; do
        wtype -s 1000 -k Tab -s 1000 -k Return -s 1000
        sleep 0.5
        grim "artifacts/$pomy_page.png"
        if cmp -s "artifacts/$pomy_previous.png" "artifacts/$pomy_page.png"; then
            printf 'Navigation did not render %s\n' "$pomy_page" >&2
            exit 1
        fi
        pomy_previous=$pomy_page
    done
    # From Settings, skip New board and activate Light theme.
    wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
    grim artifacts/sidebar-light.png
    # Skip Dark theme and activate the collapse button.
    wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
    grim artifacts/sidebar-collapsed-light.png
    # The preceding control in the icon rail switches to the opposite theme.
    wtype -s 1000 -M shift -k Tab -m shift -s 1000 -k Return -s 1000
    grim artifacts/sidebar-collapsed-dark.png
    for pomy_pair in 'settings sidebar-light' 'sidebar-light sidebar-collapsed-light' 'sidebar-collapsed-light sidebar-collapsed-dark'; do
        set -- $pomy_pair
        if cmp -s "artifacts/$1.png" "artifacts/$2.png"; then
            printf 'Sidebar control did not render %s\n' "$2" >&2
            exit 1
        fi
    done
    wait "$pomy_app"
    cat "$pomy_run/app.log"
fi
