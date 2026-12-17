.PHONY: build install test site clean

build:
	cargo build --release --package rustscript-cli

install:
	cargo install --path crates/cli

test:
	cargo test --package rustscript-core --package rustscript --package pong
	cargo test --release --package rustscript-native
	cargo test --release --package search --features native

site: build
	./target/release/rustscript build website --output .

clean:
	cargo clean
