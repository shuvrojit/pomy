"""Exercise release tooling through its command-line and archive boundaries."""
from pathlib import Path
import hashlib
import json
import subprocess
import sys
import tarfile
import zipfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/release.py"


class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="pomy-release-test-")
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.0.0"\nlicense = "GPL-3.0-only"\n')
        (self.root / "Packager.toml").write_text('version = "1.0.0"\n')
        (self.root / "Cargo.lock").write_text('version = 4\n' + ''.join(
            f'[[package]]\nname = "{name}"\nversion = "1.0.0"\n' for name in
            ("pomy", "pomy-core", "pomy-storage", "pomy-platform")))
        for name in ("LICENSE", "README.md"):
            (self.root / name).write_bytes((ROOT / name).read_bytes())

    def cli(self, *arguments):
        return subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.root), *arguments],
                              capture_output=True, text=True)

    def test_version_check_accepts_matching_tag_and_rejects_mismatched_metadata(self):
        result = self.cli("check", "--tag", "v1.0.0")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "1.0.0")
        result = self.cli("check", "--tag", "v1.0.1")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("does not match", result.stderr)
        (self.root / "Packager.toml").write_text('version = "0.1.0"\n')
        result = self.cli("check")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Packager.toml", result.stderr)

    def test_linux_stage_preserves_binary_permissions_and_license_and_requires_every_format(self):
        packages = self.root / "packages"
        packages.mkdir()
        binary = self.root / "pomy"
        binary.write_bytes(b"\x7fELFfixture binary")
        for name, data in [("pomy.deb", b"!<arch>\nfixture"),
                           ("pomy.rpm", b"\xed\xab\xee\xdbfixture"),
                           ("pomy.AppImage", b"\x7fELFfixture AppImage")]:
            (packages / name).write_bytes(data)
        (self.root / "CHANGELOG.md").write_text("# 1.0.0\nRelease notes\n")
        (self.root / "packaging").mkdir()
        (self.root / "packaging/pomy.desktop").write_text("[Desktop Entry]\nExec=pomy\n")
        out = self.root / "release"
        arguments = ["stage", "--platform", "linux-x86_64", "--binary", str(binary),
                     "--packages", str(packages), "--out", str(out)]
        (packages / "pomy.AppImage").rename(packages / "pomy.missing")
        result = self.cli(*arguments)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(out.exists() and any(out.iterdir()))
        (packages / "pomy.missing").rename(packages / "pomy.AppImage")
        result = self.cli(*arguments)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual({p.name for p in out.iterdir()}, {
            "pomy-1.0.0-linux-x86_64.deb", "pomy-1.0.0-linux-x86_64.rpm",
            "pomy-1.0.0-linux-x86_64.AppImage", "pomy-1.0.0-linux-x86_64.tar.gz"})
        with tarfile.open(out / "pomy-1.0.0-linux-x86_64.tar.gz") as archive:
            prefix = "pomy-1.0.0-linux-x86_64/"
            self.assertEqual(archive.extractfile(prefix + "bin/pomy").read(), binary.read_bytes())
            if sys.platform != "win32":
                self.assertEqual(archive.getmember(prefix + "bin/pomy").mode & 0o777, 0o755)
            self.assertEqual(archive.extractfile(prefix + "share/licenses/pomy/LICENSE").read(),
                             (self.root / "LICENSE").read_bytes())

    def test_windows_stage_distinguishes_installer_and_portable_binary_with_gpl(self):
        packages = self.root / "packages"
        packages.mkdir()
        (packages / "setup.exe").write_bytes(b"MZinstaller")
        binary = self.root / "pomy.exe"
        binary.write_bytes(b"MZapplication")
        out = self.root / "release"
        result = self.cli("stage", "--platform", "windows-x86_64", "--binary", str(binary),
                          "--packages", str(packages), "--out", str(out))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((out / "pomy-1.0.0-windows-x86_64-setup.exe").read_bytes(), b"MZinstaller")
        with zipfile.ZipFile(out / "pomy-1.0.0-windows-x86_64.zip") as archive:
            self.assertEqual(archive.read("pomy.exe"), b"MZapplication")
            self.assertEqual(archive.read("LICENSE"), (self.root / "LICENSE").read_bytes())

    def test_config_paths_work_from_its_own_directory_and_select_target_binary(self):
        (self.root / "Packager.toml").write_bytes((ROOT / "Packager.toml").read_bytes())
        output = self.root / "artifacts/Packager.json"
        result = self.cli("config", "--target", "aarch64-apple-darwin", "--output", str(output))
        self.assertEqual(result.returncode, 0, result.stderr)
        config = json.loads(output.read_text())
        self.assertEqual(Path(config["binariesDir"]), self.root.resolve() / "target/release-build/aarch64-apple-darwin/release")
        self.assertEqual(Path(config["licenseFile"]).read_bytes(), (ROOT / "LICENSE").read_bytes())
        self.assertTrue(all(Path(path).is_absolute() for path in config["resources"]))
        self.assertEqual(config["macos"]["signingIdentity"], "-")

    def test_complete_release_is_required_before_checksums_are_written(self):
        out = self.root / "release"
        out.mkdir()
        suffixes = ["linux-x86_64.deb", "linux-x86_64.rpm", "linux-x86_64.AppImage",
                    "linux-x86_64.tar.gz", "windows-x86_64-setup.exe", "windows-x86_64.zip",
                    "macos-x86_64.dmg", "macos-aarch64.dmg", "source.tar.gz"]
        result = self.cli("verify", "--directory", str(out))
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse((out / "SHA256SUMS").exists())
        for suffix in suffixes:
            (out / f"pomy-1.0.0-{suffix}").write_bytes(suffix.encode())
        result = self.cli("verify", "--directory", str(out))
        self.assertEqual(result.returncode, 0, result.stderr)
        checksums = (out / "SHA256SUMS").read_text().splitlines()
        self.assertEqual(len(checksums), len(suffixes))
        for line in checksums:
            digest, name = line.split("  ")
            self.assertEqual(hashlib.sha256((out / name).read_bytes()).hexdigest(), digest)
        (out / "pomy-1.0.0-macos-x86_64.dmg").write_bytes(b"")
        self.assertNotEqual(self.cli("verify", "--directory", str(out)).returncode, 0)

    def test_source_contains_committed_files_and_portable_vendor_config(self):
        def git(*args):
            return subprocess.run(["git", "-C", str(self.root), *args], capture_output=True, check=True)
        git("init")
        git("config", "core.autocrlf", "false")
        git("add", "Cargo.toml", "Cargo.lock", "Packager.toml", "LICENSE", "README.md")
        git("-c", "user.name=Release Test", "-c", "user.email=test@example.invalid", "commit", "-m", "fixture")
        (self.root / "private.db").write_text("must not ship")
        vendor = self.root / "artifacts/vendor/example-1.0"
        vendor.mkdir(parents=True)
        (vendor / "LICENSE").write_text("dependency license")
        config = self.root / "artifacts/vendor-config.toml"
        config.write_text('[source.crates-io]\nreplace-with = "vendored-sources"\n[source.vendored-sources]\ndirectory = "artifacts/vendor"\n')
        out = self.root / "release"
        result = self.cli("source", "--vendor", str(vendor.parent), "--vendor-config", str(config), "--out", str(out))
        self.assertEqual(result.returncode, 0, result.stderr)
        with tarfile.open(out / "pomy-1.0.0-source.tar.gz") as archive:
            self.assertFalse(any("private.db" in name or "/.git/" in name for name in archive.getnames()))
            self.assertEqual(archive.extractfile("pomy-1.0.0/LICENSE").read(), (ROOT / "LICENSE").read_bytes())
            self.assertEqual(archive.extractfile("pomy-1.0.0/vendor/example-1.0/LICENSE").read(), b"dependency license")
            self.assertIn(b'directory = "vendor"', archive.extractfile("pomy-1.0.0/.cargo/config.toml").read())
        (self.root / "README.md").write_text("uncommitted")
        self.assertNotEqual(self.cli("source", "--vendor", str(vendor.parent), "--vendor-config", str(config), "--out", str(out)).returncode, 0)


if __name__ == "__main__":
    unittest.main()
