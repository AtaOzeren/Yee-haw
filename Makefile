# rust-toolchain.toml pins the compiler; rustup installs it on first use. npm installs the
# panel's packages from app/package-lock.json on first use.

APP_DIR := app
INSTALL_DIR ?= $(HOME)/.local/bin
SYSTEM := $(shell uname -s)

.PHONY: build test lint fmt check install dev ui dist dist-Darwin dist-Linux

build: ui
	cargo build --workspace --release

test: ui
	cargo test --workspace
	npm --prefix $(APP_DIR) test

lint: ui
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	npm --prefix $(APP_DIR) run check

fmt:
	cargo fmt --all

check: lint test

# The menu bar app with live reload of the panel.
dev: $(APP_DIR)/node_modules
	cd $(APP_DIR) && npx tauri dev

# The panel's web files, which the app embeds.
ui: $(APP_DIR)/node_modules
	npm --prefix $(APP_DIR) run build

$(APP_DIR)/node_modules: $(APP_DIR)/package-lock.json
	npm --prefix $(APP_DIR) ci
	@touch $@

# The release for the system this runs on. The app carries the CLI next to its own binary, so the
# account commands work without `make install`.
SIDECAR_DIR := $(APP_DIR)/src-tauri/binaries

dist: dist-$(SYSTEM)

# The macOS release: one universal app (Apple Silicon and Intel) packed in a DMG. The bundle is
# signed ad hoc (there is no Apple Developer ID), so Gatekeeper offers "Open Anyway".
MAC_ARCHS := aarch64-apple-darwin x86_64-apple-darwin
DMG_DIR := target/universal-apple-darwin/release/bundle/dmg

dist-Darwin: $(APP_DIR)/node_modules
	rustup target add $(MAC_ARCHS)
	cargo build -p yeehaw-cli --release --target aarch64-apple-darwin
	cargo build -p yeehaw-cli --release --target x86_64-apple-darwin
	mkdir -p $(SIDECAR_DIR)
	cp target/aarch64-apple-darwin/release/yeehaw $(SIDECAR_DIR)/yeehaw-aarch64-apple-darwin
	cp target/x86_64-apple-darwin/release/yeehaw $(SIDECAR_DIR)/yeehaw-x86_64-apple-darwin
	lipo -create -output $(SIDECAR_DIR)/yeehaw-universal-apple-darwin \
		$(SIDECAR_DIR)/yeehaw-aarch64-apple-darwin $(SIDECAR_DIR)/yeehaw-x86_64-apple-darwin
	cd $(APP_DIR) && npx tauri build --target universal-apple-darwin --bundles dmg \
		--config src-tauri/tauri.release.conf.json
	ls $(DMG_DIR)/*.dmg

# The Linux release: a .deb and an AppImage for this computer's kind of processor. It needs the
# packages in scripts/linux-packages.sh. The tools that make the AppImage are AppImages themselves;
# the variable lets them run where FUSE is missing, as in a container.
LINUX_ARCH := $(shell uname -m)-unknown-linux-gnu
LINUX_BUNDLE_DIR := target/release/bundle

dist-Linux: $(APP_DIR)/node_modules
	cargo build -p yeehaw-cli --release
	mkdir -p $(SIDECAR_DIR)
	cp target/release/yeehaw $(SIDECAR_DIR)/yeehaw-$(LINUX_ARCH)
	cd $(APP_DIR) && APPIMAGE_EXTRACT_AND_RUN=1 npx tauri build \
		--config src-tauri/tauri.release.conf.json
	ls $(LINUX_BUNDLE_DIR)/deb/*.deb $(LINUX_BUNDLE_DIR)/appimage/*.AppImage

# Installs the CLI only. Account commands (yeehaw-<service>-<account>) are links to the installed
# binary; run `yeehaw doctor` after moving it.
install:
	cargo build -p yeehaw-cli --release
	mkdir -p $(INSTALL_DIR)
	install -m 755 target/release/yeehaw $(INSTALL_DIR)/yeehaw
