# rust-toolchain.toml pins the compiler; rustup installs it on first use. npm installs the
# panel's packages from app/package-lock.json on first use.

APP_DIR := app
INSTALL_DIR ?= $(HOME)/.local/bin
# Linux CI cannot build the menu bar app yet (it needs WebKitGTK); it narrows this.
CARGO_SCOPE ?= --workspace

.PHONY: build test lint fmt check install dev ui dist

build: ui
	cargo build $(CARGO_SCOPE) --release

test: ui
	cargo test $(CARGO_SCOPE)
	npm --prefix $(APP_DIR) test

lint: ui
	cargo fmt --all --check
	cargo clippy $(CARGO_SCOPE) --all-targets -- -D warnings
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

# The macOS release: one universal app (Apple Silicon and Intel) packed in a DMG. The app carries
# the CLI next to its own binary, so yeehaw-claude-<account> commands work without `make install`.
# The bundle is signed ad hoc (there is no Apple Developer ID), so Gatekeeper offers "Open Anyway".
MAC_ARCHS := aarch64-apple-darwin x86_64-apple-darwin
SIDECAR_DIR := $(APP_DIR)/src-tauri/binaries
DMG_DIR := target/universal-apple-darwin/release/bundle/dmg

dist: $(APP_DIR)/node_modules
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

# Installs the CLI only. Account commands (yeehaw-claude-<account>) are links to the installed
# binary; run `yeehaw doctor` after moving it.
install:
	cargo build -p yeehaw-cli --release
	mkdir -p $(INSTALL_DIR)
	install -m 755 target/release/yeehaw $(INSTALL_DIR)/yeehaw
