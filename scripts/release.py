"""Validate and assemble Pomy releases. Native compilers and packagers build binaries."""
import argparse
import hashlib
import io
import json
import subprocess
import shutil
import tarfile
import tempfile
import zipfile
from pathlib import Path
import re
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LOCAL_PACKAGES = {"pomy", "pomy-core", "pomy-platform", "pomy-storage"}


def version(root, tag=None):
    package = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]["package"]
    value = package["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+", value):
        raise ValueError("Release version must be a stable major.minor.patch version")
    if package["license"] != "GPL-3.0-only" or not (root / "LICENSE").is_file():
        raise ValueError("The GNU GPL v3 license and package metadata are required")
    if tomllib.loads((root / "Packager.toml").read_text())["version"] != value:
        raise ValueError("Packager.toml version does not match Cargo.toml")
    packages = tomllib.loads((root / "Cargo.lock").read_text())["package"]
    own = {p["name"]: p["version"] for p in packages if p["name"] in LOCAL_PACKAGES}
    if set(own) != LOCAL_PACKAGES or any(v != value for v in own.values()):
        raise ValueError("Cargo.lock workspace versions do not match Cargo.toml")
    if tag is not None and tag != f"v{value}":
        raise ValueError(f"Tag {tag!r} does not match v{value}")
    return value


def linux_tree(root, binary, destination):
    def copy(source, relative):
        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
        return target
    copy(binary, "bin/pomy").chmod(0o755)
    copy(root / "LICENSE", "share/licenses/pomy/LICENSE")
    for name in ("README.md", "CHANGELOG.md"):
        copy(root / name, f"share/doc/pomy/{name}")
    copy(root / "packaging/pomy.desktop", "share/applications/org.pomy.Pomy.desktop")
    for icon in (root / "packaging/icons").glob("*.png"):
        copy(icon, f"share/icons/hicolor/{icon.stem}x{icon.stem}/apps/org.pomy.Pomy.png")
    if (root / "docs").is_dir():
        shutil.copytree(root / "docs", destination / "share/doc/pomy/docs")


def stage(root, release_version, platform, binary, packages, out, *, portable_only=False):
    formats = {"linux-x86_64": ("deb", "rpm", "AppImage"),
               "windows-x86_64": ("exe",),
               "macos-x86_64": ("dmg",), "macos-aarch64": ("dmg",)}
    if platform not in formats:
        raise ValueError(f"Unsupported platform: {platform}")
    binary = binary.resolve(strict=True)
    sources = []
    if portable_only and platform.startswith("macos"):
        raise ValueError("macOS releases require a DMG")
    for extension in (() if portable_only else formats[platform]):
        matches = list(packages.glob(f"*.{extension}"))
        if len(matches) != 1 or matches[0].stat().st_size == 0:
            raise ValueError(f"Expected exactly one nonempty {extension} package")
        sources.append((matches[0], extension))
    prefix = f"pomy-{release_version}-{platform}"
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="pomy-stage-") as temporary:
        outputs = [(source, out / (f"{prefix}-setup.exe" if extension == "exe"
                                   else f"{prefix}.{extension}")) for source, extension in sources]
        if platform.startswith("linux"):
            tree = Path(temporary) / prefix
            linux_tree(root, binary, tree)
            archive = Path(temporary) / f"{prefix}.tar.gz"
            with tarfile.open(archive, "w:gz") as tar:
                tar.add(tree, arcname=prefix)
            outputs.append((archive, out / archive.name))
        elif platform.startswith("windows"):
            archive = Path(temporary) / f"{prefix}.zip"
            with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as zip_file:
                zip_file.write(binary, "pomy.exe")
                for name in ("LICENSE", "README.md", "CHANGELOG.md"):
                    if (root / name).is_file():
                        zip_file.write(root / name, name)
            outputs.append((archive, out / archive.name))
        if any(target.exists() for _, target in outputs):
            raise ValueError("Refusing to replace existing release files; choose a fresh output directory")
        for source, target in outputs:
            shutil.copy2(source, target)
            if target.suffix == ".AppImage":
                target.chmod(0o755)


TARGETS = {"x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc",
           "x86_64-apple-darwin", "aarch64-apple-darwin"}


def config(root, target, output, *, packages_dir=None):
    if target not in TARGETS:
        raise ValueError(f"Unsupported target: {target}")
    root = root.resolve()
    settings = tomllib.loads((root / "Packager.toml").read_text())
    settings["targetTriple"] = target
    settings["binariesDir"] = str(root / "target/release-build" / target / "release")
    for key in ("outDir", "licenseFile"):
        settings[key] = str(root / settings[key])
    for key in ("icons", "resources"):
        settings[key] = [str(root / path) for path in settings[key]]
    settings["deb"]["desktopTemplate"] = str(root / settings["deb"]["desktopTemplate"])
    settings["macos"]["signingIdentity"] = "-"
    if packages_dir is not None:
        settings["outDir"] = str(packages_dir.resolve())
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(json.dumps(settings, indent=2) + "\n", encoding="utf-8")


