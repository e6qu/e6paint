# e6paint — uniform targets (AGENTS.md). `make check` is the gate.

.PHONY: formal default fmt fmt-check lint test build-native build-web run-native run-web check clean install-tools

default: check

install-tools:
	rustup target add wasm32-unknown-unknown
	cargo install --locked trunk
	# The PNG raster worker's bindgen step needs this CLI, pinned to the
	# workspace wasm-bindgen crate version.
	cargo install --locked wasm-bindgen-cli --version 0.2.129

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

lint:
	cargo clippy --workspace --all-targets --features e6-app/native-tools -- -D warnings

test:
	cargo test --workspace --features e6-app/native-tools

build-native:
	cargo build --workspace --features e6-app/native-tools

build-web:
	cd crates/app && trunk build --release

run-native:
	cargo run -p e6-app

run-web:
	cd crates/app && trunk serve

check: fmt-check lint test

formal:
	python3 -B formal/test_guard.py
	python3 -B formal/check.py

clean:
	cargo clean
	rm -rf crates/app/dist
