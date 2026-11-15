# Stella — Phase 1 Feature Matrix

Status: **Draft for approval** · Research date: **14 November 2026** · Author: Phase 1 research

This document records what the reference product (Vyapar) publicly documents for its **Silver** and **Gold** plans, how each feature depends on connectivity, and how Stella proposes to handle it. It is a research artefact, not a commitment that every row ships in the first release.

---

## 1. Sources

| ID | Source | Page date (from page metadata) | Accessed | Result |
|----|--------|-------------------------------|----------|--------|
| S1 | vyaparapp.in/blog/vyapar-app-features/ | Published 18 Dec 2025 | 14 Nov 2026 | Read. Broad feature list; does not mention Silver/Gold. |
| S2 | vyaparapp.in/index.php/desktop | Published 30 Oct 2023, modified 29 Sep 2026 | 14 Nov 2026 | Read. **Primary source for plan contents.** Prices render as "₹0" (loaded by JavaScript), so prices are not readable here. |
| S3 | vyaparapp.in/guides | — | 14 Nov 2026 | Read. Lists only 3 categories (Feature Guides, Hardware Integration, Troubleshooting); no individual guides. |
| S4 | vyaparapp.in/guides/feature-guides | — | 14 Nov 2026 | Read. **No guide titles rendered** — only site navigation. Individual guides could not be enumerated from this page. |
| S5 | vyaparapp.in/guides/how-to-make-bills-offline-in-vyapar | Published 18 Mar 2026, modified 6 Nov 2026 | 14 Nov 2026 | Read. |
| S6 | vyaparapp.in/guides/how-to-set-up-bank-details-and-payment-integration-in-vyapar | Published 18 Mar 2026, modified 5 Nov 2026 | 14 Nov 2026 | Read. |
| S7 | vyaparapp.in/guides/how-to-manage-gst-compliance-and-taxation-in-vyapar-app | Published 14 Mar 2026, modified 5 Nov 2026 | 14 Nov 2026 | Read. |
| S8 | vyaparapp.in/faq | — | 14 Nov 2026 | Read. No Silver/Gold detail; links to /pricing. |
| S9 | vyaparapp.in/videos | — | 14 Nov 2026 | Read. 64 video titles (titles only; videos not watched). |
| S10 | vyaparapp.in/videos/use-vyapar-app-on-multiple-devices-counters | Published 17 May 2026, modified 14 Nov 2026 | 14 Nov 2026 | Read. |
| S11 | vyaparapp.in/free/invoicing-software/e-invoicing | Published 17 Aug 2023, modified 11 Nov 2026 | 14 Nov 2026 | Read. **Only official page with readable prices.** |
| S12 | vyaparapp.in/pricing | — | 14 Nov 2026 | **Not readable** — content is rendered client-side; only the meta description came through. |
| S13 | vyaparapp.in/desktop/mac | — | 14 Nov 2026 | **HTTP 404.** Mac-specific behaviour taken from the Mac section of S2 only. |
| T1 | softwaresuggest.com/vyapar (third party) | "Pricing last updated 25 Jun 2026" | 14 Nov 2026 | Read. Used only to cross-check; **conflicts with S2** in places (see §2.3). |
| v1 | github.com/IamRamgarhia/Free-GST-Billing-Software | HEAD `2547d51`, 7 Nov 2026 | 14 Nov 2026 | Cloned and inspected (see §6). |

**Access limitations to note:** S4, S12 and S13 gave no usable content. Nothing from the Vyapar desktop app itself was inspected (no trial installed). Video pages were read for titles/descriptions only. Any row marked *"title only"* is evidenced by a video title in S9 and its exact behaviour is **unverified**.

---

## 2. Plans

> **Stella decision (14 Nov 2026): one complete edition.** Vyapar's plan names below are kept only to show where each feature came from, so that nothing documented is missed. They do not map to any Stella edition, tier, trial or feature lock. Every feature in §4 marked `v1` or `v1-EXT` is in the first launch for all customers.

### 2.1 Official plan structure (S2, S11)

