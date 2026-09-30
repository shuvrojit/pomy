"""Exercise local release builds at the CLI and archive boundaries."""
import hashlib
import os
import shutil
import tarfile
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/build-release.py"


class BuildReleaseTests(unittest.TestCase):
    def test_dry_run_describes_linux_packages_without_creating_output(self):
        with tempfile.TemporaryDirectory(prefix="pomy-build-plan-") as directory:
            out = Path(directory) / "packages with spaces"
            script_dir = Path(directory) / "scripts"
            script_dir.mkdir()
            for name in ("build-release.py", "release.py"):
                shutil.copy2(ROOT / "scripts" / name, script_dir / name)
            result = subprocess.run([sys.executable, str(script_dir / "build-release.py"), "--root", str(ROOT), "--target",
                "x86_64-unknown-linux-gnu", "--out", str(out), "--dry-run"],
                cwd=directory, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stderr)
            plan = json.loads(result.stdout)
            value = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
            self.assertEqual(plan["artifacts"], [
                f"pomy-{value}-linux-x86_64.deb", f"pomy-{value}-linux-x86_64.rpm",
                f"pomy-{value}-linux-x86_64.AppImage", f"pomy-{value}-linux-x86_64.tar.gz",
                "SHA256SUMS"])
            commands = [step["argv"] for step in plan["steps"] if "argv" in step]
            self.assertTrue(any("test" in cmd and "--workspace" in cmd for cmd in commands))
            self.assertTrue(any("build" in cmd and "--release" in cmd and "--locked" in cmd for cmd in commands))
            self.assertFalse(out.exists())
            self.assertFalse((script_dir / "__pycache__").exists())

    def test_native_plans_include_pinned_tools_and_platform_checks(self):
        for target, extension in [("x86_64-pc-windows-msvc", "-setup.exe"),
                                  ("aarch64-apple-darwin", ".dmg"),
                                  ("x86_64-apple-darwin", ".dmg")]:
            with self.subTest(target=target):
                result = subprocess.run([sys.executable, str(SCRIPT), "--target", target, "--dry-run"], capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stderr)
                plan = json.loads(result.stdout)
                self.assertTrue(any(name.endswith(extension) for name in plan["artifacts"]))
                commands = [step["argv"] for step in plan["steps"] if "argv" in step]
                install = next(cmd for cmd in commands if "install" in cmd and "cargo-packager" in cmd)
                self.assertIn("0.11.8", install)
                self.assertIn("--locked", install)
                self.assertEqual(install[install.index("--target")+1], target)
                self.assertTrue(any("--formats" in cmd for cmd in commands))
                if "windows" in target:
                    self.assertEqual(plan["environment"]["CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS"], "-C target-feature=+crt-static")
                else:
                    self.assertTrue(any(cmd[0] == "codesign" for cmd in commands))
                    self.assertTrue(any(cmd[0] == "hdiutil" for cmd in commands))

    def test_invalid_or_foreign_builds_fail_before_writing_output(self):
        with tempfile.TemporaryDirectory(prefix="pomy invalid build ") as directory:
            out = Path(directory)/'outputs'
            cases = [['--jobs', '0'], ['--target', 'aarch64-apple-darwin', '--portable-only'],
                     ['--platform', 'windows', '--target', 'x86_64-unknown-linux-gnu']]
            if sys.platform == 'linux':
                cases.append(['--target', 'x86_64-pc-windows-msvc'])
            for case in cases:
                with self.subTest(case=case):
                    result = subprocess.run([sys.executable, str(SCRIPT), '--out', str(out), *case], capture_output=True, text=True)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(out.exists())

    def compiler_fixture(self, root):
        for name in ("Cargo.toml", "Cargo.lock", "Packager.toml", "rust-toolchain.toml", "LICENSE", "README.md", "CHANGELOG.md", "Makefile"):
            shutil.copy2(ROOT / name, root / name)
        # The external compiler fixture always builds a known version, independent of future releases.
        (root / "Cargo.toml").write_text('[workspace.package]\nversion = "1.0.0"\nlicense = "GPL-3.0-only"\n')
        (root / "Cargo.lock").write_text('version = 4\n' + ''.join(
            f'[[package]]\nname = "{name}"\nversion = "1.0.0"\n' for name in
            ("pomy", "pomy-core", "pomy-platform", "pomy-storage")))
        packager = root / "Packager.toml"
        packager.write_text(re.sub(r'^version = .*$', 'version = "1.0.0"', packager.read_text(), flags=re.MULTILINE))
        shutil.copytree(ROOT / "packaging", root / "packaging")
        (root / "scripts").mkdir()
        for name in ("release.py", "test-release.py", "build-release.py"):
            shutil.copy2(ROOT / "scripts" / name, root / "scripts" / name)
        cargo = root / "fixture cargo"
        cargo.write_text("""#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
args=sys.argv[1:]
with open(os.environ['POMY_BUILD_CALLS'], 'a') as log:
    log.write(json.dumps(args)+'\\n')
if os.environ.get('POMY_FIXTURE_FAIL') in args:
    sys.exit(19)
if 'install' in args:
    import shutil
    target=Path(args[args.index('--root')+1])/'bin/cargo-packager'
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(Path(os.environ['POMY_BUILD_CALLS']).parent/'fixture-packager',target)
if 'build' in args:
    assert '--locked' in args and '--release' in args
    binary=Path(args[args.index('--target-dir')+1])/args[args.index('--target')+1]/'release/pomy'
    binary.parent.mkdir(parents=True, exist_ok=True)
    binary.write_text('#!/bin/sh\\nprintf "pomy 1.0.0\\\\n"\\n')
    binary.chmod(0o755)
""")
        cargo.chmod(0o755)
        calls = root / "commands.jsonl"
        out = root / "built archives"
        env = {**os.environ, "CARGO": str(cargo), "POMY_BUILD_CALLS": str(calls)}
        return env, calls, out

    @unittest.skipUnless(sys.platform == "linux", "Executable compiler fixture uses POSIX")
    def test_portable_build_checks_then_packages_binary_license_and_checksums(self):
        with tempfile.TemporaryDirectory(prefix="pomy local build ") as directory:
            root = Path(directory)
            env, calls, out = self.compiler_fixture(root)
            cmd = [sys.executable, str(SCRIPT), "--root", str(root), "--portable-only", "--out", str(out)]
            # A failed external check must stop compilation and leave no package behind.
            failed = subprocess.run(cmd, env={**env, "POMY_FIXTURE_FAIL": "test"}, capture_output=True, text=True)
            self.assertNotEqual(failed.returncode, 0)
            self.assertFalse(out.exists())
            self.assertFalse(any('build' in json.loads(line) for line in calls.read_text().splitlines()))
            calls.unlink()
            result = subprocess.run(cmd, env=env, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            commands = [json.loads(line) for line in calls.read_text().splitlines()]
            self.assertLess(next(i for i,c in enumerate(commands) if 'test' in c), next(i for i,c in enumerate(commands) if 'build' in c))
            archive_path = out / "pomy-1.0.0-linux-x86_64.tar.gz"
            with tarfile.open(archive_path) as archive:
                prefix = "pomy-1.0.0-linux-x86_64/"
                self.assertEqual(archive.getmember(prefix+'bin/pomy').mode & 0o777, 0o755)
                self.assertEqual(archive.extractfile(prefix+'share/licenses/pomy/LICENSE').read(), (ROOT/'LICENSE').read_bytes())
            self.assertEqual((out/'SHA256SUMS').read_text(), hashlib.sha256(archive_path.read_bytes()).hexdigest()+'  '+archive_path.name+'\n')
            before = calls.read_bytes()
            repeated = subprocess.run(cmd, env=env, capture_output=True, text=True)
            self.assertNotEqual(repeated.returncode, 0)
            self.assertEqual(calls.read_bytes(), before, 'Nonempty output must be rejected before invoking Cargo')
            make_out = root / "make output"
            made = subprocess.run(['make', 'package-portable', f'RELEASE_OUT={make_out}', f'PYTHON={sys.executable}'],
                cwd=root, env=env, capture_output=True, text=True)
            self.assertEqual(made.returncode, 0, made.stdout+made.stderr)
            self.assertTrue((make_out/archive_path.name).is_file())

    @unittest.skipUnless(sys.platform == "linux", "Native fixture targets Linux")
    def test_linux_installers_use_fresh_staging_and_preserve_older_packages(self):
        with tempfile.TemporaryDirectory(prefix="pomy installers ") as directory:
            root = Path(directory)
            env, calls, out = self.compiler_fixture(root)
            packager = root / "fixture-packager"
            packager.write_text("""#!/usr/bin/env python3
import json, sys
from pathlib import Path
if '--version' in sys.argv:
    print('cargo-packager 0.11.8')
    sys.exit(0)
config=json.loads(Path(sys.argv[sys.argv.index('--config')+1]).read_text())
assert Path(config['licenseFile']).is_file()
assert Path(config['binariesDir']).joinpath('pomy').is_file()
out=Path(config['outDir'])
assert 'build-work' in str(out)
out.mkdir(parents=True)
(out/'native.deb').write_bytes(b'!<arch>\\nfixture')
app=out/'native.AppImage'
app.write_text('#!/bin/sh\\nprintf "pomy 1.0.0\\\\n"\\n')
app.chmod(0o755)
""")
            packager.chmod(0o755)
            tools = root / "tools"
            tools.mkdir()
            for name in ("rpm", "dpkg-deb"):
                (tools/name).write_text("#!/bin/sh\nexit 0\n")
                (tools/name).chmod(0o755)
            (tools/'rpmbuild').write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys
arg=next(arg for arg in sys.argv if arg.startswith('_topdir '))
out=Path(arg.removeprefix('_topdir '))/'RPMS/x86_64'
out.mkdir(parents=True)
(out/'native.rpm').write_bytes(b'fixture RPM')
""")
            (tools/'rpmbuild').chmod(0o755)
            old = root/'artifacts/packages/old.deb'
            old.parent.mkdir(parents=True)
            old.write_bytes(b'keep existing packages')
            result = subprocess.run([sys.executable, str(SCRIPT), '--root', str(root), '--out', str(out)],
                env={**env, 'PATH': str(tools)+os.pathsep+os.environ['PATH']}, capture_output=True, text=True)
            self.assertEqual(result.returncode, 0, result.stdout+result.stderr)
            self.assertEqual(old.read_bytes(), b'keep existing packages')
            self.assertEqual({p.name for p in out.iterdir()}, {
                'pomy-1.0.0-linux-x86_64.deb', 'pomy-1.0.0-linux-x86_64.rpm',
                'pomy-1.0.0-linux-x86_64.AppImage', 'pomy-1.0.0-linux-x86_64.tar.gz', 'SHA256SUMS'})
            for line in (out/'SHA256SUMS').read_text().splitlines():
                digest,name=line.split('  ')
                self.assertEqual(digest,hashlib.sha256((out/name).read_bytes()).hexdigest())
            before = [json.loads(line) for line in calls.read_text().splitlines()]
            rebuilt = subprocess.run([sys.executable, str(SCRIPT), '--root', str(root), '--out', str(root/'second build'), '--skip-tests'],
                env={**env, 'PATH': str(tools)+os.pathsep+os.environ['PATH']}, capture_output=True, text=True)
            self.assertEqual(rebuilt.returncode, 0, rebuilt.stdout+rebuilt.stderr)
            after = [json.loads(line) for line in calls.read_text().splitlines()]
            self.assertEqual(sum('install' in cmd for cmd in before), sum('install' in cmd for cmd in after), 'Reuse the verified pinned packager')


if __name__ == "__main__":
    unittest.main()
