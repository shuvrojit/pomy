# Releasing Pomy

This repository is currently private. Publish release assets through its GitHub Releases page:
<https://github.com/shuvrojit/pomy/releases/latest>.

The `Build and publish Pomy release` workflow is started manually from the `main`
branch. Its `publish` input defaults to `false`; with that setting it builds and
uploads workflow artifacts without creating a release. To publish, set `publish` to
`true` on `main`. The publish job waits for every native package job and the vendored
source job to pass, verifies the complete asset set, and writes `SHA256SUMS` before
publishing.

The release job checks the version against workspace and packaging metadata. It creates
an annotated `v1.0.0` tag at the workflow commit, or verifies that an existing tag
already points to that exact commit. It then attaches the assets and
`docs/releases/1.0.0.md` as release notes and publishes the release as latest. It
refuses to move a tag or overwrite an already published release. Do not run a publish
workflow from another branch.

Before dispatching, update the workspace version in the root `Cargo.toml` and
`Packager.toml`, refresh `Cargo.lock`, and update the changelog and release notes. For
example, set the old and new version and update the two package manifests:

```sh
OLD_VERSION=1.0.0 NEW_VERSION=1.0.1 python3 - <<'PY'
import os
from pathlib import Path

old = f'version = "{os.environ["OLD_VERSION"]}"'
new = f'version = "{os.environ["NEW_VERSION"]}"'
for path in (Path("Cargo.toml"), Path("Packager.toml")):
    path.write_text(path.read_text().replace(old, new))
PY
cargo check --workspace --target-dir target/desktop -j 2
```

Update `CHANGELOG.md` and the release notes file for the new version. Then check
package metadata and release tooling:

```sh
cargo metadata --no-deps --format-version 1
make release-check
```

Review and commit the release snapshot, then push it to `main`:

```sh
git add Cargo.toml Cargo.lock Packager.toml CHANGELOG.md docs/releases/1.0.1.md
git commit -m "Prepare Pomy 1.0.1 release"
git push origin main
```

Dispatch the workflow from `main`. Use `publish=false` for a build-only run, or set
`publish=true` to publish after all jobs pass:

```sh
gh workflow run packages.yml --ref main -f publish=false
gh workflow run packages.yml --ref main -f publish=true
```

The release workflow runs formatting, Clippy, workspace tests, release-tool checks,
native builds, packaging, and artifact validation. Release packaging helpers are in
`scripts/release.py`.

Release assets are generated for Linux x86_64 (DEB, RPM, AppImage, tar.gz), Windows
x86_64 (installer EXE and portable ZIP), macOS Intel and Apple silicon (DMG), and a
vendored source tarball. Linux packages are built on Ubuntu 24.04 and require a
compatible glibc. Windows installers are unsigned. macOS packages are ad-hoc signed,
not notarized. Successful cross-platform builds do not establish interactive native
validation on Windows or macOS; keep this limitation explicit in published notes.

## Build release packages locally

From a clean checkout, run the local builder on the native host for the platform you
want to package:

```sh
python3 scripts/build-release.py
python3 scripts/build-release.py --target x86_64-unknown-linux-gnu --out artifacts/local-release/test --jobs 4
python3 scripts/build-release.py --dry-run --target x86_64-pc-windows-msvc
```

The builder detects the host target by default: Linux x86_64 with GNU, Windows x86_64
with MSVC, or macOS Intel/Apple silicon. A foreign `--target` is accepted only with
`--dry-run`; producing packages requires a matching native host. The dry run uses
`artifacts/build-work/TEMPORARY` as a placeholder for the fresh staging directory and
prints the planned steps without installing tools, building, or writing files. The output
defaults to `artifacts/local-release/{version}/{target}`. Choose a new or empty output
directory; the builder refuses a nonempty one and stages each run freshly. It writes
`SHA256SUMS` alongside the packages.

By default, the script checks formatting, runs Clippy and workspace tests, runs the
release-tool checks, builds the locked release binary, and verifies its version. Use
`--skip-tests` only for development builds to omit formatting, Clippy, and tests;
the executable version and package checks still run. `--jobs N` controls Cargo parallelism. `--portable-only` skips native package
formats: Linux produces the tar.gz and Windows produces the ZIP. macOS has no portable
archive output; use its DMG package.

The standard native outputs use the published names: Linux DEB, RPM, AppImage, and
tar.gz; Windows setup EXE and portable ZIP; macOS Intel and Apple silicon DMGs. The
builder installs pinned `cargo-packager` 0.11.8 into the workspace's
`target/release-tools/{target}` directory when a verified copy is not already available. It does not install operating
system packages automatically.

Prerequisites by host:

- All hosts: Python 3.11 or newer, Rust 1.96.0 from rustup, and the `rustfmt` and
  `clippy` components. Git is required for the release-tool tests.
- Linux: Ubuntu 24.04 is the release baseline. Install `build-essential`,
  `pkg-config`, `curl`, `file`, `patchelf`, `rpm`, `fuse3`, and `libfuse2t64`, plus the
  [application's Linux development libraries](../README.md#run). Building on a newer
  distribution can require a newer glibc and will not preserve the published
  Ubuntu 24.04 / glibc 2.39 compatibility baseline.
- Windows: Visual Studio 2022 with the Desktop development with C++ workload and
  Windows SDK, plus Python on `PATH` and the MSVC Rust toolchain.
- macOS: Xcode Command Line Tools, rustup, and Python. Homebrew is optional.

Local package signing matches the published status: Windows installers are unsigned;
macOS apps are ad-hoc signed and not notarized. Build one operating system per host.
To produce the complete cross-platform asset set, use separate native hosts or the
release workflow with `publish=false`.

Convenience wrappers are also available: `scripts/build-linux.sh`,
`scripts/build-macos.sh`, and `scripts/build-windows.ps1`. They invoke the Python
builder and validate the corresponding host. The Windows wrapper requires `python`;
the shell wrappers require `python3`.

With Make, use `make package` or `make package-portable`; for a different output
folder, use `make package RELEASE_OUT=/absolute/path/to/new-output BUILD_JOBS=4`.
`BUILD_DIR` applies to the existing app build/install targets; packaging uses
`target/release-build/{target}`. Run `make release-check` to test the packaging scripts.

The local scripts build files only. They do not create Git tags or publish releases.
