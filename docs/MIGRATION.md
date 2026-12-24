# Import a saved Cove workspace on Mac

For Arc exports or browser bookmarks, use [Import links](README.md#bring-your-links). Existing Chromium profiles are detected automatically. Quit all copies before switching builds.

The following tools are for a compatible offline Cove session. They require a closed source profile and a fresh destination. They skip website sessions, credentials, extension state and pairing keys. A workspace can include private links, notes and disabled rules. Keep the backup private.

## Preview the import

Run the 0.6 launcher with absolute paths. Set `source_profile` to the directory containing the saved `session.json` and its existing workspace lock. Use a real directory that only your user can write to.

```sh
app="/Applications/Cove.app/Contents/MacOS/cove"
source_profile="/absolute/path/to/source"
root=$(mktemp -d "$HOME/CoveTrial.XXXXXXXX")
"$app" --import-workspace --dry-run "$source_profile" "$root"
```

Check the counts. A locked, invalid or incompatible session stops the import. The dry run creates no workspace. The destination must be outside the source and contain neither an existing browser profile nor a workspace backup.

## Apply and check

```sh
"$app" --import-workspace --apply "$source_profile" "$root"
COVE_LAB_ROOT="$root" "$app"
```

The importer verifies a backup at `CoveWorkspaceBackup/session.json` before it writes the new workspace in `CoveChromium/CoveDesk`. It disables imported rules and Boosts and pauses automatic archiving. Review the results and reopen with the same command. A custom profile root disables automatic updates.

## Restore into a new folder

```sh
"$app" --import-workspace --restore "$root/CoveWorkspaceBackup" "$root/recovered"
```

Restore checks the checksum and session format. The destination must be new. The source stays untouched. Keep independent backups of website data.

Run `python3 -B tests/migration.py "$app"` to exercise the import, restart, conflict and restore cases with disposable data.
