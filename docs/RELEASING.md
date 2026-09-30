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
