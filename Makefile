# rust-toolchain.toml pins the compiler; rustup installs it on first use. npm installs the
# panel's packages from app/package-lock.json on first use.

APP_DIR := app
INSTALL_DIR ?= $(HOME)/.local/bin
# Linux CI cannot build the menu bar app yet (it needs WebKitGTK); it narrows this.
CARGO_SCOPE ?= --workspace

.PHONY: build test lint fmt check install dev ui

build: ui
	cargo build $(CARGO_SCOPE) --release

test: ui
	cargo test $(CARGO_SCOPE)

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

# Installs the CLI only. Account commands (yeehaw-claude-<account>) are links to the installed
# binary; run `yeehaw doctor` after moving it.
install:
	cargo build -p yeehaw-cli --release
	mkdir -p $(INSTALL_DIR)
	install -m 755 target/release/yeehaw $(INSTALL_DIR)/yeehaw
