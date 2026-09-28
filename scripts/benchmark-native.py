#!/usr/bin/env python3
"""Measure native Pomy startup and process usage in a private headless Sway session.

Run under a fresh D-Bus session, for example:
  dbus-run-session -- python3 scripts/benchmark-native.py \
    --binary target/release-build/release/pomy \
    --fixture /path/to/disposable-fixture \
    --output artifacts/benchmark-2026-09-28/native.json --repeats 3

Only processes started by this script are stopped. Process statistics are read from
/proc; this script never accesses another process's memory.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any
import tomllib


WINDOW_APP_ID = "org.pomy.Pomy"
WINDOW_SIZE = (1280, 900)
DEFAULT_PHASE_SECONDS = 8.0
SAMPLE_INTERVAL = 0.25
SHADER_WARMUP_SECONDS = 3.0
POLL_INTERVAL = 0.1
MIB = 1024 * 1024


def log(message: str) -> None:
    print(message, flush=True)


def require_tools() -> None:
    missing = [name for name in ("sway", "swaymsg", "wtype", "grim") if shutil.which(name) is None]
    if missing:
        raise RuntimeError("Missing required tools: " + ", ".join(missing))


def binary_hash(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def workspace_version() -> str | None:
    manifest = Path(__file__).resolve().parents[1] / "Cargo.toml"
    try:
        with manifest.open("rb") as stream:
            return tomllib.load(stream)["workspace"]["package"]["version"]
    except (OSError, KeyError, tomllib.TOMLDecodeError):
        return None


def system_memory_bytes() -> int | None:
    try:
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal:"):
                return int(line.split()[1]) * 1024
    except (OSError, ValueError, IndexError):
        return None
    return None


def cpu_model() -> str | None:
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.lower().startswith(("model name", "hardware")):
                return line.split(":", 1)[1].strip()
    except (OSError, IndexError):
        pass
    return platform.processor() or None


def sway_version() -> str | None:
    try:
        result = subprocess.run(
            ["sway", "--version"], capture_output=True, text=True, timeout=3, check=False
        )
        return (result.stdout or result.stderr).strip().splitlines()[0]
    except (OSError, subprocess.TimeoutExpired, IndexError):
        return None


def prepare_fixture(source: Path, target: Path, reduce_motion: bool) -> None:
    if not (source / "pomy.db").is_file():
        raise RuntimeError(f"Fixture directory must contain pomy.db: {source}")
    shutil.copytree(source, target, dirs_exist_ok=True)
    database = target / "pomy.db"
    import sqlite3

    with sqlite3.connect(database, timeout=5) as connection:
        row = connection.execute("SELECT payload FROM app_state WHERE id = 1").fetchone()
        if row is None:
            raise RuntimeError("Fixture pomy.db has no app_state row with id=1")
        state = json.loads(row[0])
        preferences = state.get("preferences")
        if not isinstance(preferences, dict):
            raise RuntimeError("Fixture app_state payload has no preferences object")
        preferences["reduce_motion"] = reduce_motion
        connection.execute(
            "UPDATE app_state SET payload = ? WHERE id = 1",
            (json.dumps(state, separators=(",", ":")),),
        )
        connection.commit()
        connection.execute("PRAGMA wal_checkpoint(TRUNCATE)")


def read_process(pid: int, clock_ticks: int) -> dict[str, int] | None:
    """Read CPU counters, current RSS, and lifetime VmHWM from procfs."""
    try:
        stat = Path(f"/proc/{pid}/stat").read_text()
        # comm is parenthesized and can itself contain spaces or parentheses.
        close = stat.rfind(")")
        fields = stat[close + 2 :].split()  # field 3 onward
        user_ticks, system_ticks = int(fields[11]), int(fields[12])  # fields 14 and 15
        status = Path(f"/proc/{pid}/status").read_text().splitlines()
        values: dict[str, int] = {}
        for line in status:
            if line.startswith(("VmRSS:", "VmHWM:")):
                key, raw, *_ = line.split()
                values[key[:-1]] = int(raw) * 1024
        if "VmRSS" not in values:
            return None
        return {
            "cpu_ns": int((user_ticks + system_ticks) * 1_000_000_000 / clock_ticks),
            "rss_bytes": values["VmRSS"],
            "hwm_bytes": values.get("VmHWM", values["VmRSS"]),
        }
    except (OSError, ValueError, IndexError):
        return None


def summarize_phase(pid: int, phase: str, seconds: float, during=None) -> dict[str, Any]:
    ticks = int(os.sysconf("SC_CLK_TCK"))
    started = time.monotonic()
    samples: list[dict[str, int]] = []
    deadline = started + seconds
    action_done = False
    action_process: subprocess.Popen[Any] | None = None
    try:
        while True:
            sample = read_process(pid, ticks)
            if sample is None:
                raise RuntimeError(f"Pomy process {pid} disappeared during {phase}")
            samples.append(sample)
            if during is not None and not action_done:
                action_done = True
                action_process = during()
            now = time.monotonic()
            if now >= deadline:
                break
            time.sleep(min(SAMPLE_INTERVAL, max(0.0, deadline - now)))
        sample_ended = time.monotonic()
        if action_process is not None:
            action_process.wait(timeout=3)
            if action_process.returncode:
                raise RuntimeError(f"Input process failed during {phase} (status {action_process.returncode})")
    except BaseException:
        terminate_owned(action_process, grace=0.5)
        raise
    elapsed = sample_ended - started
    cpu_seconds = (samples[-1]["cpu_ns"] - samples[0]["cpu_ns"]) / 1_000_000_000
    rss = [sample["rss_bytes"] / MIB for sample in samples]
    hwm = [sample["hwm_bytes"] / MIB for sample in samples]
    return {
        "name": phase,
        "wall_seconds": elapsed,
        "cpu_seconds": cpu_seconds,
        "cpu_percent_one_core_100": 100.0 * cpu_seconds / elapsed,
        "sample_count": len(samples),
        "rss_mib": {
            "min": min(rss),
            "median": statistics.median(rss),
            "peak": max(rss),
        },
        "vmhwm_mib_peak": max(hwm),
    }


def sway_command(arguments: list[str], *, timeout: float = 5) -> str:
    result = subprocess.run(
        ["swaymsg", *arguments],
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(f"swaymsg {' '.join(arguments)} failed: {result.stderr.strip()}")
    return result.stdout


def iter_nodes(tree: dict[str, Any]):
    yield tree
    for child in tree.get("nodes", []) + tree.get("floating_nodes", []):
        yield from iter_nodes(child)


def window_present(pid: int) -> bool:
    try:
        tree = json.loads(sway_command(["-t", "get_tree", "-r"], timeout=3))
    except (RuntimeError, subprocess.TimeoutExpired, json.JSONDecodeError):
        return False
    return any(
        node.get("app_id") == WINDOW_APP_ID and int(node.get("pid") or -1) == pid
        for node in iter_nodes(tree)
    )


def wait_for_window(pid: int, present: bool, timeout: float, process: subprocess.Popen[Any]) -> float:
    started = time.monotonic()
    deadline = started + timeout
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"Pomy exited with status {process.returncode} while waiting for window")
        if window_present(pid) == present:
            return time.monotonic() - started
        time.sleep(POLL_INTERVAL)
    state = "map" if present else "unmap"
    raise RuntimeError(f"Pomy window did not {state} within {timeout:g}s")


def run_navigation(seconds: float, env: dict[str, str]) -> subprocess.Popen[Any]:
    # The first Tab focuses Timer. Continue through Settings, then return to
    # Timer with six Shift+Tab steps.
    delay_ms = max(10, int((seconds * 1000 - 500) / 26))
    keys: list[str] = []
    for _ in range(7):
        keys.extend(["-s", str(delay_ms), "-k", "Tab", "-s", str(delay_ms), "-k", "Return"])
    for _ in range(6):
        keys.extend(["-s", str(delay_ms), "-M", "shift", "-k", "Tab", "-m", "shift", "-s", str(delay_ms), "-k", "Return"])
    return subprocess.Popen(
        ["wtype", *keys],
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        close_fds=True,
    )


def close_to_tray(pid: int) -> None:
    # Include both app_id and our own pid in the private Sway criterion.
    sway_command([f'[app_id="{WINDOW_APP_ID}" pid="{pid}"]', "kill"])


def invoke_existing(binary: Path, data_dir: Path, env: dict[str, str]) -> None:
    result = subprocess.run(
        [str(binary), "--data-dir", str(data_dir)],
        env=env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        timeout=5,
        check=False,
    )
    # Pomy's single-instance notifier may report either success or an already
    # running exit status; mapped-window polling is the authoritative wake test.
    if result.returncode not in (0, 1):
        raise RuntimeError(f"Pomy relaunch returned unexpected status {result.returncode}")


def terminate_owned(process: subprocess.Popen[Any] | None, grace: float = 2.0) -> None:
    if process is None or process.poll() is not None:
        if process is not None:
            process.wait()
        return
    process.terminate()
    try:
        process.wait(timeout=grace)
    except subprocess.TimeoutExpired:
        process.kill()
        process.wait()


def phase_trial(
    binary: Path,
    fixture: Path,
    data_dir: Path,
    reduce_motion: bool,
    trial_index: int,
    app_log: Path,
    keyboard_process: subprocess.Popen[Any],
    app_env: dict[str, str],
    seconds: float,
    screenshot: Path,
) -> dict[str, Any]:
    prepare_fixture(fixture, data_dir, reduce_motion)
    app_stream = app_log.open("wb")
    process: subprocess.Popen[Any] | None = None
    phases: list[dict[str, Any]] = []
    try:
        spawn_time = time.monotonic()
        process = subprocess.Popen(
            [str(binary), "--data-dir", str(data_dir)],
            stdin=subprocess.DEVNULL,
            stdout=app_stream,
            stderr=subprocess.STDOUT,
            env=app_env,
            close_fds=True,
        )
        wait_for_window(process.pid, True, timeout=30, process=process)
        spawn_to_mapped = time.monotonic() - spawn_time
        # Avoid charging one-time GL/font/shader setup to steady-state samples.
        time.sleep(SHADER_WARMUP_SECONDS)

        log(f"trial {trial_index}: reduce_motion={str(reduce_motion).lower()} mapped in {spawn_to_mapped:.2f}s; sampling idle")
        phases.append(summarize_phase(process.pid, "foreground_idle", seconds))

        log(f"trial {trial_index}: sampling native keyboard navigation")
        navigation_error = None
        try:
            phases.append(
                summarize_phase(
                    process.pid,
                    "navigation",
                    seconds,
                    during=lambda: run_navigation(seconds, app_env),
                )
            )
        except (OSError, subprocess.SubprocessError) as error:
            navigation_error = str(error)
        if navigation_error:
            raise RuntimeError(f"Navigation input failed: {navigation_error}")
        if keyboard_process.poll() is not None:
            raise RuntimeError("The private wtype virtual keyboard exited during navigation")
        # Capture the selected-page endpoint after the timed sample has ended.
        subprocess.run(
            ["grim", str(screenshot)],
            env=app_env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
            check=True,
            timeout=5,
        )

        close_to_tray(process.pid)
        unmap_seconds = wait_for_window(process.pid, False, timeout=5, process=process)
        if process.poll() is not None:
            raise RuntimeError("Pomy exited after its own window was closed")
        log(f"trial {trial_index}: own window hidden in {unmap_seconds:.2f}s; sampling hidden idle")
        phases.append(summarize_phase(process.pid, "hidden_idle", seconds))

        # Relaunch requests the existing instance to show; Ctrl+Q then exercises
        # Pomy's normal save-and-quit path. This touches only this trial's data dir.
        invoke_existing(binary, data_dir, app_env)
        wake_seconds = wait_for_window(process.pid, True, timeout=5, process=process)
        subprocess.run(["wtype", "-M", "ctrl", "-k", "q", "-m", "ctrl"], check=True, timeout=3)
        try:
            process.wait(timeout=8)
        except subprocess.TimeoutExpired as error:
            raise RuntimeError("Pomy did not exit after Ctrl+Q") from error
        if process.returncode != 0:
            raise RuntimeError(f"Pomy exited with status {process.returncode} after Ctrl+Q")
        log(f"trial {trial_index}: app quit cleanly after wake ({wake_seconds:.2f}s)")
        return {
            "trial": trial_index,
            "reduce_motion": reduce_motion,
            "spawn_to_mapped_window_seconds": spawn_to_mapped,
            "window_map_poll_resolution_seconds": POLL_INTERVAL,
            "shader_warmup_seconds_excluded": SHADER_WARMUP_SECONDS,
            "phases": phases,
            "navigation_screenshot": str(screenshot),
            "navigation_input": "first Tab+Return focuses Timer; forward through Settings; six Shift+Tab+Return steps back to Timer",
        }
    finally:
        terminate_owned(process)
        app_stream.close()


def start_private_sway(runtime: Path, base_env: dict[str, str]) -> tuple[subprocess.Popen[Any], str, str, Any]:
    config = runtime / "sway.conf"
    config.write_text(
        f"output HEADLESS-1 mode {WINDOW_SIZE[0]}x{WINDOW_SIZE[1]}\n"
        "default_border none\nseat seat0 fallback true\n"
    )
    log_stream = (runtime / "sway.log").open("wb")
    sway = subprocess.Popen(
        ["sway", "-c", str(config)],
        env=base_env,
        stdin=subprocess.DEVNULL,
        stdout=log_stream,
        stderr=subprocess.STDOUT,
        close_fds=True,
    )
    try:
        deadline = time.monotonic() + 20
        wayland_name = None
        sway_socket = None
        while time.monotonic() < deadline:
            if sway.poll() is not None:
                raise RuntimeError(f"Private Sway exited with status {sway.returncode}; see {runtime / 'sway.log'}")
            sockets = sorted(runtime.glob("wayland-*"))
            ipc = sorted(runtime.glob("sway-ipc.*.sock"))
            wayland = next((path for path in sockets if path.is_socket()), None)
            ipc_path = next((path for path in ipc if path.is_socket()), None)
            if wayland and ipc_path:
                wayland_name, sway_socket = wayland.name, str(ipc_path)
                break
            time.sleep(POLL_INTERVAL)
        if not wayland_name or not sway_socket:
            raise RuntimeError(f"Private Sway did not create sockets; see {runtime / 'sway.log'}")
        env = {**base_env, "WAYLAND_DISPLAY": wayland_name, "SWAYSOCK": sway_socket}
        return sway, wayland_name, sway_socket, (log_stream, env)
    except BaseException:
        terminate_owned(sway)
        log_stream.close()
        raise


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument("--fixture", required=True, type=Path, help="unused source directory containing pomy.db")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--repeats", required=True, type=int)
    parser.add_argument(
        "--seconds",
        type=float,
        default=DEFAULT_PHASE_SECONDS,
        help=f"duration of each sampled phase (default: {DEFAULT_PHASE_SECONDS:g}s)",
    )
    args = parser.parse_args()
    if args.repeats < 1:
        parser.error("--repeats must be at least 1")
    if not 0.5 <= args.seconds <= 3600:
        parser.error("--seconds must be between 0.5 and 3600")
    args.binary = args.binary.resolve(strict=True)
    args.fixture = args.fixture.resolve(strict=True)
    if not args.binary.is_file() or not os.access(args.binary, os.X_OK):
        parser.error(f"--binary must be an executable file: {args.binary}")
    if not args.fixture.is_dir() or not (args.fixture / "pomy.db").is_file():
        parser.error(f"--fixture must be a directory containing pomy.db: {args.fixture}")
    return args


def save_results(path: Path, metadata: dict[str, Any]) -> None:
    temporary = path.with_name(f".{path.name}.{os.getpid()}.tmp")
    temporary.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    os.replace(temporary, path)


def preserve_failure_logs(runtime: Path, output_parent: Path) -> list[str]:
    copied: list[str] = []
    for log_path in sorted(runtime.glob("*.log")):
        destination = output_parent / f"{runtime.name}-{log_path.name}"
        try:
            shutil.copy2(log_path, destination)
            copied.append(str(destination))
        except OSError:
            continue
    return copied


def main() -> int:
    args = parse_args()
    require_tools()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    clock_ticks = int(os.sysconf("SC_CLK_TCK"))
    metadata: dict[str, Any] = {
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "binary": str(args.binary),
        "binary_sha256": binary_hash(args.binary),
        "workspace_version": workspace_version(),
        "binary_help_first_line": None,
        "fixture_source": str(args.fixture),
        "repeats": args.repeats,
        "system": {
            "kernel": platform.release(),
            "platform": platform.platform(),
            "cpu_model": cpu_model(),
            "logical_cpus": os.cpu_count(),
            "memory_bytes": system_memory_bytes(),
            "clock_ticks_per_second": clock_ticks,
            "sway_version": sway_version(),
            "software_gl": {
                "WLR_BACKENDS": "headless",
                "WLR_RENDERER": "gles2",
                "WLR_RENDERER_ALLOW_SOFTWARE": "1",
                "LIBGL_ALWAYS_SOFTWARE": "1",
            },
        },
        "method": {
            "window_present_proxy": "Sway mapped window with app_id and child pid match; not first photon",
            "window_poll_interval_seconds": POLL_INTERVAL,
            "process_statistics": "child-only /proc/PID/stat CPU ticks and /proc/PID/status VmRSS/VmHWM",
            "rss_mib": "1024*1024 bytes per MiB",
            "cpu_percent": "100 * child CPU seconds / wall seconds; one core equals 100%",
            "phase_seconds": args.seconds,
            "sample_interval_seconds": SAMPLE_INTERVAL,
            "shader_warmup_seconds_excluded": SHADER_WARMUP_SECONDS,
            "screenshot_capture": "grim captures each navigation endpoint after its timed phase; visual endpoint evidence only",
        },
        "trials": [],
        "status": "running",
    }
    try:
        help_result = subprocess.run(
            [str(args.binary), "--help"], capture_output=True, text=True, timeout=5, check=False
        )
        if help_result.stdout:
            metadata["binary_help_first_line"] = help_result.stdout.splitlines()[0]
    except (OSError, subprocess.TimeoutExpired):
        pass

    save_results(args.output, metadata)
    runtime = Path(tempfile.mkdtemp(prefix="pomy-wayland.", dir="/tmp"))
    runtime.chmod(0o700)
    os.environ["XDG_RUNTIME_DIR"] = str(runtime)
    base_env = os.environ.copy()
    base_env.update(
        {
            "WLR_BACKENDS": "headless",
            "WLR_RENDERER": "gles2",
            "WLR_RENDERER_ALLOW_SOFTWARE": "1",
            "LIBGL_ALWAYS_SOFTWARE": "1",
            "WLR_LIBINPUT_NO_DEVICES": "1",
            "XDG_SESSION_TYPE": "wayland",
            "XDG_CURRENT_DESKTOP": "sway",
        }
    )
    for key in ("DISPLAY", "WAYLAND_DISPLAY", "SWAYSOCK", "XAUTHORITY"):
        base_env.pop(key, None)

    sway: subprocess.Popen[Any] | None = None
    keyboard: subprocess.Popen[Any] | None = None
    sway_log = None
    trials: list[dict[str, Any]] = []
    failure: BaseException | None = None
    try:
        sway, wayland, sway_socket, resources = start_private_sway(runtime, base_env)
        sway_log, app_env = resources
        os.environ.update({"WAYLAND_DISPLAY": wayland, "SWAYSOCK": sway_socket})
        # Use a private long-lived virtual keyboard so repeated wtype input has
        # a registered Wayland device throughout the measured trials.
        keyboard = subprocess.Popen(
            ["wtype", "-s", str(max(90_000, int(args.repeats * 2 * (args.seconds * 3 + SHADER_WARMUP_SECONDS + 20) * 1000 + 30_000)))],
            env=app_env,
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            close_fds=True,
        )
        time.sleep(0.5)
        if keyboard.poll() is not None:
            raise RuntimeError("Could not start the private wtype virtual keyboard")
        os.environ.update(app_env)
        for key in ("DISPLAY", "XAUTHORITY"):
            os.environ.pop(key, None)

        for index in range(args.repeats * 2):
            pair, slot = divmod(index, 2)
            # Alternate motion ordering each repeat: false/true, true/false, ...
            reduced = bool(slot ^ (pair % 2))
            data_dir = runtime / f"trial-{index + 1}-data"
            log(f"starting trial {index + 1}/{args.repeats * 2} (reduced_motion={str(reduced).lower()})")
            trial = phase_trial(
                args.binary,
                args.fixture,
                data_dir,
                reduced,
                index + 1,
                runtime / f"pomy-{index + 1}.log",
                keyboard,
                app_env,
                args.seconds,
                args.output.parent / f"trial-{index + 1}-navigation.png",
            )
            trials.append(trial)
            metadata["trials"] = trials
            save_results(args.output, metadata)
    except BaseException as error:
        failure = error
        metadata["status"] = "failed"
        metadata["error"] = str(error)
        metadata["trials"] = trials
        raise
    finally:
        try:
            if failure is not None:
                metadata["failure_logs"] = preserve_failure_logs(runtime, args.output.parent)
                save_results(args.output, metadata)
            else:
                metadata["status"] = "complete"
                metadata["trials"] = trials
                save_results(args.output, metadata)
        finally:
            terminate_owned(keyboard)
            terminate_owned(sway)
            if sway_log is not None:
                sway_log.close()
            shutil.rmtree(runtime, ignore_errors=True)

    log(f"wrote {len(trials)} trials to {args.output}")
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except KeyboardInterrupt:
        log("interrupted; private benchmark processes have been cleaned up")
        raise SystemExit(130)
    except Exception as error:
        log(f"benchmark-native: {error}")
        raise SystemExit(1)
