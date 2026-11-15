# Changelog

## 0.4.0 — 2026-11-14 · Banking, godowns, batches, print layouts

### Added
- Corporate typography: IBM Plex Sans / Plex Mono bundled locally (SIL OFL); flatter, squarer styling.
- Migration 0004: godowns, item batches, invoice discount & charges, cheque status, loans, business logo.
- Discount on bill (spread across item lines before GST) and additional charges (freight, packing) with GST.
- Godowns with stock transfers and godown-wise stock; batch & expiry tracking with an expiring-stock report.
- Cash & Bank: transfers, journal entries, chart of accounts, cheque clear/bounce (bounce reopens the
  invoice), loans with EMI and interest, cash book / bank book.
- Invoices: logo, A4/A5/thermal 80 mm/58 mm layouts, colour themes, WhatsApp/email sharing.
- Dashboard payment reminders for overdue invoices.
- CSV import for parties and items (with templates); Code 128 barcode labels.
- GSTR-1 JSON export (one month) for the GST offline tool.
- Business switcher and "Add another business".

## 0.3.0 — 2026-11-14 · Every module live

### Added
- Migration 0003: supplier bill/reference numbers, document conversions, expenses/other income, business
  settings, backup history.
- One document engine for sale invoices, estimates, sale orders, delivery challans, credit notes, purchase
  bills, purchase orders and debit notes, with conversions (estimate → invoice, PO → bill, invoice → return).
- Payments out to suppliers; returns reduce the original document's balance.
- Expenses and other income with categories and GST input credit.
- Reports: sale/purchase registers, day book, party statement, all parties, stock summary, low stock,
  item-wise sales/purchases, profit & loss, balance sheet, trial balance, cash flow, expense/income — print
  and CSV export.
- GST: GSTR-1 working sections (B2B, B2CL, B2CS, CDNR, HSN split B2B/B2C, documents) and GSTR-3B summary.
- Settings: business profile, invoice prefixes, terms/footer/signatory, bank details and UPI QR on
  invoices, staff users and roles, password/PIN, encrypted backup and safe restore, verify data, sample data.
- GST invoice print layout: HSN tax summary, amount in words, bank details, UPI QR, terms, signature.
- macOS-grid app icon.

See docs/COVERAGE.md for what remains against the reference feature set.

## 0.2.0 — 2026-11-14 · Parties, items, sales, payments, charts

### Added
- **Migration 0002** (applies automatically to existing databases): parties, items, stock movement ledger,
  invoice numbering series, documents and lines (immutable once issued), bank accounts, payments and
  allocations.
- **Parties**: customers/suppliers with GST type, GSTIN-derived state, credit period and limit, opening
  balance posted to the ledger, live balance, transaction history.
- **Items**: products/services with HSN/SAC, GST unit codes, inclusive/exclusive prices, MRP, GST and cess,
  opening stock (posted to the ledger), low-stock level, stock adjustments with reason, movement history.
  Purchase prices hidden from roles without `items.view_cost`.
- **Sale invoices**: party or walk-in cash sale, place of supply, CGST/SGST/UTGST/IGST chosen
  automatically, line discounts, inclusive pricing, round-off, live totals calculated in Rust, gapless
  numbering per financial year, stock and double-entry posting in one transaction, payment at billing.
  Composition/unregistered businesses issue bills of supply with no GST. Cancellation reverses accounts and
  stock and keeps the number.
- **Payments in**: cash, UPI, bank transfer, cheque, card; against one invoice or oldest-first; receipt
  numbering; no bank credentials ever requested.
- **Cash & Bank**: bank accounts with IFSC/UPI validation and opening balances.
- **Dashboard**: sales vs received bar chart (last 7 days / this month / this FY), month-on-month change,
  receivable/payable, cash/bank, stock value, low-stock count, recent transactions.
- Basic invoice printing through the system print dialog.

### Known gaps
- Purchases, expenses, reports, GST returns, settings, invoice templates/PDF export, staff users, backup.

## 0.1.0 — 2026-11-14 · Foundation

### Added
- **Business rules (`stella-core`)**: integer-paise money with half-away-from-zero rounding; Indian number
  formatting; GST line calculation (tax-exclusive and tax-inclusive, CGST/SGST, CGST/UTGST, IGST, cess,
  percentage and flat discounts); invoice totals with round-off; GST state codes with UTGST rules; GSTIN
  checksum validation; double-entry validation; default chart of accounts; financial-year logic. 26 tests.
- **Database (`stella-db`)**: SQLCipher-encrypted SQLite; checksummed forward-only migrations; refuses
  databases from newer versions; owner account with Argon2id; login throttling with escalating lockouts;
  PIN/password unlock; password change; businesses with seeded accounts, roles and financial year;
  permission catalogue and five built-in roles; immutable journal; hash-chained append-only audit log;
  integrity checks. 16 tests.
- **Desktop app**: Tauri 2 shell; database key in the OS keychain; per-command permission manifest;
  strict CSP; backend idle auto-lock (10 min).
- **UI**: Stella design system using brand colours #064734 / #E0FFC2 and the Stella logo; owner setup,
  sign-in, lock screen (⌘/Ctrl+L, 5-minute idle lock), business creation, app shell and dashboard with
  ledger-backed balances and "Verify data".

### Decisions
- **rusqlite instead of SQLx**: needed SQLCipher support and SQLite's online backup API (for the backup
  module); Stella uses a single local connection, so SQLx's async pool adds nothing.
- **SvelteKit 3** (current release): configuration lives in `vite.config.ts`; `$lib` is replaced by
  `#lib` subpath imports.

### Known gaps (not yet built)
- Installation activation (vendor password) — planned for the packaging phase.
- Account recovery key, staff user management, PIN setup screen, Touch ID / Windows Hello.
- All business modules after the dashboard; modules show as "Soon" in navigation and are not clickable.
- Not yet run on Windows.
