# Working on Cove

New browser development starts in [lab/](lab/README.md). Use a disposable profile. Run `make test-chromium` on Apple silicon with stable Rust, Node, Python 3 with psutil and the macOS developer tools. Install the pinned Python dependency in a virtual environment with `python3 -m pip install --only-binary=:all: --require-hashes -r lab/tests/benchmark/requirements-mac.txt`. For changes to the engine, controls or permission boundaries, run the applicable [packaged browser checks](lab/FEATURES.md) and [window fixtures](lab/VERIFICATION.md). Describe the test environment and any remaining gaps. Keep publishing keys and all real profile data outside the checkout.

The [release checklist](lab/READINESS.md) separates the automated preview checks from device and service testing. A change to the Chromium integration must preserve the existing WebKit channel and profile.

## Maintaining WebKit and WebView2

The folder containing Cargo.toml is the project root. Use stable Rust, the native dependencies listed in README.md, and a disposable profile. Node is optional for checking the source of the bundled controls. Shipping builds use no JavaScript build step.

```sh
node --test tools/controls.test.mjs
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo audit --deny warnings
cargo build --release --locked
```

On Unix, run a separate test instance with `COVE_PROFILE="$(mktemp -d)" cargo run --locked`. On Windows use a fresh directory in `$env:TEMP` as `$env:COVE_PROFILE`. Avoid real logins when testing a patch. The design map is at the end of README.md.

Install the optional audit command with `cargo install cargo-audit --version 0.23.0 --locked`. Keep the package-wide unsafe-code prohibition enabled.

## Publication checks

Review `tools/publication.py` and run `python3 tools/publication.py install` once per clone to enable the local checks. This installs a copy in Git’s private hooks directory. It preserves unrelated hooks. Reinstall after reviewing changes to the checker. Python 3 and Git are required.

The checks look for restricted terms in staged files, paths, commit metadata and outgoing history. The fingerprints are case-insensitive. Errors identify the affected object without quoting the content. Run `python3 tools/publication.py history` to check reachable history and refs. Before uploading a release, run `python3 tools/publication.py files` followed by the release notes and artifact paths. ZIP entries are checked individually. Review screenshots and other visual content manually.

GitHub Actions repeats the history and metadata checks on pushes and pull requests. Release checks run after publication. Local hooks work before publication only in clones where they are installed.

## Before submitting a change

1. Add a focused test covering the change. Keep privilege checks in Rust. Escape all page-derived text before rendering it in the controls.
2. Test the smallest supported window, both sidebar modes, multiple Spaces and keyboard navigation. For URL changes, check a nested subdomain, a lookalike domain, a non-web scheme, a source label and at least one no-match case.
3. For profile changes, set a harmless cookie on a test site. Check another profile, a private window, a restored session and shared Favorites. For sync changes, verify two fresh directories, a wrong key, a damaged file and a repeated merge.
4. Describe the OS and runtime actually exercised. Include steps, expected results and any limitations. Keep profiles, raw proprietary assets, third-party binaries and secrets out of source commits.

## Local browser checks

With a built Mac bundle, run `python3 tools/auth_smoke.py target/Cove.app/Contents/MacOS/cove` for the loopback sign-in suite or `python3 tools/benchmark.py target/Cove.app/Contents/MacOS/cove` for the performance scenarios. Each opens temporary browser windows. Keep other WebKit clients idle during the benchmark.

## WebKit release checklist

Review [update signing and release procedures](UPDATES.md).

Run the native build matrix on macOS, Windows and Linux. Use actual target systems to test HTTP and HTTPS association, download and file pickers, login redirects, temporary windows, extensions and restart. Verify the Mac signature and Linux dynamic dependencies. Verify the Windows runtime and loader on a clean machine. Review third-party notices and dependency licenses for each release. Publish checksums and changes alongside the artifacts. Use a distribution signing identity and macOS notarization for a public release when available.

Contributions to the original project code are under the MIT license. Keep dependencies and their notices identifiable.