| Plan | Desktop price (S11) | Official plan contents (S2) |
|------|---------------------|------------------------------|
| Free trial | — | 7 days, "All Features are Unlocked". S1 says 15 days — **S2 is newer; treat 7 days as current.** |
| **Silver** | Not readable on official pages | 3 firms/businesses · Update bulk items · Balance sheet · GSTR reports · Invoice & bill creation · Custom templates · Expense tracking |
| **Gold** | ₹4,099/year | Everything in Silver + 5 firms · **Multi-device sync** · **E-way bill / E-invoice** (S11: "Unlimited") · Low-stock alerts · WhatsApp integration · Bill-wise profit/loss reports · Item custom fields · TCS/TDS on invoices |
| Retail Pro (out of brief) | ₹8,999/year | Everything in Gold + Party management · Comprehensive reports · Import/export data (Tally) · Accountant access · Marketing tools · Online store · Priority support |

Mobile Gold is ₹799/year and Mobile Retail Pro ₹2,099/year (S11). Paid plans offer 3-year terms (S2).

### 2.2 What S2 does *not* say

S2 lists plan "highlights", not an exhaustive entitlement list. Core features documented elsewhere (parties, inventory, payments, cash & bank, most reports, printing, backup) are not assigned to a plan anywhere we could read. **Assumption:** these are base features present in Silver. This must be confirmed against the live pricing page (S12) in a browser, or a trial install.

### 2.3 Conflicts between official and third-party sources

| Feature | S2 (official, Sep 2026) | T1 (third party, Jun 2026) | Decision for this matrix |
|---------|------------------------|----------------------------|--------------------------|
| Multi-device sync | Gold | Silver ("cross-device data sync") | Gold (official, newer) |
| E-way bill | Gold (unlimited) | Silver: 10/month; Gold: unlimited | Gold unlimited; Silver may have a quota — **unknown** |
| Bill-wise P&L | Gold | Silver | Gold |
| Tally export | Retail Pro | Silver | Retail Pro (official); low cost for Stella anyway |
| Restore deleted transactions | not listed | Gold | Gold (unconfirmed) |
| Party-wise P&L, profit check on invoice, TCS on invoices | TCS/TDS in Gold | Gold | Gold |
| Companies/firms | Silver 3, Gold 5 | Silver 3, Gold unlimited companies / 5 firms | Silver 3, Gold 5 |

Plan contents changed during 2026. **For Stella these conflicts no longer matter for scope:** with one edition, every feature is in, whichever Vyapar plan it belongs to. The matrix's job is only to make sure no documented capability is silently omitted.

---

## 3. Platform and connectivity findings

| Topic | Finding | Source |
|-------|---------|--------|
| Desktop OS | Windows 7, 8, 10, 11; Mac version exists. | S2 |
| Mac connectivity | Mac version described as for users who "prefer working online with real-time data sync". Strongly suggests the Mac build is more cloud-dependent than Windows. **Unverified** (S13 404). | S2 |
| Windows offline | "Works offline without an internet connection." | S2 |
| Offline billing | Create invoices, auto tax calc, save locally, print, PDF, POS with barcode and thermal print all work offline. | S5 |
| Online needed | E-invoice, e-way bill, initial login ("so business data downloads"), user management, cloud sync. | S5, S11 |
| Install/login | "Log in with a phone number, then add your business." Login is online/OTP-based. | S2, S10 |
| Offline workflow | Guide tells users to **turn sync off** before billing offline and re-enable it later. No conflict-resolution behaviour is documented. | S5 |
| Multi-device | Owner adds users by phone number + role; second device logs in with OTP and sees the shared company. Roles: Salesman, Biller, Accountant, Stock Keeper, Secondary Admin. Internet requirement, conflict handling and device limits **not documented**. | S10 |
| Licence/device | Licence is tied to a device ID; changing device may require "Already have a license?" → change device. | S8 |
| Cloud/web access | "Still in process of launching this service." | S8 |
| Year close | Closing a financial year creates a backup; prior-year data is viewed by restoring it. | S8 |

**Implication for Stella:** Vyapar's offline story depends on the cloud for login and multi-device. Stella's brief (local login, no cloud dependency) is *stricter* than the reference — that is a deliberate product difference, not a gap.

---

## 4. Feature matrix