def source(root, release_version, vendor, vendor_config, out):
    def git(*args):
        return subprocess.check_output(["git", "-C", str(root), *args])
    if git("status", "--porcelain", "--untracked-files=no").strip():
        raise ValueError("Source archives require a clean committed tree")
    if not vendor.is_dir() or not any(vendor.iterdir()):
        raise ValueError("Vendored dependencies are required")
    config_text = vendor_config.read_text(encoding="utf-8")
    parsed = tomllib.loads(config_text)
    if parsed["source"]["crates-io"]["replace-with"] != "vendored-sources":
        raise ValueError("Expected cargo vendor source replacement")
    config_text, count = re.subn(r'^directory\s*=.*$', 'directory = "vendor"', config_text, flags=re.MULTILINE)
    if count != 1:
        raise ValueError("Expected exactly one vendored dependency directory")
    out.mkdir(parents=True, exist_ok=True)
    destination = out / f"pomy-{release_version}-source.tar.gz"
    if destination.exists():
        raise ValueError("Refusing to replace an existing source archive")
    prefix = f"pomy-{release_version}/"
    archive_bytes = git("archive", "--format=tar", "HEAD")
    with tarfile.open(fileobj=io.BytesIO(archive_bytes)) as tracked, tarfile.open(destination, "w:gz") as archive:
        for member in tracked.getmembers():
            if member.name == ".cargo/config.toml":
                raise ValueError("Merge the existing Cargo configuration before creating a source archive")
            contents = tracked.extractfile(member) if member.isfile() else None
            member.name = prefix + member.name
            archive.addfile(member, contents)
        archive.add(vendor, arcname=prefix + "vendor")
        for name, data in [(".cargo/config.toml", config_text.encode()),
                           ("SOURCE_COMMIT", git("rev-parse", "HEAD"))]:
            member = tarfile.TarInfo(prefix + name)
            member.size = len(data)
            member.mode = 0o644
            archive.addfile(member, io.BytesIO(data))


def rpm(root, release_version, binary, out):
    binary = binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="pomy-rpm-") as temporary:
        top = Path(temporary)
        for name in ("BUILD", "BUILDROOT", "RPMS", "SOURCES", "SPECS", "SRPMS"):
            (top / name).mkdir()
        tree = top / f"pomy-{release_version}"
        linux_tree(root, binary, tree / "usr")
        with tarfile.open(top / f"SOURCES/pomy-{release_version}.tar.gz", "w:gz") as archive:
            archive.add(tree, arcname=tree.name)
        subprocess.run(["rpmbuild", "-bb", "--define", f"_topdir {top}", "--define",
                        f"pomy_version {release_version}", "--target", "x86_64",
                        str((root / "packaging/pomy.spec").resolve())], check=True)
        packages = list((top / "RPMS").rglob("*.rpm"))
        if len(packages) != 1:
            raise ValueError("Expected exactly one RPM")
        out.mkdir(parents=True, exist_ok=True)
        shutil.copy2(packages[0], out / packages[0].name)


def verify(release_version, directory):
    suffixes = ("linux-x86_64.deb", "linux-x86_64.rpm", "linux-x86_64.AppImage",
                "linux-x86_64.tar.gz", "windows-x86_64-setup.exe", "windows-x86_64.zip",
                "macos-x86_64.dmg", "macos-aarch64.dmg", "source.tar.gz")
    expected = {f"pomy-{release_version}-{suffix}" for suffix in suffixes}
    actual = {p.name for p in directory.iterdir() if p.name != "SHA256SUMS"}
    if actual != expected:
        raise ValueError(f"Incomplete release: missing {sorted(expected - actual)}, unexpected {sorted(actual - expected)}")
    lines = []
    for name in sorted(expected):
        path = directory / name
        if not path.is_file() or path.stat().st_size == 0:
            raise ValueError(f"Empty or invalid release artifact: {name}")
        with path.open("rb") as artifact:
            digest = hashlib.file_digest(artifact, "sha256").hexdigest()
        lines.append(f"{digest}  {name}\n")
    (directory / "SHA256SUMS").write_text("".join(lines), encoding="utf-8")
    print(f"Verified {len(expected)} release artifacts")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    commands = parser.add_subparsers(dest="command", required=True)
    check = commands.add_parser("check", help="Check workspace, package, lockfile, and tag versions")
    check.add_argument("--tag")
    package = commands.add_parser("stage", help="Collect native packages and create a portable archive")
    package.add_argument("--platform", required=True)
    package.add_argument("--binary", type=Path, required=True)
    package.add_argument("--packages", type=Path, required=True)
    package.add_argument("--out", type=Path, required=True)
    settings = commands.add_parser("config", help="Generate a packager configuration for a native target")
    settings.add_argument("--target", required=True)
    settings.add_argument("--output", type=Path, required=True)
    sources = commands.add_parser("source", help="Archive committed source with vendored dependencies")
    sources.add_argument("--vendor", type=Path, required=True)
    sources.add_argument("--vendor-config", type=Path, required=True)
    sources.add_argument("--out", type=Path, required=True)
    redhat = commands.add_parser("rpm", help="Build an RPM using the native release binary")
    redhat.add_argument("--binary", type=Path, required=True)
    redhat.add_argument("--out", type=Path, required=True)
    verify_parser = commands.add_parser("verify", help="Require every release artifact and write SHA256SUMS")
    verify_parser.add_argument("--directory", type=Path, required=True)
    args = parser.parse_args()
    release_version = version(args.root, getattr(args, "tag", None))
    if args.command == "check":
        print(release_version)
    elif args.command == "config":
        config(args.root, args.target, args.output)
    elif args.command == "source":
        source(args.root, release_version, args.vendor, args.vendor_config, args.out)
    elif args.command == "rpm":
        rpm(args.root, release_version, args.binary, args.out)
    elif args.command == "verify":
        verify(release_version, args.directory)
    elif args.command == "stage":
        stage(args.root, release_version, args.platform, args.binary, args.packages, args.out)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
