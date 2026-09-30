"""Build and package Pomy on a native Linux, Windows, or macOS host."""
import argparse
import hashlib
import shutil
import subprocess
import tempfile
import json
import os
from pathlib import Path
import platform
import sys
import tomllib

# Keep even the first dry run free of project bytecode writes.
sys.dont_write_bytecode = True
import release

PLATFORMS = {
    "x86_64-unknown-linux-gnu": ("linux-x86_64", "deb,appimage", ["deb", "rpm", "AppImage", "tar.gz"]),
    "x86_64-pc-windows-msvc": ("windows-x86_64", "nsis", ["exe", "zip"]),
    "x86_64-apple-darwin": ("macos-x86_64", "app,dmg", ["dmg"]),
    "aarch64-apple-darwin": ("macos-aarch64", "app,dmg", ["dmg"]),
}


def native_target():
    arch = {"amd64": "x86_64", "arm64": "aarch64"}.get(platform.machine().lower(), platform.machine().lower())
    return {("Linux", "x86_64"): "x86_64-unknown-linux-gnu",
            ("Windows", "x86_64"): "x86_64-pc-windows-msvc",
            ("Darwin", "x86_64"): "x86_64-apple-darwin",
            ("Darwin", "aarch64"): "aarch64-apple-darwin"}.get((platform.system(), arch))


