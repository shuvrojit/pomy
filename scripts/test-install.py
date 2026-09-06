"""Exercise the public Makefile commands without installing into the user's home."""

from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


@unittest.skipUnless(sys.platform == "linux", "Local desktop installation targets Linux")
class LocalInstallTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory(prefix="pomy-install-test-")
        self.addCleanup(self.directory.cleanup)
        self.stage = Path(self.directory.name, "stage")
        self.build = Path(self.directory.name, "build output")
        # Cargo is the external build boundary. This fixture produces a runnable
        # executable, so installation tests do not compile the application again.
        self.cargo = Path(self.directory.name, "cargo-fixture")
        self.cargo.write_text(
            "#!/usr/bin/env python3\n"
            "from pathlib import Path\n"
            "import sys\n"
            "assert sys.argv[1:4] == ['build', '-p', 'pomy']\n"
            "assert '--release' in sys.argv and '--locked' in sys.argv\n"
            "target = Path(sys.argv[sys.argv.index('--target-dir') + 1])\n"
            "binary = target / 'release' / 'pomy'\n"
            "binary.parent.mkdir(parents=True, exist_ok=True)\n"
            "binary.write_text('#!/bin/sh\\nprintf \\\"pomy fixture\\\\n\\\"\\n')\n"
            "binary.chmod(0o755)\n"
        )
        self.cargo.chmod(0o755)

    def make(self, target, *variables):
        subprocess.run(
            [
                "make", "--no-print-directory", target,
                f"DESTDIR={self.stage}", f"BUILD_DIR={self.build}",
                f"CARGO={self.cargo}", *variables,
            ],
            cwd=ROOT,
            check=True,
        )

    def installed(self, prefix):
        return self.stage / str(prefix).lstrip("/")

    def test_install_builds_a_runnable_app_and_launcher_with_default_and_custom_prefixes(self):
        for prefix in [Path.home() / ".local", Path("/opt/Pomy's tools 100%")]:
            with self.subTest(prefix=prefix):
                variables = [] if prefix == Path.home() / ".local" else [f"PREFIX={prefix}"]
                self.make("install", *variables)
                installed = self.installed(prefix)
                binary = installed / "bin/pomy"
                self.assertEqual(subprocess.check_output([binary], text=True), "pomy fixture\n")
                launcher = installed / "share/applications/org.pomy.Pomy.desktop"
                text = launcher.read_text()
                executable = str(prefix / "bin/pomy").replace("%", "%%")
                self.assertIn(f'Exec="{executable}"\n', text)
                self.assertNotIn(str(self.stage), text)
                self.assertIn("Icon=org.pomy.Pomy\n", text)
                for size in [32, 128, 256, 512]:
                    icon = installed / f"share/icons/hicolor/{size}x{size}/apps/org.pomy.Pomy.png"
                    self.assertEqual(icon.read_bytes(), (ROOT / f"packaging/icons/{size}.png").read_bytes())
                self.assertEqual((installed / "share/doc/pomy/LICENSE").read_bytes(), (ROOT / "LICENSE").read_bytes())

    def test_uninstall_is_repeatable_and_preserves_records_and_other_applications(self):
        prefix = Path("/opt/Pomy's tools 100%")
        self.make("install", f"PREFIX={prefix}")
        installed = self.installed(prefix)
        keep = [
            installed / "share/pomy/pomy.db",
            installed / "share/Pomy/pomy.db",
            installed / "share/applications/other.desktop",
            installed / "share/icons/hicolor/256x256/apps/other.png",
        ]
        for path in keep:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("keep this file")
        # Uninstallation must work even when the compiler and build tree are gone.
        self.cargo.unlink()
        self.make("uninstall", f"PREFIX={prefix}")
        self.make("uninstall", f"PREFIX={prefix}")
        self.assertFalse((installed / "bin/pomy").exists())
        self.assertFalse((installed / "share/applications/org.pomy.Pomy.desktop").exists())
        self.assertFalse((installed / "share/doc/pomy/LICENSE").exists())
        for size in [32, 128, 256, 512]:
            self.assertFalse((installed / f"share/icons/hicolor/{size}x{size}/apps/org.pomy.Pomy.png").exists())
        for path in keep:
            self.assertEqual(path.read_text(), "keep this file")


if __name__ == "__main__":
    unittest.main()
