# Copy a WebKit 0.4.2 workspace to Cove Lab

Lab starts with a separate Chromium profile. It only reads a WebKit workspace when you explicitly run the migration command. You can keep using WebKit 0.4.2 without doing anything.

The command copies the workspace in `session.json`. It preserves Spaces, profile assignments, folders, shared favorites, pins, saved and archived links, Easels and preferences. The Chromium copy starts with automatic archiving paused so older links survive its first launch. Review routing rules and Boosts before re-enabling them. They start disabled in the copy. Cookies, passwords, website storage, browsing history, installed extensions, sync keys and updater settings stay where they are.

## Preview

Quit both apps. Use absolute paths to real directories. The example uses the standard 0.4.2 profile on macOS. Change `source_profile` if you used `COVE_PROFILE`. For testing, use a disposable source and a fresh private root. Keep both copies private because even a saved link can contain sensitive information.

```sh
lab="/Applications/Cove Lab.app/Contents/MacOS/cove-lab"
source_profile="$HOME/Library/Application Support/CoveBrowser2"
root="$HOME/Library/Application Support"
"$lab" --migrate-webkit --dry-run "$source_profile" "$root"
```

The preview takes the existing workspace lock, reads and validates the source and checks for destination conflicts. It creates no files. The JSON counts include pins and shared favorites in `saved_links`. Archived links are counted separately. Review the settings that will change in the copy.

Both `CoveWebKitBackup` and `CoveChromiumLab3` must be absent under `root`. To keep an existing Lab profile, choose another root with `root=$(mktemp -d "$HOME/CoveTrial.XXXXXXXX")` and repeat the preview. The root must be writable by you alone. Checks reject locked profiles, linked paths, invalid data and sessions larger than 64 MiB. Use the original files written by 0.4.2. Avoid editing the JSON to force an import.

## Copy and verify

```sh
"$lab" --migrate-webkit --apply "$source_profile" "$root"
```

The command repeats validation. It writes and reads back an exact private backup at `$root/CoveWebKitBackup/session.json` and its checksum before creating `$root/CoveChromiumLab3/CoveDesk/session.json`. It never merges or replaces an existing profile. If interrupted, retain any files it created, choose another fresh root and preview again. The checksum detects accidental changes. Only restore backups you trust.

After a successful copy into the standard folder, open Lab normally. **For a custom root only**, use this command each time. Setting `COVE_LAB_ROOT` disables in-app updates, so keep a custom test build current manually.

```sh
COVE_LAB_ROOT="$root" "$lab"
```

Check your Spaces, folded folders, pins and saved links. Quit and relaunch, then repeat the check. Lab and WebKit save changes independently.

## Return to WebKit

Quit Lab and open the original 0.4.2 app normally to resume the untouched original profile. To check a backup separately, restore it into a **new** directory and run the WebKit executable with that directory.

```sh
recovery="$root/CoveRecovered"
"$lab" --migrate-webkit --restore "$root/CoveWebKitBackup" "$recovery"
COVE_PROFILE="$recovery" "/Applications/Cove.app/Contents/MacOS/cove"
```

Restoration checks the checksum and original workspace format. It restores the source settings, including active rules and archiving. The backup preserves the WebKit website data store identifiers. On the same Mac, WebKit can reconnect to those stores. This is a workspace recovery procedure and does not back up website data.

## Repeat the checks

Run from `lab/` after building. The default test uses the real command and starts the native workspace process twice over a private local socket. It checks the entire session received by the panel, source preservation, private files, refusal of linked or existing destinations, active locks, invalid input and a changed backup. It runs without a browser window.

```sh
cargo build --release --locked
python3 -B tests/migration.py target/release/cove-lab -v
```

To include two real 0.4.2 launches, set the path to an existing WebKit test build. The fixture creates disposable workspaces with random website store identifiers. It checks that both the restored and original workspaces load the saved loopback page. It closes only the test processes it launched.

```sh
COVE_TEST_WEBKIT_042="/path/to/0.4.2/Cove.app" \
  python3 -B tests/migration.py target/release/cove-lab -v
```

These tests cover the Chromium workspace process and the WebKit app. Visual inspection of the packaged GPUI sidebar remains a separate check.
