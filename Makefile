# rust-toolchain.toml pins the compiler; rustup installs it on first use.

INSTALL_DIR ?= $(HOME)/.local/bin

.PHONY: build test lint fmt check install

build:
	cargo build --workspace --release

test:
	cargo test --workspace

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings

fmt:
	cargo fmt --all

check: lint test

# Account commands (yeehaw-claude-<account>) are links to the installed binary;
# run `yeehaw doctor` after moving it.
install: build
	mkdir -p $(INSTALL_DIR)
	install -m 755 target/release/yeehaw $(INSTALL_DIR)/yeehaw
