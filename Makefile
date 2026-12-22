.PHONY: fmt lint test build run load-test

fmt:
	cd apps/api && cargo fmt --check

lint:
	cd apps/api && cargo clippy --all-targets --locked -- -D warnings

test:
	cd apps/api && cargo test --locked

build:
	cd apps/api && cargo build --release --locked

run:
	cd apps/api && cargo run

load-test:
	k6 run benchmarks/k6-api-load.js
