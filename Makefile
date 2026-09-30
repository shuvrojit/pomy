.DEFAULT_GOAL := help

CARGO ?= cargo
PYTHON ?= python3
PREFIX ?= $(HOME)/.local
DESTDIR ?=
BUILD_DIR ?= target/release-build
BUILD_JOBS ?= 2
RELEASE_OUT ?=

# Pass paths as environment values, never interpolate them into shell commands.
export POMY_INSTALL_PREFIX := $(PREFIX)
export POMY_INSTALL_DESTDIR := $(DESTDIR)
export POMY_BUILD_DIR := $(BUILD_DIR)
export POMY_RELEASE_OUT := $(RELEASE_OUT)
export CARGO

.PHONY: all help build run install uninstall fmt check test test-install test-release release-check package package-portable

all: build

help:
	@printf '%s\n' \
	  'make build        Build the release executable' \
	  'make run          Build and launch the GUI' \
	  'make install      Build and install locally on Linux (default: ~/.local)' \
	  'make uninstall    Remove installed files while keeping user records' \
	  'make fmt          Format Rust sources' \
	  'make check        Check formatting and run strict Clippy' \
	  'make test         Run Rust and installation tests' \
	  'make test-install Test installation in temporary directories' \
	  'make release-check Check release versions and packaging tests' \
	  'make package      Build native installers and archives with checksums' \
	  'make package-portable Build a Linux tarball or Windows ZIP' \
	  'Overrides: PREFIX=/absolute/path DESTDIR=/staging/path BUILD_DIR=path BUILD_JOBS=2'

build:
	$(CARGO) build -p pomy --release --locked --target-dir "$$POMY_BUILD_DIR" -j "$(BUILD_JOBS)"

run: build
	"$$POMY_BUILD_DIR/release/pomy"

install: build
	$(PYTHON) scripts/install-local.py install

uninstall:
	$(PYTHON) scripts/install-local.py uninstall

fmt:
	$(CARGO) fmt --all

check:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --locked -j "$(BUILD_JOBS)" -- -D warnings

test:
	$(CARGO) test --workspace --locked -j "$(BUILD_JOBS)"
	$(PYTHON) scripts/test-install.py
	$(PYTHON) scripts/test-release.py
	$(PYTHON) scripts/test-build-release.py

test-install:
	$(PYTHON) scripts/test-install.py

test-release:
	$(PYTHON) scripts/test-release.py
	$(PYTHON) scripts/test-build-release.py

release-check:
	$(PYTHON) scripts/release.py check
	$(PYTHON) scripts/test-release.py
	$(PYTHON) scripts/test-build-release.py

# Set RELEASE_OUT to choose a fresh destination; quote it as one argument.
package:
	@if [ -n "$$POMY_RELEASE_OUT" ]; then \
	  $(PYTHON) scripts/build-release.py --jobs "$(BUILD_JOBS)" --out "$$POMY_RELEASE_OUT"; \
	else $(PYTHON) scripts/build-release.py --jobs "$(BUILD_JOBS)"; fi

package-portable:
	@if [ -n "$$POMY_RELEASE_OUT" ]; then \
	  $(PYTHON) scripts/build-release.py --portable-only --jobs "$(BUILD_JOBS)" --out "$$POMY_RELEASE_OUT"; \
	else $(PYTHON) scripts/build-release.py --portable-only --jobs "$(BUILD_JOBS)"; fi
