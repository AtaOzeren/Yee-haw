# rust-toolchain.toml pins the compiler; rustup installs it on first use.

.PHONY: build test lint fmt check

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
