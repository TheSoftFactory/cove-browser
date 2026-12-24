# Cove Lab 0.4.0 for Windows and Linux

[Download the x64 preview and the matching signed manifest](https://github.com/TheSoftFactory/cove-browser/releases/tag/desktop-v0.4.0). No Cove account is needed. Use disposable profiles while testing. The original WebKit browser and Apple silicon preview keep their own data, releases and update keys.

## Install

| Host | Launcher | Signed manifest | First engine download |
|---|---|---|---|
| Windows x64 | `Cove-Lab-Windows-x64.exe` | `cove-chromium-windows-x64.json` | [208 MB ZIP](https://github.com/ungoogled-software/ungoogled-chromium-windows/releases/tag/159.0.8154.112-1.1) |
| Linux x64 | `Cove-Lab-Linux-x64` | `cove-chromium-linux-x64.json` | [168 MB tar.xz](https://github.com/ungoogled-software/ungoogled-chromium-portablelinux/releases/tag/159.0.8154.112-1) |

1. Put the launcher and its JSON file together. Use a trusted checkout of this repository for the public key and [verification tool](verify.py). The first install requires trust in that source. The Windows executable lacks Authenticode and Windows may warn. SHA256SUMS.txt alone checks for corruption.
2. From the checkout run the appropriate command below with Python 3 and OpenSSL 3 or later. Stop if verification fails. The tool checks the Ed25519 signature, release, target, freshness, size and executable hash before launch.
3. Keep the launcher. Start it normally as your own user. On first open Cove verifies and unpacks Chromium. You can also put the matching original, unchanged archive beside the launcher for offline installation. Every start checks the file inventory and content against the embedded [engine pins](../src/desktop_engine.rs).

Windows PowerShell

```powershell
python lab/desktop/verify.py 0.4.0 "$HOME\Downloads\Cove-Lab-Windows-x64.exe"
```

Linux shell

```sh
python3 lab/desktop/verify.py 0.4.0 "$HOME/Downloads/Cove-Lab-Linux-x64"
chmod u+x "$HOME/Downloads/Cove-Lab-Linux-x64"
"$HOME/Downloads/Cove-Lab-Linux-x64"
```

Linux needs a current glibc distribution, X11 or XWayland with X-Resource 1.2, a working graphics driver, desktop libraries and a usable Chromium sandbox. The hosted test uses Ubuntu 24.04. Native Wayland and ARM builds are outside this preview.

## Ubuntu

Some installations restrict unprivileged user namespaces. If this applies to your machine, ask an administrator to review [the setup script](ubuntu-engine.sh) and [Chromium’s guidance](https://chromium.googlesource.com/chromium/src/+/main/docs/security/apparmor-userns-restrictions.md). Run the following from a trusted, matching checkout before opening Cove on Ubuntu 24.04.

```sh
sh lab/desktop/ubuntu-engine.sh
```

The script uses sudo for installation. It verifies the pinned archive twice, installs the system engine under `/opt/cove-lab-159.0.8154.112-1` and loads an AppArmor rule allowing user namespaces only for that exact root-owned `chrome` path. Global settings and Chromium sandbox flags stay unchanged. Cove checks the system copy before use. When a release changes the engine pin an administrator must repeat setup for the new version. No administrator rights are requested through automatic updates. Never run Cove as root or disable its sandbox.

## Updates and recovery

The main profile checks GitHub daily by default. **Preferences → Updates** lets you check now or turn off future downloads. Close all Cove Lab profiles and reopen the original launcher to apply a verified build. Custom data roots and debug builds skip automatic installation.

The [updater](../src/desktop_updates.rs) recognizes only newer numeric `desktop-v` tags with both assets for the current platform. It verifies the signature using [the pinned desktop public key](update.pub), repository, target, file, version, issue time, exact length and SHA-256. Activation rechecks the signature and bytes. An installed version can restart offline after the 180-day activation window. The original launcher remains intact and checks the active image before handing off to it.

The data root is `%LOCALAPPDATA%` on Windows or `$XDG_DATA_HOME` on Linux (normally `~/.local/share`). Profiles live in `CoveLabDesktop`. The sibling `CoveLabDesktopUpdates` holds the active and staged launches. On a failed process start Cove restores the previous selection. For a later startup crash, close all instances, keep a backup, move the updates folder aside and run a known-good compatible launcher. Older Chromium versions may be incompatible with newer profiles. Use a fresh profile when in doubt.

On Windows the launcher registers `HKCU\Software\Chromium\NativeMessagingHosts\org.cove.panel` for the Cove workspace extension. On removal, check the value points to this installation before removing this one registration. Back up profiles before removing any user data.

## Window controls in development

The linked 0.4.0 downloads have the original single-window integration. The following changes apply to builds from this source tree.

- Each managed browser window has its own GPUI sidebar, address editor and Extensions panel. Use **Full screen** in the lower bar or **F11** when GPUI has focus. Chromium still handles page content, site permission prompts, extension popovers and dialogs. System dialogs, tooltips and floating video surfaces do not get sidebars.
- A Win32 or X11 helper checks the owner of each browser window, clips its native frame and reports the document boundary. An unknown initial boundary keeps the document hidden. This approach still depends on Chromium creating a native frame. Initial presentation on different window managers, display scales and external monitors needs visual testing.
- The workspace extension pairs each regular window using a temporary local tab with a random title. Only the matching marker tab is removed. Private tabs stay out of the workspace extension. Their titles, address and available actions are read from the local browser frame. Manage private access to extensions from a regular window.
- On Windows the host disables Chromium’s occluded-window backgrounding heuristic because reparenting can otherwise leave the active page blank. This can increase work while another application covers Cove. Tab scheduling is unchanged.
- On Linux use X11 or XWayland with X-Resource 1.2, Shape, a session D-Bus, AT-SPI 2 and a working accessibility registry. Ubuntu packages include \`libxres1\`, \`libxext6\`, \`libatspi2.0-0t64\` and \`at-spi2-core\`. The Chromium sandbox requirements above still apply.
- The hosted integration test uses a temporary profile, two regular windows, a private window and a popup. It exercises address changes, a pinned extension, fullscreen transitions, private URL isolation, closing windows and reopening the profile. It checks known page colors on both sides of the GPUI boundary, including private fullscreen and return to windowed mode. This does not cover provider sign-ins, hardware keys, streaming services, GPU performance or every desktop environment.
- The [component list](THIRD-PARTY.txt) includes build dependencies. The dependency check reports unmaintained paste, ttf-parser, zbus_names, zvariant and zvariant_derive. Review the audit output before each release.

## Build and test

Use stable Rust with the MSVC C++ toolchain on Windows or a C++17 compiler and the [Linux dependencies in CI](../../.github/workflows/desktop-preview.yml). Run in `lab/desktop`.

```sh
cargo build --release --locked
cargo test --release --locked
python -B smoke.py target/release/cove-lab.exe  # Windows
python3 -B smoke.py target/release/cove-lab    # Linux with a display
```

The release workflow builds candidates with read-only repository permissions. On Windows, run `python windows_candidate.py` from this directory for the release build label and the binary scan. The build groups complete read-only Rust diagnostic strings in their own COFF subsection before the final link. Only the temporary section names change. The string bytes and instructions stay intact. The release tests run against the final executable. Review the CI run, match its SHA-256 values and check the exact executables with `tools/publication.py files`. The publisher signs each platform once using the separate Keychain identity and [signing tool](../../packaging/SignUpdate.swift) built with `-D DESKTOP_CHANNEL`. Keep signing credentials off the runners. Run `updates::tests::rehearsal` with `COVE_RELEASE_DIR` set to the signed folder and `updates::tests::public_channel` after publication. Both tests use `cargo test --release --locked --lib TEST_NAME -- --ignored`. Publish the two launchers, both signed JSON files and checksums as a prerelease. Each set of bytes requires a new version.
