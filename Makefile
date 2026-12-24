.PHONY: all test test-chromium chromium package version
all: chromium

version:
	python3 -B tools/version.py

chromium: version
	cargo build --release --workspace --locked

test test-chromium: version
	cargo fmt --all -- --check
	cargo clippy --workspace --all-targets --release --locked -- -D warnings
	cargo test --release --workspace --locked
	node tests/panel.mjs
	node desktop/windows.test.mjs
	python3 -B desktop/test_windows_candidate.py
	node --check tests/features.mjs
	python3 -B -m unittest discover -s tests/benchmark
	python3 -B tests/benchmark/endurance_checks.py
	python3 -B tools/test_publication.py

package:
	sh package.sh "$(ENGINE)" "$(OUT)"