**Legend**
- **Plan:** *Vyapar's* plan, for traceability only — `Base` = documented, no plan stated (assumed Silver+) · `S` = Silver · `G` = Gold only · `RP` = Retail Pro (outside brief) · `?` = conflicting/unknown. Has no effect on Stella availability.
- **Conn.:** `OFF` = fully offline · `ON` = needs internet (no third party) · `EXT` = needs an external service, credentials or partner
- **Stella:** `v1` = in the first launch, works offline · `v1-EXT` = built into the first launch, but only works once the business connects its own provider account (GSP, WhatsApp BSP, SMS gateway, payment gateway) · `**Decide**` = needs a server or a separate app — your decision (§7) · `No` = not planned (reason given)
- **Evidence:** source IDs; *t/o* = title only

### 4.1 Business / company

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Business profile (name, address, GSTIN, logo, contacts) | Base | OFF | v1 | S1, S2 | |
| Multiple firms | S=3, G=5 | OFF | v1 | S2 | Strict per-business data isolation. **No cap on number of businesses in Stella.** |
| Company switching | Base | OFF | v1 | S1 | |
| Shared parties/inventory across firms | ? | OFF | v1 | S1 | S1 says multi-firm shares parties and inventory. Conflicts with "isolated data" — needs a product decision (§7, Q3). |
| Financial year & year closing | Base | OFF | v1 | S8, S9 | Stella: close year by locking periods + carry forward balances. **Do not** copy Vyapar's "restore backup to view last year" — keep all years queryable. |
| Language, currency, decimals, date format | Base | OFF | v1 (English + Hindi; others via translation files) | S1 | |
| Feature toggles (estimates, orders, challans, other income…) | Base | OFF | v1 | S1 | |
| Custom fields on business (e.g. FSSAI, drug licence) | Base | OFF | v1 | S2, S9 t/o | |

### 4.2 Parties

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Customers & suppliers, GSTIN, state, addresses | Base | OFF | v1 | S1 | GSTIN checksum validated offline. GSTIN *lookup* would be EXT. |
| Shipping addresses | Base | OFF | v1 | S1, S9 t/o | |
| Party groups | Base | OFF | v1 | S1 | |
| Opening balance | Base | OFF | v1 | S1 | Posted as an opening-balance journal, not a field. |
| Credit limit | ? (T1: S) | OFF | v1 | S9 t/o, T1 | Warn/block on invoice. |
| Credit period / due dates | Base | OFF | v1 | S1 | |
| Party statement & outstanding | Base | OFF | v1 | S1 | |
| Additional party fields on PDFs | Base | OFF | v1 | S1 | |
| Import parties from Excel | Base | OFF | v1 | S1, S2 | CSV + XLSX. |
| "Link for parties to add themselves" | Base | EXT | v1-EXT | S1 | Requires hosted form. |
| Party-wise pricing | Base | OFF | v1 | S1 | |
| Party management (advanced) | RP | — | — | S2 | Outside brief; undefined in source. |

### 4.3 Items & inventory

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Products & services, categories | Base | OFF | v1 | S1 | |
| Units, base/secondary unit with conversion | Base | OFF | v1 | S1, S9 t/o | GST UQC mapping required for returns. |
| HSN/SAC, item tax rate, additional cess | Base | OFF | v1 | S1, S7 | |
| Sale/purchase price, MRP, tax-inclusive flag | Base | OFF | v1 | S1 | |
| Multiple price lists per item | ? (T1: S) | OFF | v1 | T1 | Retail/wholesale prices. |
| Opening stock, stock adjustment | Base | OFF | v1 | S1 | Ledger-based. |
| Stock tracking toggle per item | Base | OFF | v1 | S1 | |
| Batch, serial, MFG/expiry | Base | OFF | v1 | S1 | |
| Expiry alerts (30 days) | Base | OFF | v1 | S1, S9 t/o | |
| Low-stock alert / reorder point | **G** | OFF | v1 | S2 | Gold in Vyapar; cheap and valuable for Stella. |
| Stock transfer (godown/warehouse) | ? | OFF | v1 | S9 t/o | Multi-godown not on S2 list. |
| Bulk item update | S | OFF | v1 | S2 | |
| Import/export items (Excel/PDF), import batches | Base | OFF | v1 | S1, S9 t/o | |
| Barcode generation & label printing | ? (T1: S) | OFF | v1 | S1, S9 t/o | Code128/EAN-13 rendered locally. |
| Barcode scanning (USB/Bluetooth HID) | Base | OFF | v1 | S2 | HID scanners act as keyboards — no driver work. |
| Item images | Base | OFF | v1 | S1 | Stored as files beside DB, referenced by hash. |
| Item custom fields | **G** | OFF | v1 | S2 | |
| Dump stock / high-low performers | Base | OFF | v1 | S2 | Reports over movement ledger. |
| Weighing scale input | — | — | No | S8 says "not available" | |
| Manufacturing / BOM | — | — | No | S8 "still in development" | |

