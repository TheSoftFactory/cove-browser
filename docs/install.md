# Download Cove

These are the current public previews. They still appear as **Cove Lab** when you open them. **Cove 0.6.0 is in development.** It will be a fresh install on all three platforms.

Use a test profile and keep your usual browser for sensitive accounts. You can try Cove without making it your default browser or creating an account.

## Mac

**[Download for Apple silicon](https://github.com/TheSoftFactory/cove-browser/releases/download/lab-v0.3.9/Cove-Lab-Mac-arm64.zip)** · [0.3.9 release notes and checksum](https://github.com/TheSoftFactory/cove-browser/releases/tag/lab-v0.3.9)

1. Check **Apple menu → About This Mac**. You need an Apple chip and macOS 14 or later.
2. Quit any running copy. Compare the ZIP’s checksum with the release notes, then unzip it and move the app to an Applications folder you can write to. Leave its filename unchanged for this version.
3. Open the app. It has a local signature and lacks Apple notarization. macOS may block it. [Apple explains the warnings](https://support.apple.com/en-us/102445).

## Windows

**[Download for Windows x64](https://github.com/TheSoftFactory/cove-browser/releases/download/desktop-v0.4.0/Cove-Lab-Windows-x64.exe)** · [Download the matching signature](https://github.com/TheSoftFactory/cove-browser/releases/download/desktop-v0.4.0/cove-chromium-windows-x64.json) · [0.4.0 release notes](https://github.com/TheSoftFactory/cove-browser/releases/tag/desktop-v0.4.0)

1. Save both files in the same folder. [Verify the download](../desktop/README.md#verify-a-download) before opening it. Windows may warn because this preview has no Authenticode signature.
2. Open the launcher as your usual Windows user. The first launch downloads about 208 MB for Chromium.
3. Keep the launcher and use it to start Cove again.

## Linux

**[Download for Linux x64](https://github.com/TheSoftFactory/cove-browser/releases/download/desktop-v0.4.0/Cove-Lab-Linux-x64)** · [Download the matching signature](https://github.com/TheSoftFactory/cove-browser/releases/download/desktop-v0.4.0/cove-chromium-linux-x64.json) · [0.4.0 release notes](https://github.com/TheSoftFactory/cove-browser/releases/tag/desktop-v0.4.0)

1. Use an x64 desktop with X11 or XWayland. On Ubuntu, review the [sandbox setup for this release](https://github.com/TheSoftFactory/cove-browser/blob/desktop-v0.4.0/lab/desktop/README.md#ubuntu) before launching. Keep the sandbox enabled.
2. Save the launcher and signature together. [Verify the download and make it executable](../desktop/README.md#verify-a-download).
3. Start the launcher as your usual user. It downloads about 168 MB for Chromium on first use. Keep it for future launches.

## What to expect

The Windows and Linux downloads have the sidebar in the primary window. Additional windows, private browsing, full screen and extension controls still have limitations in those builds. The Mac preview includes the sidebar in each browser window.

Preview builds check GitHub for signed updates by default. Use **Preferences → Updates** to change that setting. The new 0.6 series starts its own update feed. Your current copy will stay on its existing version when 0.6.0 appears.

[Take the tour](README.md) · [Report a problem](https://github.com/TheSoftFactory/cove-browser/issues/new) · [Security and privacy](../SECURITY.md)
