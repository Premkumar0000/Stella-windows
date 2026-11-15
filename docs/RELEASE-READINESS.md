# Stella — Release Readiness Audit (v0.4)

Date: 14 November 2026 · Scope: desktop app for macOS and Windows before packaging.
Everything marked **Verified** was checked by a test, a script or real output in this audit.
Everything marked **Not verified** could not be checked on this Mac and needs Windows hardware or CI.

## 1. Automated checks

| Check | Result |
|---|---|
| Rust business rules (`stella-core`) | 30 tests pass |
| Rust database layer (`stella-db`) — every module incl. ledger balance, GST, backup/restore, permissions | 42 tests pass |
| Frontend unit tests (formatting, input parsing, barcodes) | 10 tests pass |
| TypeScript / Svelte strict type-check | 0 errors, 0 warnings |
| Command wiring (`npm run check:commands`) — every UI call ↔ Rust command, arguments, registration, permission grant | 86 commands, 88 calls, 0 problems |
| UI smoke test in the real app — every page, every document type, 6 dialogs, every tab, every report, every GSTR-1 section | 77 checks, 0 script errors, 0 error messages |
| Reports: horizontal scrolling | No report needs side-scrolling at the default window size |
| Printing (macOS): real PDFs of A4 invoice, 80 mm receipt, P&L, GSTR-1 (landscape), sale report (landscape), sales list (4 pages) | Rendered and inspected |
| Fonts embedded in PDFs | Roboto Regular / Medium / Bold; ₹ drawn by Roboto |

Run everything with `npm run verify`.

## 2. Security review

| Area | Finding | Status |
|---|---|---|
| Native surface | UI can call only Stella's own 86 commands; no shell, file-system or HTTP permissions granted | Verified |
| Command authorisation | Every command checks the signed-in session; every business command checks a role permission. Fixed: CSV-template download now requires sign-in | Verified (script) |
| SQL injection | All user values are bound parameters; string-built SQL only joins fixed fragments from code | Verified (review) |
| HTML injection | Svelte escapes all text. 4 raw-HTML spots insert only SVGs generated locally (QR, barcode) or a fixed page-size rule | Verified (review) |
| CSP | `default-src 'self'`, no remote scripts, no `eval`, `object-src 'none'`, `frame-ancestors 'none'`, prototype freezing | Verified |
| Data at rest | SQLCipher-encrypted database; 256-bit key in macOS Keychain / Windows Credential Manager | Verified (test reads raw file) |
| Passwords / PINs | Argon2id; lockout after 5 failures with escalating delay; constant-time-ish unknown-user path | Verified (tests) |
| Session | Auto-lock after 5 min (UI) and 10 min (backend, cannot be bypassed from UI) | Verified (code) |
| Financial integrity | Posted documents, journal, stock movements, payments, audit log are immutable (DB triggers); cancellations are reversals; hash-chained audit log | Verified (tests) |
| Backups | Encrypted with the user's backup password; restore validates, keeps the current data aside and rolls back on failure | Verified (tests) |
| External links | Only `https://wa.me/` and `mailto:` can be opened, and only messages Stella builds | Verified (code) |
| Exports | CSV formula-injection guard on exported text | Verified (code) |
| Logs | No passwords, PINs or keys logged | Verified (search) |
| Development code | Sample-data loader and print self-test compile only into debug builds; smoke-test reporter is a no-op in release | Verified (release binary strings check — see §4) |
| JavaScript dependencies shipped | 0 known vulnerabilities (`npm audit --omit=dev`) | Verified |
| Rust dependencies (504) | 0 known vulnerabilities; 5 advisories for unmaintained/unsound transitive crates (Linux-only `zbus`/`glib`, build-time `proc-macro-error`) | Verified (`cargo audit`) |
| Build tools | 4 low-severity advisories in a Vite plugin (`deepmerge`); not shipped | Accepted |

Known limits (by design, documented to customers):
- Anyone signed in to the computer while Stella is unlocked can use it; the key lives in the OS keychain for the user account.
- Licence activation is not built yet (packaging phase).
- Installers are not code-signed yet (needs Apple Developer ID and a Windows signing certificate).

## 3. macOS and Windows compatibility

| Item | macOS | Windows |
|---|---|---|
| Minimum OS | 11 (raised from 10.15: printing API needs 11) | 10 / 11 (WebView2) |
| Database key storage | Keychain | Credential Manager |
| Data location | `~/Library/Application Support/in.stella.desktop` | `%APPDATA%\in.stella.desktop` |
| Fonts | Bundled Roboto | Bundled Roboto (Segoe UI fallback) |
| Print | Native print with fixed page sizing (Verified) | WebView2 print dialog (**Not verified**) |
| Save PDF | Direct “Save PDF” button (Verified) | Print → “Microsoft Print to PDF” (button hidden) |
| Keyboard shortcuts | ⌘ shown | Ctrl shown |
| Installer | `.dmg` / `.app` (built here, see §4) | NSIS `.exe`, per-user install, WebView2 bootstrapper embedded (**Not verified**) |
| CI | `.github/workflows/build.yml` builds, tests, audits and packages on both | needs the repo on GitHub |

WebView2: Windows 11 and updated Windows 10 already include it. Machines without it need internet once
for the embedded bootstrapper; for fully offline installs switch `webviewInstallMode` to
`offlineInstaller` (+~130 MB installer).

## 4. Release build (macOS, built in this audit)

| Item | Result |
|---|---|
| `npm run tauri build` | Succeeded (it also caught a compile error in a guard added during the audit, fixed before this result) |
| `Stella.app` | 9.2 MB |
| `Stella_0.1.0_aarch64.dmg` | 5.2 MB |
| Architecture | arm64 (Apple Silicon). CI builds a universal (Apple Silicon + Intel) `.dmg` |
| Minimum macOS in Info.plist | 11.0 |
| Development hooks in release binary | None (`STELLA_SEED_DEMO`, `STELLA_PDF_SELFTEST`, `STELLA_UI_SMOKE`, smoke reporter strings absent) |
| Code signature | Ad-hoc only — Gatekeeper will warn until signed with an Apple Developer ID and notarised |

## 5. Before shipping to customers

1. Push to GitHub so CI builds and tests the Windows installer; install it on a real Windows 10 and 11 PC
   and repeat the smoke checklist (print, backup/restore, keychain).
2. Code signing: Apple Developer ID + notarisation; Windows OV/EV certificate or Azure Trusted Signing.
3. Licence activation (first-launch vendor password) and auto-update signing keys.
4. Test on a real thermal printer and an A4 printer.
