# Working on Cove

The folder containing Cargo.toml is the project root. Use stable Rust, the native dependencies listed in README.md, and a disposable profile. Node is optional for checking the source of the bundled controls. Shipping builds use no JavaScript build step.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

On Unix, run a separate test instance with `COVE_PROFILE="$(mktemp -d)" cargo run --locked`. On Windows use a fresh directory in `$env:TEMP` as `$env:COVE_PROFILE`. Avoid real logins when testing a patch. The design map is at the end of README.md.

## Before submitting a change

1. Add a focused test covering the change. Keep privilege checks in Rust. Escape all page-derived text before rendering it in the controls.
2. Test the smallest supported window, both sidebar modes, multiple Spaces and keyboard navigation. For URL changes, check a nested subdomain, a lookalike domain, a non-web scheme, a source label and at least one no-match case.
3. For profile changes, set a harmless cookie on a test site. Check another profile, a private window, a restored session and shared Favorites. For sync changes, verify two fresh directories, a wrong key, a damaged file and a repeated merge.
4. Describe the OS and runtime actually exercised. Include steps, expected results and any limitations. Keep profiles, raw proprietary assets, third-party binaries and secrets out of source commits.

## Release checklist

Run the native build matrix on macOS, Windows and Linux. Use actual target systems to test HTTP and HTTPS association, download and file pickers, login redirects, temporary windows, extensions and restart. Verify the Mac signature and Linux dynamic dependencies. Verify the Windows runtime and loader on a clean machine. Review third-party notices and dependency licenses for each release. Publish checksums and changes alongside the artifacts. Use a distribution signing identity and macOS notarization for a public release when available.

Contributions to the original project code are under the MIT license. Keep dependencies and their notices identifiable.
