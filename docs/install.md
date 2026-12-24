# Download Cove

**[Cove 0.6.0 preview](https://github.com/TheSoftFactory/cove-browser/releases/tag/v0.6.0)** · [Signed updates](UPDATES.md) · [SHA-256 checksums](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/SHA256SUMS.txt)

**Install 0.6.0 manually the first time.** Earlier previews stay on their own update feeds. Quit all copies of Cove and back up your browser data first. Cove can reuse an existing Chromium preview profile on the same device.

Try Cove with test data and keep your usual browser for sensitive accounts. You can try it without making it your default browser or creating an account.

## Mac

**[Download for Apple silicon](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/Cove-Mac-arm64.zip)** · [Download the matching signature](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/cove-chromium-mac-arm64.json)

1. Check **Apple menu → About This Mac**. You need an Apple chip and macOS 14 or later.
2. Save both files together. [Verify the ZIP](#verify-a-download) and unzip it. Move `Cove.app` to an Applications folder you can write to. Keep the filename unchanged. If a different app has that name, choose another folder.
3. Open the app. This preview has a local signature and lacks Apple notarization. macOS may block it. [Apple explains the warnings](https://support.apple.com/en-us/102445).

## Windows

**[Download for Windows x64](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/Cove-Windows-x64.exe)** · [Download the matching signature](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/cove-chromium-windows-x64.json)

1. Save both files in the same folder. [Verify the download](#verify-a-download) before opening it. Windows may warn because this preview has no Authenticode signature.
2. Open the launcher as your usual Windows user. The first launch downloads about 208 MB for Chromium.
3. Keep the launcher and use it to start Cove again.

## Linux

**[Download for Linux x64](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/Cove-Linux-x64)** · [Download the matching signature](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/cove-chromium-linux-x64.json)

1. Use an x64 desktop with X11 or XWayland. On Ubuntu, review the [sandbox setup](../desktop/README.md#ubuntu) before launching. Keep the sandbox enabled.
2. Save the launcher and signature together. [Verify the download](#verify-a-download), then run `chmod u+x "$HOME/Downloads/Cove-Linux-x64"` if you saved it in Downloads.
3. Start the launcher as your usual user. It downloads about 168 MB for Chromium on first use. Keep it for future launches.

## What to expect

The sidebar, address bar and extension controls appear in regular and private browser windows, including full screen. Extension availability depends on private browsing permissions. Display scaling, graphics drivers and window managers can affect how the page fits inside the window.

The main profile checks GitHub about once a day for newer signed previews. Change that setting in **Preferences → Updates**. When an update is ready, quit all profiles and reopen Cove. [How to recover a previous build](UPDATES.md#installation-and-recovery)

## Verify a download

Keep the original filenames. From a trusted checkout of the [Cove repository](https://github.com/TheSoftFactory/cove-browser), use the [verification tool](../desktop/verify.py) with Python 3 and OpenSSL 3 or later. These examples assume the package and its JSON signature are in Downloads. On Mac, the built-in LibreSSL lacks the required command. Use OpenSSL 3 or later on your PATH.

| Platform | Command from the repository root |
| --- | --- |
| Mac | `python3 desktop/verify.py 0.6.0 "$HOME/Downloads/Cove-Mac-arm64.zip"` |
| Windows PowerShell | `python desktop/verify.py 0.6.0 "$HOME\Downloads\Cove-Windows-x64.exe"` |
| Linux | `python3 desktop/verify.py 0.6.0 "$HOME/Downloads/Cove-Linux-x64"` |

Look for **Verified**, the filename and version. Stop if verification fails. The [checksums](https://github.com/TheSoftFactory/cove-browser/releases/download/v0.6.0/SHA256SUMS.txt) can also detect an incomplete download.

[Take the tour](README.md) · [Report a problem](https://github.com/TheSoftFactory/cove-browser/issues/new) · [Security and privacy](../SECURITY.md)