### 4.4 Sales

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| GST tax invoice, non-GST invoice / bill of supply | Base | OFF | v1 | S1, S2 | |
| Cash and credit sale | Base | OFF | v1 | S1 | |
| Estimate / quotation / proforma → convert to invoice | Base | OFF | v1 | S1, S8 | No stock effect until converted (S8). |
| Sale order → invoice, partial fulfilment | Base | OFF | v1 | S1, S9 t/o | |
| Delivery challan → invoice | Base | OFF | v1 | S1 | |
| Job work challan | Base | OFF | v1 | S9 t/o | |
| Sale return / credit note | Base | OFF | v1 | S1 | |
| Payment-in, bill-wise allocation, partial payments | Base | OFF | v1 | S1 | |
| Split payments across modes | Base | OFF | v1 | S2 | |
| Item-wise and invoice-level discount | Base | OFF | v1 | S1, S9 t/o | |
| Free quantity | Base | OFF | v1 | S1 | |
| Additional charges (freight, packing) | Base | OFF | v1 | S1, S8 | GST on charges must be configurable. |
| Round-off | Base | OFF | v1 | S1 | |
| Numbering with prefixes, series | Base | OFF | v1 | S1, S9 t/o | Per-device series for future multi-counter. |
| Transaction time on invoice | Base | OFF | v1 | S1 | |
| Transport details | Base | OFF | v1 | S1, S9 t/o | Feeds e-way bill Part B. |
| Show profit while invoicing | ? (T1: G) | OFF | v1 | S1, T1 | Permission-gated. |
| Repeating/recurring invoices | ? | OFF | v1 | S9 t/o | Generated on app open, never silently in background. |
| Multi-currency invoices | ? | OFF | v1 | S9 t/o | Exchange rates entered manually (live rates = EXT). |
| TCS / TDS on invoices | **G** | OFF | v1 | S2, S9 t/o | |
| POS / quick-sale screen, keyboard shortcuts | Base | OFF | v1 | S2, S5 | |
| Multiple bills open at once | Base | OFF | v1 | S2 | Tabs/drafts. |
| Loyalty points | ? | OFF | v1 | S2, S9 t/o | |
| Cancelled invoices / duplicate copy | Base | OFF | v1 | brief | Cancel = reversing entries; number retained. |

### 4.5 Purchases

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Purchase bill, payment-out | Base | OFF | v1 | S1 | |
| Purchase order → bill | Base | OFF | v1 | S1 | |
| Purchase return / debit note | Base | OFF | v1 | S1, S9 t/o | |
| Reverse charge on purchases | Base | OFF | v1 | S1, S9 t/o | |
| Expenses with input tax credit | ? (T1: S) | OFF | v1 | T1 | |
| OCR bill scanning | ? | OFF\* | v1 | S2 | \*Can be offline (Tesseract), but quality on Indian bills is a risk. |

### 4.6 Expenses & other income

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Expense categories & entries, with/without GST | S | OFF | v1 | S1, S2 | |
| Other income with categories | Base | OFF | v1 | S1, S9 t/o | |
| Fixed assets | ? (T1: S) | OFF | v1 | S9 t/o, T1 | Depreciation needs design. |

