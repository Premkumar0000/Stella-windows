# Stella — Phase 1 Recommendations

Status: **Draft for approval** · 14 November 2026 · Companion to [FEATURE-MATRIX.md](FEATURE-MATRIX.md)

These are recommendations to be turned into the Phase 2 documents (ARCHITECTURE, DATABASE-DESIGN, SECURITY, INSTALLATION-AND-LICENSING, TEST-PLAN) once approved. Nothing here has been implemented.

---

## 1. Architecture

### 1.1 Shape

```
stella/
├── crates/
│   ├── stella-core/      Pure Rust domain: money, tax, ledger posting, stock, numbering.
│   │                     No I/O. 100% unit-testable. Reusable by mobile and cloud.
│   ├── stella-db/        SQLx + SQLite: migrations, repositories, transactions.
│   ├── stella-services/  Use-cases: CreateInvoice, RecordPayment, CloseYear…
│   │                     Orchestrates core + db inside one DB transaction. Enforces permissions.
│   ├── stella-security/  Auth (Argon2id), sessions, role permissions (authz), key management,
│   │                     licence verification (device activation only — never feature gating).
│   ├── stella-backup/    Snapshot, encrypt, verify, restore.
│   ├── stella-print/     PDF rendering + ESC/POS thermal output.
│   └── stella-sync/      (stub in v1) outbox, device identity, future protocol.
├── src-tauri/            Thin command layer: deserialize → call service → serialize.
│   ├── capabilities/     Minimal per-window permissions.
│   └── migrations/       (or under stella-db)
├── src/                  SvelteKit (adapter-static, SPA, ssr=false), Svelte 5, strict TS.
│   └── lib/modules/<module>/  UI + typed client for that module's commands.
├── tools/
│   └── stella-vendor/    Separate CLI kept off customer machines: signs licences.
└── tests/ (unit in crates; integration against real SQLite; e2e via WebDriver)
```

**Why Rust for business logic rather than TypeScript:** financial rules must be authoritative on the side that writes the database, and the frontend must not be able to bypass them. Keeping them in a no-I/O crate makes them testable and reusable by Tauri mobile and a future sync server. The UI shows totals by calling a `preview_invoice` command (Tauri IPC is sub-millisecond); the same function recomputes on save, so the UI never decides a total.

### 1.2 Key decisions

