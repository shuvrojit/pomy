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
trap 'if [ -n "${pomy_app:-}" ]; then kill "$pomy_app" 2>/dev/null || true; fi; if [ -n "${pomy_tray_host:-}" ]; then kill "$pomy_tray_host" 2>/dev/null || true; fi; kill "$pomy_compositor" 2>/dev/null || true' EXIT
pomy_attempt=0
# Software rendering can take longer to initialize while Rust builds are active.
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
if [ "${POMY_UI_SMOKE:-0}" = 1 ]; then
    pomy_smoke_seconds=45
    if [ "${POMY_TRAY_SMOKE:-0}" = 1 ]; then
        printf '%s\n' '{"modules-right": ["tray"]}' > "$pomy_run/waybar.json"
        printf '%s\n' '* { font-size: 12px; }' > "$pomy_run/waybar.css"
        waybar -c "$pomy_run/waybar.json" -s "$pomy_run/waybar.css" > "$pomy_run/waybar.log" 2>&1 &
        pomy_tray_host=$!
        gdbus wait --session --timeout 10 org.kde.StatusNotifierWatcher
    fi
    if [ "${POMY_BACKGROUND_SMOKE:-0}" = 1 ] || [ "${POMY_TRAY_SMOKE:-0}" = 1 ]; then
        pomy_smoke_seconds=90
        if [ "${POMY_TRAY_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=120; fi
        cargo build -p pomy --example background_probe --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_USAGE_SMOKE:-0}" = 1 ]; then
        pomy_smoke_seconds=90
        cargo build -p pomy --locked --target-dir target/desktop -j 2
        cargo build -p pomy --example usage_fixture --locked --target-dir target/desktop -j 2
        cargo run -p pomy --example usage_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data/pomy.db"
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_SESSION_SMOKE:-0}" = 1 ]; then
        pomy_smoke_seconds=90
        cargo build -p pomy --locked --target-dir target/desktop -j 2
        cargo run -p pomy --example session_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data"
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_ACTIVITY_SETTINGS_SMOKE:-0}" = 1 ]; then
        cargo build -p pomy --locked --target-dir target/desktop -j 2
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_TIMER_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=65; fi
    if [ "${POMY_SETTINGS_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=65; fi
    if [ "${POMY_EDITOR_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=65; fi
    if [ "${POMY_LOGGER_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=90; fi
    if [ "${POMY_AUTO_BACKUP_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=65; fi
    if [ "${POMY_BOARD_COMPOSER_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=65; fi
    if [ "${POMY_BOARD_OPTIONS_SMOKE:-0}" = 1 ]; then pomy_smoke_seconds=65; fi
    if [ "${POMY_BOARD_DRAG_SMOKE:-0}" = 1 ]; then
        pomy_smoke_seconds=65
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_TRAY_SMOKE:-0}" = 1 ]; then
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_EDITOR_SMOKE:-0}" = 1 ]; then
        pomy_smoke_seconds=65
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_BOARD_COMPOSER_SMOKE:-0}" = 1 ]; then
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_BOARD_OPTIONS_SMOKE:-0}" = 1 ]; then
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_LOGGER_SMOKE:-0}" = 1 ]; then
        cargo build -p pomy --example logger_fixture --locked --target-dir target/desktop -j 2
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_AUTO_BACKUP_SMOKE:-0}" = 1 ]; then
        cargo build -p pomy --example auto_backup_fixture --locked --target-dir target/desktop -j 2
        cargo build -p pomy-platform --example drag_pointer --locked --target-dir target/desktop -j 2
    fi
    if [ "${POMY_TIMER_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example timer_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data"
    elif [ "${POMY_ANALYTICS_SMOKE:-0}" = 1 ]; then
        pomy_smoke_seconds=90
        cargo run -p pomy --example analytics_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data"
    elif [ "${POMY_LOGGER_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example logger_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data"
    elif [ "${POMY_AUTO_BACKUP_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example auto_backup_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data"
    elif [ "${POMY_BOARD_SMOKE:-0}" = 1 ] || [ "${POMY_BOARD_DRAG_SMOKE:-0}" = 1 ] || [ "${POMY_EDITOR_SMOKE:-0}" = 1 ] || [ "${POMY_BOARD_COMPOSER_SMOKE:-0}" = 1 ] || [ "${POMY_BOARD_OPTIONS_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example board_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data"
    fi
    "${POMY_BINARY:-target/desktop/debug/pomy}" --data-dir "$pomy_run/data" --smoke-seconds "$pomy_smoke_seconds" > "$pomy_run/app.log" 2>&1 &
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
    grim artifacts/timer.png
    if [ "${POMY_BOARD_COMPOSER_SMOKE:-0}" = 1 ]; then
        # The first two sidebar entries are Timer and Boards. Normalize the
        # theme, then open the composer from its visible toolbar action.
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 164 858 164 858 artifacts/board-composer-dark-click.png
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1175 42 1175 42 artifacts/board-composer-open.png
        sleep 1
        grim artifacts/board-composer-dark.png
        # Dismiss the empty draft before changing theme so the modal backdrop
        # does not intercept the sidebar click, then reopen in Light mode.
        wtype -s 500 -k Escape -s 750
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/board-composer-light-click.png
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1175 42 1175 42 artifacts/board-composer-light-open.png
        sleep 1
        grim artifacts/board-composer-light.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        grim artifacts/board-composer-narrow.png
        # The name field receives focus on open; Enter creates the board.
        wtype -s 500 'Native board' -s 500 -k Return -s 1000 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_BOARD_OPTIONS_SMOKE:-0}" = 1 ]; then
        # Use the disposable pointer helper for popup captures. Coordinates
        # are kept here beside the screenshots so they can be updated with UI geometry.
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1178 192 1178 192 artifacts/options-board-dark-click.png
        sleep 1
        grim artifacts/options-board-dark.png
        wtype -s 500 -k Escape -s 500
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 350 291 350 291 artifacts/options-column-dark-click.png
        sleep 1
        grim artifacts/options-column-dark.png
        wtype -s 500 -k Escape -s 500
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/options-light-theme-click.png
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1178 192 1178 192 artifacts/options-board-light-click.png
        sleep 1
        grim artifacts/options-board-light.png
        wtype -s 500 -k Escape -s 500
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 350 291 350 291 artifacts/options-column-light-click.png
        sleep 1
        grim artifacts/options-column-light.png
        wtype -s 500 -k Escape -s 500
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1044 309 1044 309 artifacts/options-board-narrow-click.png
        sleep 1
        grim artifacts/options-board-narrow.png
        wtype -s 500 -k Escape -s 500
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 589 467 589 467 artifacts/options-column-narrow-click.png
        sleep 1
        grim artifacts/options-column-narrow.png
        wtype -s 500 -k Escape -s 500 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_EDITOR_SMOKE:-0}" = 1 ]; then
        # Open Boards from the keyboard, then use the private pointer for the
        # first card's Edit action. The modal owns focus after this click.
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 354 423 354 423 artifacts/editor-click.png
        grim artifacts/editor-dark.png
        # Title is focused on open. Tab order is Write, Preview, Description,
        # Estimate, Save, Cancel after the title (Close is before the title).
        wtype -s 500 -M ctrl -k a -m ctrl -s 500 'Plan the onboarding flow' -s 1000
        grim artifacts/editor-title.png
        wtype -s 500 -k Tab -s 500 -k Tab -s 500 -k Tab -s 750
        grim artifacts/editor-description-focus.png
        wtype -s 500 -M ctrl -k a -m ctrl -s 500 '**First** draft' -s 1000
        grim artifacts/editor-description.png
        wtype -s 500 -k Tab -s 500 -M ctrl -k a -m ctrl -s 500 '45' -s 500 -k Return -s 750
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 460 411 460 411 artifacts/editor-preview-click.png
        grim artifacts/editor-preview.png
        wtype -s 500 -M ctrl -k Return -m ctrl -s 1500
        # Click the known Light theme button in the wide navigation rail, then
        # reopen the editor and capture the light modal at both window sizes.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/editor-light-click.png
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 354 423 354 423 artifacts/editor-light-click.png
        grim artifacts/editor-light.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        grim artifacts/editor-narrow.png
        wtype -s 500 -k Escape -s 500 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_BOARD_DRAG_SMOKE:-0}" = 1 ]; then
        wtype -s 1000 -k Tab -s 750 -k Tab -s 750 -k Return -s 1000
        grim artifacts/board-drag-before.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 400 385 720 408 artifacts/board-dragging.png
        grim artifacts/board-drag-moved.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 750 520 720 335 artifacts/board-reordering.png
        grim artifacts/board-drag-after.png
        wtype -s 1000 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_LOGGER_SMOKE:-0}" = 1 ]; then
        # The first five sidebar entries are Timer, Boards, History, Activity, and Logger.
        wtype -s 1000 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 750 -k Tab -s 1000 -k Return -s 1000
        grim artifacts/logger-dark.png
        # Click the daily editor, then use the private virtual keyboard to
        # replace today's draft. This keeps the text entry independent of the
        # Logger toolbar's optional date controls.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 500 300 500 300 artifacts/logger-editor-click.png
        wtype -s 300 -M ctrl -k a -m ctrl -s 250 'Today note saved by native smoke.' -s 1200
        grim artifacts/logger-today-edited.png
        # Open the native calendar while today's edited draft is selected. The
        # popup sits below the Calendar toolbar button in the wide layout.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 822 114 822 114 artifacts/logger-calendar-click.png
        sleep 0.5
        grim artifacts/calendar-dark.png
        # Find the nearest prior month with a six-week grid, then restore the
        # current month so the seeded yesterday entry can be selected.
        pomy_sixweek_steps=$(python3 -c 'import calendar,datetime; d=datetime.date.today().replace(day=1); n=0
while True:
    d=(d-datetime.timedelta(days=1)).replace(day=1); n+=1
    if calendar.monthrange(d.year,d.month)[0] + calendar.monthrange(d.year,d.month)[1] > 35: print(n); break')
        pomy_step=0
        while [ "$pomy_step" -lt "$pomy_sixweek_steps" ]; do
            POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 816 169 816 169 artifacts/logger-calendar-previous-month.png
            pomy_step=$((pomy_step + 1))
        done
        sleep 0.5
        grim artifacts/calendar-six-weeks.png
        pomy_step=0
        while [ "$pomy_step" -lt "$pomy_sixweek_steps" ]; do
            POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1098 169 1098 169 artifacts/logger-calendar-next-month.png
            pomy_step=$((pomy_step + 1))
        done
        sleep 0.5
        grim artifacts/calendar-navigation.png
        pomy_yesterday_previous=$(python3 -c 'import datetime; today=datetime.date.today(); print(int((today-datetime.timedelta(days=1)).month != today.month))')
        if [ "$pomy_yesterday_previous" -eq 1 ]; then
            POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 816 169 816 169 artifacts/logger-calendar-previous-month.png
            sleep 0.5
        fi
        pomy_date_pick=$(python3 -c 'import datetime; today=datetime.date.today(); yesterday=today-datetime.timedelta(days=1); first=yesterday.replace(day=1); start=first-datetime.timedelta(days=first.weekday()); index=(yesterday-start).days; print(818+(index%7)*46,241+(index//7)*42)')
        pomy_pick_x=${pomy_date_pick%% *}
        pomy_pick_y=${pomy_date_pick#* }
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer "$pomy_pick_x" "$pomy_pick_y" "$pomy_pick_x" "$pomy_pick_y" artifacts/logger-calendar-yesterday.png
        sleep 0.5
        # Select the seeded previous-day entry and show its rendered Markdown
        # and task link in Preview.
        grim artifacts/logger-previous-click.png
        sleep 0.5
        grim artifacts/logger-previous-write.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 375 213 375 213 artifacts/logger-preview-click.png
        sleep 0.5
        grim artifacts/logger-markdown-preview-dark.png
        # This is the established Light theme coordinate in the wide layout.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/logger-light-click.png
        sleep 1
        grim artifacts/logger-markdown-preview-light.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 822 114 822 114 artifacts/logger-calendar-light-click.png
        sleep 0.5
        grim artifacts/calendar-light.png
        wtype -s 500 -k Escape -s 1000
        # Capture a narrow editor with the previous-day Markdown loaded.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 302 213 302 213 artifacts/logger-write-click.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        grim artifacts/logger-narrow.png
        # Reposition the pointer helper coordinates for the 760x560 output.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 653 249 653 249 artifacts/logger-calendar-narrow-click.png
        sleep 0.5
        grim artifacts/calendar-narrow.png
        wtype -s 500 -k Escape -s 1000
        wtype -s 500 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_AUTO_BACKUP_SMOKE:-0}" = 1 ]; then
        # Settings is the seventh route after Timer, Boards, History, Activity, Logger, and Notes.
        wtype -s 1000 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Tab -s 1000 -k Return -s 1000
        # Drag the Settings scroll bar to Data and backups. The pointer helper
        # is guarded to this run's disposable Wayland compositor.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1252 250 1252 700 artifacts/settings-auto-backup-dark.png
        sleep 2
        # The Light theme control keeps its established wide-layout position.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/settings-auto-backup-light-click.png
        sleep 1
        grim artifacts/settings-auto-backup-light.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        # The 760x560 layout has a shorter scroll viewport; drag its scrollbar
        # again to keep the backup folder, interval, and status in view.
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1232 440 1232 700 artifacts/settings-auto-backup-narrow.png
        wtype -s 500 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_TRAY_SMOKE:-0}" = 1 ]; then
        python3 scripts/check-tray.py "$pomy_run/data" "$pomy_app"
    elif [ "${POMY_BACKGROUND_SMOKE:-0}" = 1 ]; then
        sh scripts/check-background.sh "$pomy_run/data" "$pomy_app" "${POMY_BINARY:-target/desktop/debug/pomy}"
    elif [ "${POMY_SESSION_SMOKE:-0}" = 1 ]; then
        wtype -s 500 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Return -s 1000
        swaymsg output HEADLESS-1 mode 1280x2600 > /dev/null
        sleep 1
        grim artifacts/session-timeline-dark.png
        swaymsg output HEADLESS-1 mode 1280x900 > /dev/null
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/session-timeline-theme-click.png
        swaymsg output HEADLESS-1 mode 1280x2600 > /dev/null
        sleep 1
        grim artifacts/session-timeline-light.png
        swaymsg output HEADLESS-1 mode 760x3400 > /dev/null
        sleep 1
        grim artifacts/session-timeline-narrow.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1252 220 1252 860 artifacts/session-timeline-compact-scroll.png
        grim artifacts/session-timeline-compact.png
        wtype -s 500 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_USAGE_SMOKE:-0}" = 1 ]; then
        pomy_binary=$(realpath "${POMY_BINARY:-target/desktop/debug/pomy}")
        python3 scripts/check-usage.py "$pomy_run/data/pomy.db" target/desktop/debug/examples/usage_fixture "$pomy_app" "$pomy_binary" "$pomy_run/data"
        # Reopen stays on the same disposable database. Inspect Activity at
        # ordinary and minimum window sizes using this compositor's pointer.
        wtype -s 500 -k Tab -s 250 -k Tab -s 250 -k Return -s 500 -k Tab -s 250 -k Tab -s 250 -k Return -s 1000
        swaymsg output HEADLESS-1 mode 1280x900 > /dev/null
        sleep 1
        grim artifacts/activity-dark.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/activity-light-theme-click.png
        sleep 1
        grim artifacts/activity-light.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        grim artifacts/activity-narrow.png
        wtype -s 500 -M ctrl -k q -m ctrl -s 1000
        pomy_attempt=0
        while kill -0 "$pomy_app" 2>/dev/null; do
            [ "$pomy_attempt" -lt 50 ] || { printf 'Quit did not stop the usage smoke Pomy\n' >&2; exit 1; }
            sleep 0.1
            pomy_attempt=$((pomy_attempt + 1))
        done
        target/desktop/debug/examples/usage_fixture "$pomy_run/data/pomy.db" --probe > "$pomy_run/usage-final.json"
        python3 - "$pomy_run/usage-final.json" <<'PY'