### 4.7 Cash, bank & accounting

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Cash in hand | Base | OFF | v1 | S1 | |
| Bank accounts & e-wallets (no credentials) | Base | OFF | v1 | S1, S6 | Fields per S6: display name, opening balance, as-of date, account no., IFSC, bank, holder. |
| Deposit / withdrawal / transfers | Base | OFF | v1 | S1 | |
| Cheque tracking (open → deposited/cleared/bounced) | Base | OFF | v1 | S1, S2 | |
| Loan accounts, EMI, loan statement | Base | OFF | v1 | S1 | |
| Journal entry | Base | OFF | v1 | S9 t/o | Stella has a real double-entry ledger underneath everything. |
| Trial balance | Base | OFF | v1 | S9 t/o | |
| Balance sheet | S | OFF | v1 | S1, S2 | |
| Profit & loss, cash flow, day book | Base | OFF | v1 | S1 | |
| Receivables / payables, ageing | Base | OFF | v1 | S1, S9 t/o | |
| Bank statement import & reconciliation | — | OFF | v1 | brief only | **Not documented by Vyapar.** Stella addition (CSV/XLSX import; no bank login). |
| Bad debt write-off | Base | OFF | v1 | S8 | Vyapar uses the discount field; Stella should post to a Bad Debts account. |
| Audit trail | Base (trial list) | OFF | v1 | S2, S9 t/o | |
| Restore deleted transactions | ? (T1: G) | OFF | v1 | T1 | Soft delete + recycle bin. |
| Tally export | RP (S2) / S (T1) | OFF | v1 | S1, S2, S9 t/o | Tally XML. |
| Tally import | RP | OFF | v1 | S8, S9 t/o | Higher risk; Tally data varies. |

### 4.8 GST & compliance

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| GST on/off, regular & composition scheme | Base | OFF | v1 | S1, S7 | |
| CGST/SGST vs IGST by place of supply | Base | OFF | v1 | S7 | Add UTGST for UT intra-state (not mentioned by Vyapar; legally required). |
| Cess | Base | OFF | v1 | S1 | Ad valorem, specific and compound cess. |
| Reverse charge | Base | OFF | v1 | S9 t/o | |
| Tax groups / tax list | Base | OFF | v1 | S1 | Rates effective-dated. |
| GSTR-1 report + JSON | S | OFF | v1 | S1, S7, S9 t/o | Generated file, uploaded by user to GST portal. **Not filing.** |
| GSTR-3B report + JSON | S | OFF | v1 | S1, S7 | |
| GSTR-2 / 2B reconciliation | S? | OFF | v1 | S1 | User imports 2B JSON downloaded from portal. |
| GSTR-4, GSTR-9, GSTR-9A | S | OFF | v1 | S1, S7 | Annual returns need a full year of reliable data first. |
| HSN-wise summary | Base | OFF | v1 | S1 | |
| E-invoice (IRN + signed QR via IRP) | **G** | **EXT** | v1-EXT | S2, S11 | Needs a GSP/ASP partner contract and the business's own API credentials. Applies to turnover > ₹5 cr. v1 also generates the schema-valid JSON for manual upload on the IRP portal (OFF). |
| E-way bill | **G** | **EXT** | v1 (JSON export) + v1-EXT (API) | S2, S11 | Same: JSON export works offline; API needs provider. v1 offers JSON export for the NIC portal's bulk upload. |
| Filing returns from the app | — | — | **No** | S7 | Vyapar does not file either; it exports JSON. |

### 4.9 Printing & sharing

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| A4/A5 templates, themes, colours | S ("custom templates") | OFF | v1 (A4/A5 + thermal templates) | S1, S2 | Vyapar: 15 regular + 5 thermal themes (S2). |
| Thermal 2"/3"/4" | Base | OFF | v1 | S1, S2 | See §6 technical challenge on raw ESC/POS. |
| Logo, signature, T&C, bank details, UPI QR | Base | OFF | v1 | S1, S6 | Static UPI QR (`upi://pay?...`) is generated offline. |
| PDF save, print preview | Base | OFF | v1 | S5 | |
| Bulk print | Base | OFF | v1 | S9 t/o | |
| Share as PDF/image | Base | OFF | v1 | S1 | Save file; OS share sheet on macOS. |
| WhatsApp share (opens WhatsApp with file/text) | Base | ON | v1 (hand-off to WhatsApp) | S1 | Uses `wa.me`/desktop app — user sends, Stella does not. |
| WhatsApp integration (automated sends, reminders, greetings) | **G** | EXT | v1-EXT | S2 | Requires WhatsApp Business API provider. |
| Email | Base | ON | v1 | S1 | Via user's mail client (mailto + attachment) first; SMTP later. |
| Transaction SMS | Base | EXT | v1-EXT | S1 | Needs SMS gateway + DLT registration in India. |
| Automatic payment reminders | Base | OFF (in-app) / EXT (send) | v1 (in-app) + v1-EXT (send) | S1, S9 t/o | |