| Decision | Recommendation | Reason |
|----------|----------------|--------|
| Frontend | SvelteKit static SPA, Svelte 5 runes, no UI kit | Small bundle; own design system. |
| IPC | Typed Tauri commands per use-case; types generated from Rust (`specta`/`ts-rs`) | No generic "run SQL" command; one source of truth for types. |
| DB | SQLite (WAL mode) via SQLx, **SQLCipher** build for encryption at rest | Offline, transactional; encryption without a separate server. |
| IDs | UUIDv7 everywhere | Sortable, collision-free across devices for future sync. |
| Money | `i64` paise; quantities `i64` in thousandths; rates in basis points×100 | No floating point. |
| PDF | Render server-side in Rust (spike: Typst embedded vs. HTML-to-PDF via webview) | Deterministic output on both OSes; see §5. |
| Data location | macOS `~/Library/Application Support/in.stella.app/`, Windows `%APPDATA%\Stella\` (Tauri `app_data_dir`) | Separate from install directory; survives updates. |
| Updates | Tauri updater, signed (minisign/Ed25519), user-confirmed, never mid-transaction | |
| Telemetry | None by default; opt-in crash reports only | Privacy brief. |
| Editions | **One complete edition.** No entitlement layer. | Business decision, 14 Nov 2026. |
| Access control | Every service call checks `authz::require(session, Permission::X, business_id)` | Employees restricted by role; licence never consulted here. |

### 1.3 Future backend caveat (WordPress on Pantheon)

WordPress is a reasonable fit for the **licence portal, customer accounts, device registry and downloads**. It is a poor fit for the **sync engine** of financial data: Pantheon's request timeouts, no long-running workers, and PHP/MySQL request model make reliable ordered, idempotent, conflict-aware sync hard. Recommendation: use WordPress for licensing/accounts, and plan a small dedicated sync service (or a managed backend) when sync is built. Stella's protocol will be defined independently so either can serve it.

---

## 2. Database design (outline)

Full design comes in `DATABASE-DESIGN.md`. Principles:

1. **Every business-owned row carries `business_id`** and every query is scoped by it in the repository layer (no unscoped repository methods).
2. **Documents are immutable once posted.** Edits create a new revision + reversing journal; cancellation creates reversal entries and keeps the number. Drafts are mutable.
3. **Line items store a frozen snapshot**: HSN, rate, tax split, unit, price, names. Changing an item or tax rate never alters past invoices.
4. **Double-entry ledger is the source of truth for balances.** Party, cash, bank balances are derived from journal lines (with cached balances updated in the same transaction and verifiable).
5. **Stock is a movement ledger** (`stock_movements`), with batch/serial references; on-hand is derived and cached.
6. **Soft delete + audit log** for everything; no hard deletes of financial data.

Core tables (grouped):

- **Identity & access:** `users`, `roles`, `role_permissions`, `user_business_access`, `sessions`, `login_attempts`
- **Business:** `businesses`, `business_settings`, `financial_years`, `period_locks`, `document_series` (per business, per doc type, per device)
- **Masters:** `parties`, `party_addresses`, `party_groups`, `items`, `item_categories`, `units`, `unit_conversions`, `price_lists`, `price_list_items`, `warehouses`, `batches`, `serials`, `custom_field_defs`, `custom_field_values`
- **Tax:** `tax_rates` (effective_from/to), `tax_groups`, `hsn_codes`, `states` (GST state codes, UT flag)
- **Documents:** `documents` (one table, `doc_type` = invoice, estimate, sale_order, challan, credit_note, purchase_bill, purchase_order, debit_note, expense, other_income…), `document_lines`, `document_line_taxes`, `document_charges`, `document_links` (estimate→invoice, order→invoice partial), `document_revisions`
- **Money:** `accounts` (chart of accounts incl. each bank/cash/party control), `journal_entries`, `journal_lines` (CHECK debit ≥ 0, credit ≥ 0, one side zero), `payments`, `payment_allocations` (bill-wise), `cheques`, `loans`, `bank_statement_lines`, `reconciliation_matches`
- **Inventory:** `stock_movements`, `stock_balances` (cache)
- **Compliance:** `einvoice_records`, `ewaybill_records`, `gst_return_exports`
- **System:** `audit_log` (append-only, hash-chained), `app_settings`, `backups`, `schema_migrations` (SQLx), `device`, `sync_outbox`
- **Licensing (device-level, not per business):** `licence` (licence_id, customer_ref, device_hash, issued_at, signed_token, activated_at, last_verified_at) and `licence_events` (activated, verified, failed_check, reactivated). The signed licence file outside the database is the authority; the table is a record. **No expiry, plan, edition, entitlement or feature columns.**

**Permissions model:** `permissions` is a fixed catalogue seeded by migration (e.g. `sales.invoice.create`, `sales.invoice.cancel`, `reports.profit.view`, `bank.view`, `backup.restore`, `users.manage`). `roles` are per business: built-in Owner, Administrator, Accountant, Manager, Salesperson (editable copies) plus custom roles. Owner always has all permissions and cannot be removed. Sensitive actions (cancel/edit posted documents, restore, period unlock, delete party) can additionally require PIN re-entry.

Invariant checks run on every posting (in a service, plus a verify command): Σdebit = Σcredit per entry; cached balances = recomputed balances; stock cache = Σmovements; document totals = Σlines.

**GST rounding:** compute tax per line in paise with half-up rounding, then sum; invoice round-off posted to a Round-off account. Make "per-line vs. per-rate-group" rounding a business setting only after checking GSTN schema tolerances.

---

## 3. Security

### 3.1 Top risks and mitigations

| # | Risk | Mitigation |
|---|------|-----------|
| 1 | Malicious/compromised frontend code (XSS via party names, imported files) invokes native commands | Strict CSP, no remote content, no `shell`/arbitrary `fs` capabilities, every command checks the session's permissions server-side in Rust. Sanitise rich text. |
| 2 | Someone copies the `.db` file | SQLCipher encryption; key in OS keychain (macOS Keychain / Windows Credential Manager via `keyring`). **Honest limit:** anyone logged into the same OS account while Stella is unlocked can, with effort, reach the key. |
| 3 | Leaked or reused backups | Backups encrypted with a key derived (Argon2id) from a backup passphrase or the business recovery key; manifest is authenticated (AES-256-GCM). |
| 4 | Licence bypass / copying | Ed25519-signed installation password bound to the Device Code, checked by the installer and on every launch. **Honest limit:** a determined attacker can patch the binary; licensing deters casual copying, it cannot prevent cracking. With one edition there is no "unlock higher tier" incentive, which narrows the attack to running without a licence at all. |
| 5 | Vendor signing key theft (licence or update key) | Keys only on the vendor machine / hardware token; never in the repo, CI logs or app. Separate keys for licences and updates. |
| 6 | Tampering with financial history | Posted documents immutable; reversals only; append-only hash-chained audit log; period locks. |
| 7 | Brute-force local login | Argon2id (tuned ~250 ms), exponential back-off, lockout + owner unlock, auto-lock on idle. |
| 8 | Lost owner password = lost business | Recovery key generated at setup (printed / saved by user), wraps the DB key. No vendor backdoor. |
| 9 | Restore overwrites good data | Validate → version check → auto-backup current → show diff summary → restore into temp → integrity check → swap. |
| 10 | Malicious update | Signature verification (Tauri updater), HTTPS only, pre-update backup, migrations in a transaction. |
| 11 | Banking misuse / overclaiming | Never ask for bank passwords, UPI PIN, OTP, card PIN. UI copy states Stella records transactions and cannot move money. |
| 12 | Payment spoofing (future) | Payment status only from signed gateway webhooks to the server, never from the client. |
| 13 | Supply chain | Minimal deps, `cargo audit`, `cargo deny` (licence + advisories), `npm audit`, lockfiles, pinned versions. |

A STRIDE threat model for authentication, licensing, banking and backup will be the first section of `SECURITY.md`.

### 3.2 Licensing and installation activation (decided 14 Nov 2026)

**Decisions:** one complete edition · licence **never expires** · activated by a **one-time password that the vendor gives the customer and the customer enters during installation**.

**How the one-time password works (works fully offline)**

1. The installer shows the computer's **Device Code** (e.g. `STL-7QK4-M2XP-9HDR`), derived from a stable hardware ID (Windows SMBIOS UUID; macOS `IOPlatformUUID`), hashed so no hardware detail is exposed.
2. The customer sends you the Device Code (phone, WhatsApp, email).
3. You run `stella-vendor issue --customer "<name>" --device STL-7QK4-M2XP-9HDR` on **your** machine. It signs `{licence_id, customer, device_hash, issued_at}` with your private Ed25519 key and prints the **Installation Password**, and records it in your local activation register.
4. The customer pastes the password into the installer. The installer verifies the signature with the public key built into Stella and checks that it matches this computer's Device Code. Installation continues only if both pass.
5. Stella re-checks the stored licence locally on every launch (no internet). Results: `Valid`, `Missing`, `Invalid`, `DeviceMismatch`. Anything other than `Valid` shows the activation screen.

**Why this meets "one-time":** the password only works on the computer whose Device Code it was signed for. Copying the installer and password to another PC fails. Nothing secret is stored in the installer or app — only the public key, which cannot create passwords.

**Password length — an honest trade-off.** A secure offline signature cannot be short: the password is about **110 characters**, shown in groups and meant to be **copy-pasted** from your WhatsApp/email message (a `.stella-licence` file option is also provided). A short typeable 16–20 character code would require either an internet check against your server, or a secret hidden inside the app, which can be extracted. Recommendation: the paste-able signed password.

**Platform behaviour**

| | Windows | macOS |
|---|---|---|
| Installer | NSIS installer (Tauri-supported) with a custom **Activation** page before files are copied | Apple's drag-to-Applications `.dmg` has no installer steps. Options: (a) **recommended:** activation is the first screen on first open, before any data is created; (b) a `.pkg` installer with a custom activation pane — technically possible but Apple's Installer plugin support is limited and fragile. |
| Licence stored at | `%PROGRAMDATA%\Stella\licence.json` (signed) | `/Library/Application Support/Stella/licence.json` or the user's Application Support |

On both platforms the **app's own launch check is the real protection**; the installer page is the customer-facing step. Someone who extracts the installer still cannot run Stella without a valid password for that computer.

**Policies to define (no expiry involved)**

- **Reinstall on the same computer:** the same password works again (same Device Code). No vendor contact needed.
- **New or repaired computer** (motherboard change, new PC): Device Code changes; the customer asks you for a new password. Your register shows their history so you can decide.
- **Moving data:** customer backs up on the old PC and restores on the new one after activation.

**Honest limits**

- Because licences are perpetual and offline, an issued password **cannot be revoked** remotely. If you ever need revocation, it would need an occasional online check, which you have not asked for.
- A determined attacker can patch the program to skip the check. Activation deters copying; it cannot make cracking impossible. Code signing and integrity checks raise the effort.
- Install limits and activation history are enforced by **you** through the vendor register, not by the software, until a licence server exists.
- Your private signing key is the crown jewel: keep it offline (ideally on a hardware token), with an encrypted backup. If it leaks, anyone can make passwords. It is separate from the app-update signing key.

### 3.3 One edition: licensing is separate from features

Stella has **one complete edition**. Every customer gets every feature at first launch. No tiers, no trial, no feature locking.

| Concern | Answers | Lives in | Can it hide a feature? |
|---------|---------|----------|------------------------|
| **Licence** | "Was Stella activated for this computer?" | `stella-security::licence` | **No.** |
| **Activation policy** | Reinstall and new-computer rules | Vendor CLI register | **No.** |
| **Permissions** | "May *this employee* do *this action* in *this business*?" | `stella-security::authz` | Yes — per user role, set by the owner. |

- There is no `Entitlement`, `Plan`, `Edition`, `Feature` or expiry type anywhere in the codebase, and no business command checks the licence.
- Business feature toggles (e.g. "turn off estimates") remain as **owner-chosen settings** for a simpler screen, never licence-driven.

---

## 4. Key technical challenges

1. **Thermal printing.** Webview printing to 58/80 mm printers is unreliable. Need raw ESC/POS: Windows via the spooler (`WritePrinter` RAW), macOS via CUPS raw queue, plus network (port 9100) printers. Requires hardware testing on both OSes — budget for printers.
2. **PDF generation offline and identical on both OSes.** Spike Typst-as-a-library vs. webview print-to-PDF (WKWebView `createPDF` / WebView2 `PrintToPdf`) in week 1 of Phase 4.
3. **Encryption + SQLx.** SQLx with SQLCipher requires a custom `libsqlite3-sys` feature build; verify cross-compilation and code-signing on both platforms early.
4. **GST correctness.** Schemas change (GSTR-1 JSON, e-invoice v1.1, HSN digits by turnover). Need versioned exporters and fixtures validated against GSTN offline tools.
5. **Windows 7/8 not possible** with Tauri 2 (WebView2/Win10+). macOS 10.15+.
6. **Code signing & notarisation**: Apple Developer ID + notarisation; Windows EV/OV certificate (or Azure Trusted Signing) to avoid SmartScreen. These cost money and need lead time.
7. **Future sync for an accounting ledger.** Last-write-wins is unsafe for financial records. Plan: append-only events per device, per-device document series to avoid number collisions, server-side ordering, and explicit conflict queues for master-data edits.
8. **Performance at 50k invoices / 100k lines:** reports must be SQL aggregates with proper indexes (`business_id, doc_type, doc_date`), keyset pagination, virtualised tables.

---

## 5. Performance targets (to benchmark in Phase 4/7)

On a mid-range machine (4-core, 8 GB, SSD) with the brief's dataset (1k parties, 10k items, 50k invoices, 100k lines):

| Metric | Target |
|--------|--------|
| Cold start to login screen | < 1.5 s |
| Dashboard after login | < 500 ms |
| Item/party search (type-ahead) | < 50 ms |
| Save invoice (10 lines, incl. stock + ledger posting) | < 100 ms |
| GSTR-1 for one month | < 2 s |
| Full-year P&L / balance sheet | < 3 s |
| Idle memory | < 200 MB |
| Installer size | < 20 MB |

---

## 6. Development roadmap

Estimates assume **2–3 experienced engineers + part-time QA/design**. They are ranges, to be refined after Phase 2.

| Phase | Scope | Duration | Exit criteria |
|-------|-------|----------|---------------|
| 1. Research | This document + feature matrix | done (pending approval) | Your approval; open questions answered |
| 2. Architecture docs | 5 docs in `docs/`, threat model, schema ERD, spikes (PDF, SQLCipher, ESC/POS) | 2–3 weeks | Docs approved; spikes prove feasibility on Win + Mac |
| 3. Design system & prototype | Tokens (#064734 / #E0FFC2), components, shell, dashboard, invoice flow | 3–4 weeks (overlaps 2) | Clickable prototype tested with 3–5 shopkeepers |
| 4. Foundation | Tauri+SvelteKit setup, migrations, encrypted DB, auth/roles/PIN/Touch ID/Windows Hello, installer activation + vendor CLI, business setup, backup/restore, audit log, CI on both OSes | 6–8 weeks | Foundation integration tests green on Win + Mac |
| 5a. Core modules | Parties, items/inventory (batch, serial, expiry, multi-warehouse, transfers), sales (all document types, recurring, multi-currency, loyalty, TCS/TDS), purchases, payments, expenses, fixed assets, cash & bank, cheques, loans, double-entry ledger | 16–20 weeks | Module tests + E2E steps 3–14 |
| 5b. GST & reports | GSTR-1/3B/4/9/9A, GSTR-2B reconciliation, HSN, e-invoice & e-way bill JSON, P&L, balance sheet, trial balance, cash flow, day book, ledgers, outstanding, bank reconciliation | 10–12 weeks | Reports reconcile with ledger; GST fixtures pass |
| 5c. Printing & customisation | A4/A5/thermal templates, PDF, bulk print, barcode labels, custom fields | 5–7 weeks | Tested on real printers on both OSes |
| 5d. Import, export & integrations | Excel/CSV import-export, Tally import/export, OCR bills, Google Drive backup; connectors for GSP (e-invoice/e-way API), WhatsApp Business API, SMS gateway, Razorpay payment links | 8–10 weeks | Each connector tested against the provider's sandbox |
| 6. Packaging | Signed installers (Windows NSIS with activation page, macOS notarised), updater, clean-install & upgrade tests | 3–4 weeks | Signed builds; activation + update with migration tested |
| 7. QA & hardening | Full E2E, perf benchmarks, security tests, pilot users | 6–8 weeks | No open critical/high defects; release-readiness report |
| **First launch total** | Everything above, released together | **~13–17 months** with 2–3 engineers (≈10–12 months with 4–5) | |

Items marked **Decide** in the feature matrix (multi-device sync, mobile apps, online store) need a hosted server and, for mobile, separate apps. They are **not** in the estimate above. Adding them to the first launch would add roughly 4–6 months and the cloud backend.

**One release with every feature, one edition, no expiry.** Every later update also goes to every customer. Dropping tiers and expiry removes work (no entitlement checks, trial/upgrade screens, renewal flows or plan-limit tests); putting everything in the first launch adds work, which is why the estimate grew from ~8–11 to ~13–17 months. Stella does not cap the number of businesses.

---

## 7. Decisions needed before Phase 2

See [FEATURE-MATRIX.md §7](FEATURE-MATRIX.md#7-open-questions-need-your-decision). Resolved on 14 Nov 2026: one complete edition; perpetual licence; one-time vendor password entered during installation; every feature in the first launch. Still open: whether sync, mobile and online store are part of the first launch; the macOS activation step (first-open screen recommended); firm data sharing; dropping Windows 7/8; GSP partner.
