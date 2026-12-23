# Native Chromium developer entry point. Packaging requires the verified engine.
.PHONY: all chromium test-chromium package webkit
all: chromium

chromium:
	cd lab && cargo build --release --workspace --locked

test-chromium:
	cd lab && cargo fmt --all -- --check
	cd lab && cargo clippy --workspace --all-targets --release --locked -- -D warnings
	cd lab && cargo test --release --workspace --locked
	cd lab && node tests/panel.mjs
	node --check lab/tests/features.mjs
	python3 -B -m unittest discover -s lab/tests/benchmark
	python3 -B lab/tests/benchmark/endurance_checks.py
	python3 -B tools/test_publication.py

package:
	sh lab/package.sh "$(ENGINE)" "$(OUT)"

webkit:
	cargo build --release --locked