### 4.10 Payments

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Record payment modes: cash, cheque, UPI, card, bank transfer | Base | OFF | v1 | S1, S2 | Recording only — no money movement. UPI reference stored as text. |
| Offline UPI QR on invoice | Base | OFF | v1 | S6 | |
| Accept payments online (payment links) | Base? | EXT | v1-EXT | S6 | Razorpay account required; auto-reconciliation only with this. Confirm via signed webhook to a server, never client-side. |
| PhonePe QR linking | ? | EXT | v1-EXT | S9 t/o | |

### 4.11 Users, security, devices

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Users with roles | Base | ON (Vyapar) / OFF (Stella) | v1 | S1, S10 | Vyapar roles: Salesman, Biller, Accountant, Stock Keeper, Secondary Admin. Stella: Owner, Admin, Accountant, Manager, Salesperson + custom. |
| Accountant access | RP | — | v1 (as a role) | S2 | |
| Passcode / fingerprint app lock; lock on edit/delete | Base | OFF | v1 (PIN, Touch ID, Windows Hello) | S1 | |
| Activity tracking per user | Base | OFF | v1 | S1 | Part of audit log. |
| Multi-device sync | **G** | ON | **Decide** | S2, S10 | Needs a sync server. Desktop data model is sync-ready from day one (UUIDv7 IDs, outbox, per-device numbering). |
| Mobile ↔ desktop | G | ON | **Decide** | S1, S2 | |

### 4.12 Backup & utilities

| Feature | Plan | Conn. | Stella | Evidence | Notes |
|---------|------|-------|--------|----------|-------|
| Manual backup to local drive | Base | OFF | v1 | S1, S2 | |
| Auto backup | Base | OFF (local) | v1 | S9 t/o | |
| Google Drive backup | Base | EXT | v1 | S1 | OAuth; encrypted before upload. |
| Restore from backup | Base | OFF | v1 | S1, S9 t/o | Six-step safe restore (see recommendations). |
| Verify data | Base | OFF | v1 | S1 | `PRAGMA integrity_check` + ledger balance checks. |
| Calculator, message status | Base | OFF | No | S1 | Low value. |

### 4.13 Outside the brief (Retail Pro / marketing)

| Feature | Plan | Conn. | Stella | Notes |
|---------|------|-------|--------|-------|
| Online store / catalogue + orders | RP | EXT | **Decide** | Needs hosting; good fit for WordPress later. |
| Smart Ads / marketing tools | RP | EXT | No | |
| Refer & earn | — | EXT | No | |
| Remote support | — | EXT | No | Use existing tools. |

---

## 5. Features requiring additional integrations

| Integration | Needed for | Who provides | Credentials / prerequisites | Notes |
|-------------|-----------|--------------|------------------------------|-------|
| GSP/ASP for IRP | E-invoice | Licensed GSP (e.g. via NIC-empanelled provider) | Commercial contract; business's GSTIN API user; 2FA on portal since 1 Apr 2025 (S11) | 24-hour cancellation window; 30-day reporting limit for ≥ ₹10 cr turnover (S11). |
| E-way bill API | E-way bill | NIC / GSP | Same as above | |
| WhatsApp Business API | Automated messages | Meta BSP | Business verification, template approval, per-message fees | |
| SMS gateway | Transaction SMS | Indian SMS provider | TRAI DLT entity + template registration | |
| Payment gateway | Payment links, auto-reconcile | Razorpay (S6) or similar | Merchant KYC; webhook endpoint on a server | Needs the cloud backend. |
| Google Drive | Cloud backup | Google | OAuth client, app verification for Drive scopes | |
| Cloud backend | Sync, licence server, remote backup | Vendor (planned WordPress/Pantheon) | — | See recommendations §Future backend caveat. |
| Account Aggregator | Live bank data (future) | RBI-licensed AA + FIU registration | Regulated; not in v1 | Never scrape bank logins. |