def build_plan(args, work=None):
    root = args.root.resolve()
    value = release.version(root)
    target = args.target or native_target()
    if target not in PLATFORMS:
        raise ValueError("Unsupported host; use --target with --dry-run to preview another platform")
    name, formats, extensions = PLATFORMS[target]
    if args.jobs < 1:
        raise ValueError("--jobs must be a positive integer")
    if args.platform and not name.startswith(args.platform + "-"):
        raise ValueError(f"This launcher requires a {args.platform} target")
    if args.portable_only:
        if name.startswith("macos"):
            raise ValueError("macOS requires the app bundle and DMG; omit --portable-only")
        extensions = ["zip" if name.startswith("windows") else "tar.gz"]
        formats = ""
    environment = {"CARGO_HTTP_MULTIPLEXING": "false"}
    if name.startswith("windows"):
        environment["CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS"] = "-C target-feature=+crt-static"
    elif name.startswith("macos"):
        environment["MACOSX_DEPLOYMENT_TARGET"] = "11.0"
    else:
        environment.update(APPIMAGE_EXTRACT_AND_RUN="1", NO_STRIP="1")
    toolchain = tomllib.loads((root / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    cargo = [os.environ.get("CARGO", "cargo"), f"+{toolchain}"]
    common = ["--locked", "--target-dir", str(root / "target/release-build"), "--target", target, "-j", str(args.jobs)]
    steps = [dict(name="Check formatting", argv=cargo + ["fmt", "--all", "--", "--check"]),
             dict(name="Clippy", argv=cargo + ["clippy", "--workspace", "--all-targets", *common, "--", "-D", "warnings"]),
             dict(name="Test workspace", argv=cargo + ["test", "--workspace", *common]),
             dict(name="Build executable", argv=cargo + ["build", "-p", "pomy", "--release", *common])]
    if args.skip_tests:
        steps = steps[-1:]
    else:
        steps.insert(0, dict(name="Test release tooling", argv=[sys.executable, str(root / "scripts/test-release.py")]))
    suffix = ".exe" if name.startswith("windows") else ""
    binary = root / "target/release-build" / target / "release" / ("pomy" + suffix)
    steps.append(dict(name="Verify executable version", argv=[str(binary), "--version"], expected=f"pomy {value}"))
    work = work or root / "artifacts/build-work/TEMPORARY"
    packages = work / "packages"
    config_file = work / "Packager.json"
    if not args.portable_only:
        tools_root = root / "target/release-tools" / target
        packager = tools_root / "bin" / ("cargo-packager" + suffix)
        steps.extend([
            dict(name="Install pinned packager locally", installed_binary=str(packager), installed_version="cargo-packager 0.11.8", argv=cargo + ["install", "cargo-packager", "--version", "0.11.8", "--locked", "--target", target, "--root", str(tools_root), "-j", str(args.jobs)]),
            dict(name="Generate isolated package configuration", action="config"),
            dict(name="Build native installers", argv=[str(packager), "--config", str(config_file), "--formats", formats]),
        ])
        if name.startswith("linux"):
            steps.extend([
                dict(name="Check AppImage version", argv=[str(packages / "*.AppImage"), "--version"], extension="AppImage", artifact_index=0, expected=f"pomy {value}"),
                dict(name="Inspect Debian package", argv=["dpkg-deb", "--info", str(packages / "*.deb")], extension="deb"),
                dict(name="Build RPM", action="rpm"),
                dict(name="Inspect RPM", argv=["rpm", "-qp", "--info", str(packages / "*.rpm")], extension="rpm"),
                dict(name="Inspect RPM dependencies", argv=["rpm", "-qp", "--requires", str(packages / "*.rpm")], extension="rpm"),
            ])
        elif name.startswith("macos"):
            steps.extend([
                dict(name="Verify disk image", argv=["hdiutil", "verify", str(packages / "*.dmg")], extension="dmg"),
                dict(name="Verify app signature", argv=["codesign", "--verify", "--deep", "--strict", str(packages / "Pomy.app")]),
            ])
    steps.extend([dict(name="Assemble release archives", action="stage"),
                  dict(name="Write SHA256SUMS", action="checksums")])
    artifacts = [f"pomy-{value}-{name}{'-setup.exe' if ext == 'exe' else '.' + ext}" for ext in extensions]
    return dict(root=str(root), version=value, target=target, platform=name,
                out=str((args.out or root / "artifacts/local-release" / value / target).resolve()),
                formats=formats, binary=str(binary), cargo=cargo[0], packages=str(packages),
                config=str(config_file), environment=environment,
                artifacts=artifacts + ["SHA256SUMS"], steps=steps)


def execute(plan, args):
    if plan["target"] != native_target():
        raise ValueError("Build on the matching native OS and architecture; foreign targets support --dry-run only")
    root, out = Path(plan["root"]), Path(plan["out"])
    if out.exists() and (not out.is_dir() or any(out.iterdir())):
        raise ValueError("Output directory is not empty; use --out with a fresh directory")
    work = root / "artifacts/build-work"
    if out == work or out in work.parents or work in out.parents:
        raise ValueError("Choose --out outside the temporary artifacts/build-work directory")
    needed = [plan["cargo"]]
    if not args.portable_only:
        needed.extend({"linux": ["rpmbuild", "rpm", "dpkg-deb"], "macos": ["hdiutil", "codesign"], "windows": []}[plan["platform"].split("-")[0]])
    missing = [tool for tool in needed if shutil.which(tool) is None]
    if missing:
        raise ValueError(f"Missing build tools: {', '.join(missing)}. See docs/RELEASING.md for prerequisites")
    if plan["platform"].startswith("windows") and (os.environ.get("RUSTFLAGS") or os.environ.get("CARGO_ENCODED_RUSTFLAGS")):
        raise ValueError("Unset RUSTFLAGS and CARGO_ENCODED_RUSTFLAGS so the Windows static runtime flags take effect")
    env = {**os.environ, **plan["environment"]}
    work.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pomy-", dir=work) as directory:
        plan = build_plan(args, Path(directory))
        staged = Path(directory) / "release"
        for step in plan["steps"]:
            print(step["name"], flush=True)
            action = step.get("action")
            if action == "config":
                release.config(root, plan["target"], Path(plan["config"]), packages_dir=Path(plan["packages"]))
            elif action == "rpm":
                release.rpm(root, plan["version"], Path(plan["binary"]), Path(plan["packages"]))
            elif action == "stage":
                release.stage(root, plan["version"], plan["platform"], Path(plan["binary"]),
                              Path(plan["packages"]), staged, portable_only=args.portable_only)
            elif action == "checksums":
                checksums = []
                for path in sorted(staged.iterdir()):
                    with path.open("rb") as contents:
                        checksums.append(f"{hashlib.file_digest(contents, 'sha256').hexdigest()}  {path.name}\n")
                (staged / "SHA256SUMS").write_text("".join(checksums), encoding="utf-8")
            else:
                if "installed_binary" in step and Path(step["installed_binary"]).is_file():
                    installed = subprocess.run([step["installed_binary"], "--version"], cwd=root, env=env,
                                               capture_output=True, text=True, check=False)
                    if installed.returncode == 0 and installed.stdout.strip() == step["installed_version"]:
                        print("Using cached cargo-packager 0.11.8", flush=True)
                        continue
                command = list(step["argv"])
                if "extension" in step:
                    matches = list(Path(plan["packages"]).glob("*." + step["extension"]))
                    if len(matches) != 1:
                        raise ValueError(f"Expected exactly one {step['extension']} package")
                    command[step.get("artifact_index", -1)] = str(matches[0])
                result = subprocess.run(command, cwd=root, env=env, check=True,
                                        capture_output="expected" in step, text=True)
                if "installed_binary" in step:
                    installed = subprocess.run([step["installed_binary"], "--version"], cwd=root, env=env,
                                               capture_output=True, text=True, check=True)
                    if installed.stdout.strip() != step["installed_version"]:
                        raise ValueError("Installed packager version does not match 0.11.8")
                if "expected" in step and result.stdout.strip() != step["expected"]:
                    raise ValueError(f"Unexpected executable version: {result.stdout.strip()!r}")
        if out.exists() and (not out.is_dir() or any(out.iterdir())):
            raise ValueError("Output directory became nonempty during the build; refusing to replace files")
        out.mkdir(parents=True, exist_ok=True)
        for path in staged.iterdir():
            shutil.copy2(path, out / path.name)
    print(f"Packages and SHA256SUMS: {out}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=release.ROOT)
    parser.add_argument("--target", choices=PLATFORMS)
    parser.add_argument("--platform", choices=("linux", "windows", "macos"), help="Require the platform selected by a launcher")
    parser.add_argument("--portable-only", action="store_true", help="Build a Linux tarball or Windows ZIP without installer tools")
    parser.add_argument("--skip-tests", action="store_true", help="Skip formatting, Clippy, and tests for a development build")
    parser.add_argument("--out", type=Path)
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--dry-run", action="store_true", help="Print the build plan without running commands or writing files")
    args = parser.parse_args()
    plan = build_plan(args)
    if args.dry_run:
        print(json.dumps(plan, indent=2))
    else:
        execute(plan, args)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
