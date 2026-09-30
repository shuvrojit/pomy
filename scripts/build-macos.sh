#!/bin/sh
set -eu
pomy_script_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
exec "${PYTHON:-python3}" "$pomy_script_dir/build-release.py" --platform macos "$@"