---

## 6. Reference repository review (R1)

**Repo:** IamRamgarhia/Free-GST-Billing-Software · HEAD `2547d51` (7 Nov 2026) · v1.10.84 · MIT licence (© 2026 DiceCodes).

**Stack:** React 19 + Vite PWA frontend; Express 5 local server (`server.js`, 2,678 lines, 77 routes); data as JSON files in `data/`; jsPDF + html2canvas for PDFs; tesseract.js for OCR.

**Worth learning from**
- Broad GST coverage with test scripts: tax, discount modes, GSTR-1 JSON, e-invoice JSON, Tally XML, HSN rates, LUT/TDS, cash book (`scripts/*-test.mjs`).
- UTGST handling for intra-UT supply; blocks invoicing when the business state is missing instead of defaulting.
- Atomic file writes (temp file + rename), 30-day daily snapshots, trash bin, restore that snapshots live data first and rolls back on error.
- Shapes of GSTR-1 / 3B / e-invoice / e-way bill JSON — useful as cross-check fixtures against the official schemas.

**Not to copy**
- **Money as floats** (`Math.round(x * 100) / 100` throughout `src/utils.js`). Stella uses integer paise.
- **No database / no transactions** — JSON files cannot guarantee atomic multi-record updates (invoice + stock + payment).
- **Stock is a mutable number** restored on invoice delete, not a movement ledger.
- **No accounting ledger** — no double entry.
- **No authentication** on the local server; README warns it must not be exposed on a LAN.
- **No encryption at rest.** Unsigned Windows launcher.
- Monolithic files (`utils.js` 2,509 lines, large components).

**Licence position:** MIT permits reuse with the copyright notice retained. Direct dependencies seen (jspdf MIT, html2canvas MIT, pdf-lib MIT, qrcode MIT, dompurify MPL-2.0/Apache-2.0, tesseract.js Apache-2.0, fflate MIT). **Recommendation: do not reuse code.** The stack (JS/floats/JSON) does not fit Stella's Rust/SQLite/integer-money design; use the repo's test cases and JSON shapes only as independent cross-check fixtures, re-derived from official GSTN/NIC schemas.

---

## 7. Open questions (need your decision)

1. **Plan confirmation** — *downgraded.* Checking vyaparapp.in/pricing in a browser is still useful to spot any feature we have missed entirely, but plan assignments no longer affect Stella's scope.
2. ~~**Tiering in Stella.**~~ **Resolved 14 Nov 2026:** one complete edition; no tiers, trial or feature gating. Licence = device activation + validity only.
3. **Multi-firm data sharing.** Vyapar shares parties/inventory across firms (S1). Your brief requires isolated data. Recommendation: isolated by default; optional "copy party/item to another firm".
4. **Windows 7/8.** Vyapar supports them (S2). Tauri 2 requires Windows 10+ (WebView2) and macOS 10.15+. Is dropping Windows 7/8 acceptable? (Recommendation: yes — they are out of Microsoft support.)
5. **E-invoice/e-way bill.** Do you have, or plan to sign, a GSP partner? The API connection is built into v1, but each business needs credentials through a GSP. Without one, users export JSON and upload it manually.
6. **Retail Pro features** (Tally import/export, accountant access): both are now in v1. Online store is in Q9.
7. ~~**Expired licence behaviour.**~~ **Resolved 14 Nov 2026:** licences never expire. Activation is a one-time vendor password entered during installation.
8. ~~**Release phasing.**~~ **Resolved 14 Nov 2026:** every feature ships in the first launch; there is no R2.
9. **Multi-device sync, mobile app, online store.** These need a hosted server (and, for mobile, separate Android/iOS apps). Are they part of the first launch, or does the first launch mean the complete desktop product with these following later?
