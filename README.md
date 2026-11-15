# Stella

Offline-first business management, GST billing, inventory and accounting for Indian businesses.
Desktop app for **Windows 10+** and **macOS 10.15+**. One complete edition; every feature for every customer.

> Status: **foundation build (v0.1.0)** — owner account, login, lock screen, business setup, dashboard and
> data verification work end to end. Business modules (parties, items, sales, …) are next. See
> [CHANGELOG.md](CHANGELOG.md).

## Stack

| Layer | Technology | Where |
|---|---|---|
| UI | SvelteKit 3 (static SPA), Svelte 5, strict TypeScript, plain CSS design tokens | `src/` |
| Desktop shell | Tauri 2 | `src-tauri/` |
| Business rules | Pure Rust, no I/O (money, GST, GSTIN, ledger, financial year) | `crates/stella-core/` |
| Database | SQLite + SQLCipher (rusqlite), checksummed migrations | `crates/stella-db/` |
| Key storage | macOS Keychain / Windows Credential Manager | `src-tauri/src/keystore.rs` |

## Principles enforced in code

- **Money is integer paise.** No floating point anywhere in calculations.
- **All calculations and validation run in Rust.** The UI only displays results.
- **Double-entry ledger.** Journal entries must balance; posted entries cannot be updated or deleted (database triggers).
- **Tamper-evident audit log.** Hash-chained, append-only.
- **Encrypted at rest.** 256-bit random key, stored in the OS keychain, never on disk by Stella.
- **Data lives outside the install folder** (`~/Library/Application Support/in.stella.desktop/` or `%APPDATA%\in.stella.desktop\`).
- **Minimal native surface.** No shell, file system or HTTP access from the UI; only Stella's own commands, each listed in `src-tauri/build.rs` and granted in `src-tauri/capabilities/main.json`. Strict CSP.
- **Roles and permissions** gate employees; the licence never gates features.

## Development

Prerequisites: Node 20+, Rust (rustup), Xcode Command Line Tools (macOS) or Visual Studio Build Tools + WebView2 (Windows).

```bash
npm install
```

```bash
npm run tauri dev
```

```bash
npm run test:rust && npm test && npm run check
```

```bash
npm run tauri build
```

The first Rust build compiles SQLCipher and OpenSSL from source and takes a few minutes.

## Layout

```
crates/stella-core   pure business rules + unit tests
crates/stella-db     encrypted SQLite, migrations, repositories + tests
  migrations/        SQL migrations (never edit one that has shipped — add a new one)
src-tauri/           Tauri commands, state, keystore, security config
src/lib/components   design-system components
src/lib/layouts      app shell, auth layout, root gate
src/lib/modules      one folder per business module (UI + typed command client)
docs/                research, architecture and decisions
```

SvelteKit 3 uses Node subpath imports: import shared code as `#lib/...` with the file extension
(e.g. `#lib/services/ipc.ts`).