import json, re, sys
data = json.load(open(sys.argv[1]))
assert data['phase'] == 'Ready' and data['session'] is None, 'Usage smoke unexpectedly started focus'
rows = [row for row in data['usage'] if re.search(r'zenity', row.get('name') or '', re.I)]
assert rows and all(row['target'] is None and row['title'] is None for row in rows), rows
PY
    elif [ "${POMY_ACTIVITY_SETTINGS_SMOKE:-0}" = 1 ]; then
        # Open Activity, then follow its shortcut directly to the recording switch.
        wtype -s 500 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Tab -s 250 -k Return -s 750
        grim artifacts/activity-tracking-off.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 1160 40 1160 40 artifacts/activity-settings-open.png
        sleep 1
        grim artifacts/settings-activity-dark.png
        POMY_PRIVATE_POINTER=1 target/desktop/debug/examples/drag_pointer 75 858 75 858 artifacts/settings-activity-theme-click.png
        sleep 1
        grim artifacts/settings-activity-light.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        grim artifacts/settings-activity-narrow.png
        wtype -s 500 -M ctrl -k q -m ctrl -s 1000
    elif [ "${POMY_TIMER_SMOKE:-0}" = 1 ]; then
        cp artifacts/timer.png artifacts/timer-dark.png
        # Reach Light (ninth sidebar control), then the timer's task picker.
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        grim artifacts/timer-light.png
        swaymsg output HEADLESS-1 mode 760x560 > /dev/null
        sleep 1
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        grim artifacts/timer-picker-narrow.png
        wtype -s 1000 'landing' -s 1000
        sleep 0.5
        grim artifacts/timer-search.png
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        grim artifacts/timer-selected.png
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        grim artifacts/timer-focusing.png
    else
        # A virtual keyboard belongs only to this isolated Wayland connection.
        # Headless seats have no pointer device, so navigate accessible buttons by Tab.
        wtype -s 1000 -k Tab -s 1000
        pomy_previous=timer
        for pomy_page in boards history activity logger notes settings; do
            wtype -s 1000 -k Tab -s 1000 -k Return -s 1000
            sleep 0.5
            grim "artifacts/$pomy_page.png"
            if [ "${POMY_ANALYTICS_SMOKE:-0}" = 1 ] && [ "$pomy_page" = history ]; then
                swaymsg output HEADLESS-1 mode 1280x2600 > /dev/null
                sleep 1
                grim artifacts/analytics-details-dark.png
                swaymsg output HEADLESS-1 mode 1280x900 > /dev/null
                sleep 1
            fi
            if cmp -s "artifacts/$pomy_previous.png" "artifacts/$pomy_page.png"; then
                printf 'Navigation did not render %s\n' "$pomy_page" >&2
                exit 1
            fi
            pomy_previous=$pomy_page
        done
        # From Settings, skip New board and activate Light theme.
        wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
        grim artifacts/sidebar-light.png
        if [ "${POMY_SETTINGS_SMOKE:-0}" = 1 ]; then
            cp artifacts/settings.png artifacts/settings-dark.png
            cp artifacts/sidebar-light.png artifacts/settings-light.png
            swaymsg output HEADLESS-1 mode 760x560 > /dev/null
            sleep 1
            grim artifacts/settings-narrow.png
            # From Light, tab past Dark, collapse, Quit, appearance, and notifications to sound.
            wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k space -s 1000
            grim artifacts/settings-unsaved.png
        elif [ "${POMY_ANALYTICS_SMOKE:-0}" = 1 ]; then
            cp artifacts/history.png artifacts/analytics-dark.png
            # From Light, move back six sidebar controls to History.
            wtype -s 1000 -M shift -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -m shift -s 1000 -k Return -s 1000
            grim artifacts/analytics-light.png
            swaymsg output HEADLESS-1 mode 1280x2600 > /dev/null
            sleep 1
            grim artifacts/analytics-details-light.png
            swaymsg output HEADLESS-1 mode 1280x900 > /dev/null
            sleep 1
            wtype -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Return -s 1000
            grim artifacts/analytics-week.png
            wtype -s 1000 -k Tab -s 1000 -k Return -s 1000
            grim artifacts/analytics-month.png
            wtype -s 1000 -M shift -k Tab -s 1000 -k Tab -m shift -s 1000 -k Return -s 1000
            swaymsg output HEADLESS-1 mode 760x1100 > /dev/null
            sleep 1
            grim artifacts/analytics-stacked.png
            swaymsg output HEADLESS-1 mode 760x3400 > /dev/null
            sleep 1
            grim artifacts/analytics-details-narrow.png
            swaymsg output HEADLESS-1 mode 760x560 > /dev/null
            sleep 1
            grim artifacts/analytics-narrow.png
        elif [ "${POMY_BOARD_SMOKE:-0}" = 1 ]; then
            # From Light, move back seven sidebar controls to Boards.
            wtype -s 1000 -M shift -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -s 1000 -k Tab -m shift -s 1000 -k Return -s 1000
            grim artifacts/boards-light.png
            swaymsg output HEADLESS-1 mode 760x560 > /dev/null
            sleep 1
            grim artifacts/boards-narrow.png
        else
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
        fi
    fi
    wait "$pomy_app"
    pomy_app=
    cat "$pomy_run/app.log"
    if [ "${POMY_TIMER_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example timer_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data" --verify
    fi
    if [ "${POMY_BOARD_DRAG_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example board_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data" --verify-drag
    fi
    if [ "${POMY_EDITOR_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example board_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data" --verify-editor
    fi
    if [ "${POMY_BOARD_COMPOSER_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example board_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data" --verify-composer
    fi
    if [ "${POMY_LOGGER_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example logger_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data" --verify
    fi
    if [ "${POMY_AUTO_BACKUP_SMOKE:-0}" = 1 ]; then
        cargo run -p pomy --example auto_backup_fixture --locked --target-dir target/desktop -j 2 -- "$pomy_run/data" --verify
    fi
fi
