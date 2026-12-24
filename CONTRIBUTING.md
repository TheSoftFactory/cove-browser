# Contributing to Cove

Cove is one Rust workspace for macOS, Windows and Linux. The [root manifest](Cargo.toml) sets the version for the browser and AppKit bridge. GPUI draws the browser controls. Chromium handles web content, permission prompts and the extension runtime.

## Build and test

Use stable Rust, Node.js and Python 3. Run commands from the repository root. Use a disposable profile and keep real credentials, exports and signing material outside the checkout.

```sh
python3 -B tools/version.py
cargo build --release --locked
cargo test --release --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --release --locked -- -D warnings
node tests/panel.mjs
node desktop/windows.test.mjs
```

- **Mac** requires Apple silicon, macOS 14 or later and Apple’s command line developer tools. Follow the [Mac build guide](docs/mac.md#build) to package the launcher with the verified Chromium framework. The standalone executable needs that bundle.
- **Windows and Linux** use the [desktop build guide](desktop/README.md#build-and-test) for toolchains, the pinned engine and native window tests. The executable is `target/release/cove` or `target/release/cove.exe`.
- **All local checks on Mac** run with `make test`. First activate a Python virtual environment and run `python3 -m pip install --only-binary=:all: --require-hashes -r tests/benchmark/requirements-mac.txt`. Packaged tests run separately.

## Find the code

| Area | Start here |
| --- | --- |
| Sidebar, address bar and commands | [GPUI controls](src/controls.rs), [layout](src/shell.rs), [toolbar](src/toolbar.rs) |
| Tabs, Spaces and stored data | [Workspace](src/desk.rs), [model](src/model.rs), [profiles](src/profile.rs), [import](src/import.rs) |
| Browser integration | [Startup flags](src/flags.rs), [extension](sidebar/worker.js), [native messages](src/wire.rs) |
| macOS | [Launcher](src/mac.rs), [AppKit bridge](mac/main.mm), [packaging](package.sh) |
| Windows and Linux | [Window host](src/desktop_host.rs), [viewport helper](desktop/viewport.cpp), [engine](src/desktop_engine.rs) |

## Before opening a pull request

1. Add a focused regression test. Keep privilege checks in Rust. Treat websites, extension messages, links and imports as untrusted input.
2. For window changes, test a small window, a hidden sidebar, two Spaces, two windows, private browsing and full screen. Check pointer targeting, keyboard focus and extension actions before and after transitions.
3. For data changes, check recovery, separate profiles and callback links. For sync changes, test a wrong key, a damaged file and a repeated merge using two empty directories.
4. Give the OS, steps, expected result and actual result. Report vulnerabilities [privately](SECURITY.md#report-a-vulnerability). Use synthetic examples in screenshots.

Keep the Rust unsafe-code restrictions enabled. Changes to native platform code, dependencies and engine versions need separate review. Contributions to Cove use the [MIT license](LICENSE). Preserve [Mac notices](THIRD-PARTY.txt) and [desktop notices](desktop/THIRD-PARTY.txt).

## Publication checks

Review [the checker](tools/publication.py) and run `python3 -B tools/publication.py install` once per clone. Reinstall after reviewing changes to the checker. It checks staged files, paths, commit metadata and outgoing history. GitHub checks pushes, pull requests and published releases.

Use `python3 -B tools/publication.py history` to check refs and history. Run `python3 -B tools/publication.py files` followed by the notes and artifact paths before uploading. Review screenshots by hand. See [signed updates](docs/UPDATES.md) and the [release checklist](docs/READINESS.md).

## Further reading

[Mac architecture](docs/mac.md) · [Desktop integration](desktop/README.md) · [Browser checks](docs/FEATURES.md) · [Window verification](docs/VERIFICATION.md) · [Media and memory](docs/ENDURANCE.md) · [Workspace recovery](docs/MIGRATION.md)
