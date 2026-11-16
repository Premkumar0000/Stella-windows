# Upgrading Stella without losing data

## Where the data lives

| | Windows | macOS |
|---|---|---|
| Database (encrypted) | `%APPDATA%\in.stella.desktop\stella.db` | `~/Library/Application Support/in.stella.desktop/stella.db` |
| Safety copies before each upgrade | `%APPDATA%\in.stella.desktop\upgrade-backups\` | `.../in.stella.desktop/upgrade-backups/` |
| Database key | Windows Credential Manager | Keychain |

The installer replaces only the program files. It never touches the folders above.

## Rules for every new version (developer)

1. Raise `version` in `src-tauri/tauri.conf.json` (for example 0.1.0 → 0.2.0).
2. Never change the identifier `in.stella.desktop`. A different identifier is a different app with an empty database.
3. Never edit an existing file in `crates/stella-db/migrations/`. Add a new numbered file and list it in
   `crates/stella-db/src/connection.rs`. Edited migrations are detected and refused.

## Upgrading at the customer's PC

1. In Stella: take a **Backup** and copy it to the pendrive.
2. Close Stella.
3. Run the new installer from the pendrive, signed in to the **same Windows user account**. Do not uninstall first.
4. Open Stella, sign in, check recent invoices.

If you ever uninstall, leave “delete application data” unticked.

## Automatic safety copy

When a new version opens an older database for the first time, Stella first saves an exact copy of the
database file in `upgrade-backups/`, named like
`stella-<time>-schema4-before-schema5.db`. The copy stays encrypted with the same key.
If the copy cannot be saved (for example, the disk is full), Stella does not upgrade and leaves the data untouched.
The newest 5 copies are kept.

## Going back to the copy (only if an upgrade went wrong)

1. Close Stella. Reinstall the **previous** Stella version (a newer database will not open in an older version).
2. In the data folder, rename `stella.db` to `stella.db.broken`, and delete `stella.db-wal` and `stella.db-shm` if present.
3. Copy the newest file from `upgrade-backups/` into the data folder and rename it to `stella.db`.
4. Open Stella. Anything entered after the upgrade is not in the copy.
