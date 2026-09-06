"""Install Linux desktop files; invoked by Make with paths in the environment."""

import os
from pathlib import Path
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
APP_ID = "org.pomy.Pomy"
ICON_SIZES = (32, 128, 256, 512)


def desktop_argument(value):
    # Quote an Exec argument, then apply Desktop Entry string escaping.
    value = value.replace("\\", "\\\\").replace('"', '\\"')
    value = value.replace("`", "\\`").replace("$", "\\$").replace("%", "%%")
    value = value.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r")
    return f'"{value}"'


def write_file(path, contents, mode):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as file:
        temporary = Path(file.name)
        try:
            file.write(contents)
            file.flush()
            os.fchmod(file.fileno(), mode)
            # Replacement also allows upgrading while the old executable runs.
            os.replace(temporary, path)
        finally:
            temporary.unlink(missing_ok=True)


def main():
    if sys.platform != "linux":
        raise ValueError("Local desktop installation targets Linux; use native packages on other OSes")
    if sys.argv[1:] not in (["install"], ["uninstall"]):
        raise ValueError("Usage: make install | make uninstall")
    prefix = Path(os.path.normpath(os.environ["POMY_INSTALL_PREFIX"]))
    if not prefix.is_absolute():
        raise ValueError("PREFIX must be an absolute path")
    stage = os.environ.get("POMY_INSTALL_DESTDIR", "")
    destination = Path(stage) / prefix.relative_to("/") if stage else prefix
    if sys.argv[1] == "uninstall":
        paths = [
            "bin/pomy",
            f"share/applications/{APP_ID}.desktop",
            "share/doc/pomy/LICENSE",
            *(f"share/icons/hicolor/{size}x{size}/apps/{APP_ID}.png" for size in ICON_SIZES),
        ]
        for relative in paths:
            (destination / relative).unlink(missing_ok=True)
        print(f"Uninstalled Pomy from {destination}; user records were preserved")
        return
    executable = prefix / "bin/pomy"
    launcher = (
        "[Desktop Entry]\nType=Application\nName=Pomy\n"
        "Comment=A private Pomodoro timer, Kanban board, and activity journal\n"
        f"Exec={desktop_argument(str(executable))}\nIcon={APP_ID}\n"
        f"Terminal=false\nCategories=Office;\nStartupWMClass={APP_ID}\n"
    )
    files = {
        "bin/pomy": ((Path(os.environ["POMY_BUILD_DIR"]) / "release/pomy").read_bytes(), 0o755),
        f"share/applications/{APP_ID}.desktop": (launcher.encode(), 0o644),
        "share/doc/pomy/LICENSE": ((ROOT / "LICENSE").read_bytes(), 0o644),
    }
    for size in ICON_SIZES:
        files[f"share/icons/hicolor/{size}x{size}/apps/{APP_ID}.png"] = (
            (ROOT / f"packaging/icons/{size}.png").read_bytes(), 0o644
        )
    for relative, (contents, mode) in files.items():
        write_file(destination / relative, contents, mode)
    print(f"Installed Pomy to {destination}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError) as error:
        sys.exit(str(error))
