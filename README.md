<div align="center">

<img src="assets/stella-lockup.png" alt="Stella" width="300">

### GST billing, inventory and accounting for Indian businesses — on your own computer.

Works fully offline · Data encrypted on your PC · Built for Indian GST

Made by **Prem Kumar** · [Portfolio](https://portifolio-delta-three-90.vercel.app/) · [Email](mailto:premthadi25@gmail.com)

[![Build](https://github.com/Premkumar0000/Stella-windows/actions/workflows/build.yml/badge.svg)](https://github.com/Premkumar0000/Stella-windows/actions/workflows/build.yml)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%7C%2011-064734)
![macOS 11+](https://img.shields.io/badge/macOS-11%2B-064734)
![Offline](https://img.shields.io/badge/internet-not%20required-E0FFC2?labelColor=064734)
[![MIT licence](https://img.shields.io/badge/licence-MIT-064734)](LICENSE)
[![Portfolio](https://img.shields.io/badge/portfolio-Prem%20Kumar-064734)](https://portifolio-delta-three-90.vercel.app/)
[![GitHub stars](https://img.shields.io/github/stars/Premkumar0000/Stella-windows?style=social)](https://github.com/Premkumar0000/Stella-windows/stargazers)

[Features](#features) · [Screenshots](#screenshots) · [Install](#install-stella) · [Getting started](#getting-started) · [How it works](#how-it-works) · [Security](#your-data-and-security) · [FAQ](#faq) · [Contact](#contact)

**⭐ If Stella is useful to you, please give it a star — it helps other businesses find it.**<br>
**☕ Saving you time and money? [Buy me a coffee](#support-stella) — it keeps Stella growing.**

<br>

<img src="docs/screenshots/dashboard.png" alt="Stella dashboard" width="900">

</div>

---

## Why Stella

| | |
|---|---|
| **Free and open source** | Every feature, free, under the MIT licence. No plans, no trials, no locked features. |
| **No subscription** | Nothing to renew, nothing expires. Read, change and improve the code yourself. |
| **No internet needed** | Billing, stock, GST and reports all work offline. Your data never leaves your computer. |
| **Encrypted by default** | The business database is encrypted on disk; the key is kept in Windows Credential Manager / macOS Keychain. |
| **Correct numbers** | Money is calculated in exact paise, never rounded floating point. Every transaction is posted to a double-entry ledger, so the balance sheet always balances. |
| **Made for India** | GSTIN validation, CGST / SGST / UTGST / IGST, HSN/SAC, place of supply, GSTR-1 and GSTR-3B, amounts in Indian words and lakh/crore formatting. |

## Features

<table>
<tr>
<td width="50%" valign="top">

### 🧾 Billing
- Sale invoices with GST worked out automatically (intra-state CGST + SGST, inter-state IGST)
- Estimates, sale orders, delivery challans, credit notes (sale returns)
- Convert estimate → order → invoice in one click
- Discount per item or on the whole bill, freight and packing charges
- Cash, UPI, bank and cheque payments; part payments and balances
- Payment reminders for overdue invoices on the dashboard
- Share by WhatsApp or email with a prepared message

</td>
<td width="50%" valign="top">

### 🛒 Purchases & expenses
- Purchase bills, purchase orders, debit notes (purchase returns)
- Supplier bill numbers and payments out
- Expenses and other income with categories
- GST input tax credit captured from bills and expenses

</td>
</tr>
<tr>
<td valign="top">

### 📦 Inventory
- Products and services with HSN/SAC, units, MRP and GST rate
- Live stock with every movement, low-stock alerts
- Godowns (warehouses) and stock transfers
- Batch and expiry tracking (medicines, food, cosmetics)
- Barcode field for scanners and Code 128 barcode labels
- Import items and parties from CSV templates

</td>
<td valign="top">

### 🏛️ GST
- GSTR-1 sections: B2B, B2C large, B2C small, credit/debit notes, HSN summary, documents
- GSTR-3B summary
- Export GSTR-1 JSON for the GST offline tool
- Print, save as PDF or export CSV for your accountant

</td>
</tr>
<tr>
<td valign="top">

### 🏦 Cash, bank & accounts
- Cash in hand and multiple bank accounts with UPI details
- Bank transfers, journal entries and chart of accounts
- Cheque tracking (clear / bounce — a bounce reopens the invoice)
- Loans with EMI and interest

</td>
<td valign="top">

### 📊 Reports
- **Transactions:** sale report, purchase report, day book, credit and debit notes
- **Parties:** party statement, all parties receivable / payable
- **Stock:** stock summary, low stock, godown-wise stock, expiring stock, item-wise sales and purchases
- **Accounts:** profit & loss, balance sheet, trial balance, cash flow, cash book / bank book
- **Expenses & income** reports
- Every report prints, saves as PDF and exports to CSV

</td>
</tr>
<tr>
<td valign="top">

### 🖨️ Printing
- A4, A5, thermal 3-inch (80 mm) and 2-inch (58 mm) layouts
- Business logo, bank details and UPI QR code on the invoice
- Colour themes for the invoice
- Wide reports print in landscape automatically

</td>
<td valign="top">

### 👥 Business & team
- Several businesses in one app, each with its own books and financial year
- Users with roles: Administrator, Manager, Accountant, Salesperson
- Quick PIN unlock and automatic lock when idle
- Encrypted backups with your own backup password, and safe restore

</td>
</tr>
</table>

## Screenshots

<table>
<tr>
<td width="50%"><img src="docs/screenshots/new-invoice.png" alt="Creating a sale invoice"><br><sub><b>New sale invoice</b> — search customers and items, GST is calculated as you type</sub></td>
<td width="50%"><img src="docs/screenshots/invoice.png" alt="Tax invoice"><br><sub><b>Tax invoice</b> — receive payment, return, share on WhatsApp, save PDF or print</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/sales.png" alt="Sales list"><br><sub><b>Sales</b> — invoices, estimates, orders, challans, credit notes and payments in one place</sub></td>
<td><img src="docs/screenshots/items.png" alt="Items and stock"><br><sub><b>Items</b> — prices, live stock and low-stock alerts</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/gst.png" alt="GST returns"><br><sub><b>GST</b> — GSTR-1 and GSTR-3B figures, ready to export</sub></td>
<td><img src="docs/screenshots/reports.png" alt="Reports"><br><sub><b>Reports</b> — 20 reports, from profit & loss to expiring stock</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/parties.png" alt="Parties"><br><sub><b>Parties</b> — customers and suppliers with balances and statements</sub></td>
<td><img src="docs/screenshots/cash-bank.png" alt="Cash and bank"><br><sub><b>Cash & Bank</b> — accounts, transfers, cheques and loans</sub></td>
</tr>
<tr>
<td><img src="docs/screenshots/expenses.png" alt="Expenses"><br><sub><b>Expenses</b> — with categories and GST input credit</sub></td>
<td><img src="docs/screenshots/settings.png" alt="Settings"><br><sub><b>Settings</b> — business, invoice and printing, users and roles, backups</sub></td>
</tr>
</table>

<sub>Screenshots use an invented sample business.</sub>

## Install Stella

### What you need

| | Windows | macOS |
|---|---|---|
| System | Windows 10 or 11 (64-bit) | macOS 11 Big Sur or later (Apple Silicon or Intel) |
| Disk space | About 500 MB free | About 100 MB free |
| Internet | Not needed — the installer includes everything | Not needed |

### Get the installer

Every push to `main` builds the Windows installer automatically:

1. Open the latest successful run under [Actions](https://github.com/Premkumar0000/Stella-windows/actions) (a free GitHub sign-in is needed to download).
2. Scroll to **Artifacts** and download **Stella-Windows-installer**.
3. Unzip it to get `Stella_x.y.z_x64-setup.exe`. Copy it to a pen drive to install on a computer without internet.

You can also [build it yourself](#for-developers). Need help installing it at your shop? Email **[premthadi25@gmail.com](mailto:premthadi25@gmail.com?subject=Stella%20installation)**.

### Install on Windows

1. Copy `Stella_x.y.z_x64-setup.exe` to the computer (or run it straight from the pen drive).
2. Double-click it. If Windows shows **"Windows protected your PC"**, click **More info → Run anyway**.
3. Follow the installer. Stella installs for the current Windows user — no administrator password needed.
4. Open **Stella** from the Start menu or the desktop shortcut.

### Install on macOS

1. Open `Stella_x.y.z_universal.dmg` and drag **Stella** into **Applications**.
2. The first time, right-click **Stella** in Applications and choose **Open**, then **Open** again.

### Update to a new version

Your data is kept separately from the program, so updating never touches it.

1. In Stella, go to **Settings → Backup & data** and take a backup (a good habit before any update).
2. Close Stella.
3. Run the new installer **over** the old version, signed in to the same Windows user. Do not uninstall first.
4. Open Stella. It upgrades your data automatically and keeps a safety copy of it from before the upgrade.

Full details: [docs/UPGRADING.md](docs/UPGRADING.md).

## Getting started

```mermaid
flowchart LR
    A([Install Stella]) --> B[Create owner account<br/>username + password]
    B --> C[Add your business<br/>name · GSTIN · state · address]
    C --> D[Add parties<br/>customers & suppliers]
    D --> E[Add items<br/>price · GST rate · opening stock]
    E --> F([Make your first invoice])
```

1. **Create the owner account.** Choose a username and a strong password. This account can do everything, including adding staff users later.
2. **Add your business.** Enter the business name, GST registration type, GSTIN, state and address. Stella checks the GSTIN and uses your state to decide CGST + SGST or IGST on every invoice.
3. **Add parties.** Customers and suppliers with phone, GSTIN, state and opening balance — or import them from a CSV file (**Parties → Import CSV**).
4. **Add items.** Name, HSN, unit, sale and purchase price, GST rate and opening stock — or import from CSV (**Items → Import CSV**).
5. **Set up printing.** In **Settings → Invoice & printing**, choose A4, A5 or thermal paper, add your logo, bank details and UPI ID (printed as a QR code).
6. **Create an invoice.** Click **New sale** on the dashboard (or <kbd>Alt</kbd> + <kbd>S</kbd> on the Sales page), pick the customer, add items and save with <kbd>Ctrl</kbd> + <kbd>S</kbd> (<kbd>⌘</kbd> + <kbd>S</kbd> on Mac).

### Everyday tasks

| I want to… | Go to |
|---|---|
| Bill a customer | **Sales → New sale invoice** (<kbd>Alt</kbd> + <kbd>S</kbd>) |
| Record money received | Open the invoice → **Receive payment** |
| Take back goods | Open the invoice → **Sale return** |
| Send a payment reminder | Open an unpaid invoice → **WhatsApp reminder** or **Email** |
| Enter a supplier's bill | **Purchases → New purchase bill** (<kbd>Alt</kbd> + <kbd>P</kbd>) |
| Record rent, electricity, salary | **Expenses → Add expense** |
| Check stock | **Items** (use **Low stock** to see what to reorder) |
| Move stock between godowns | **Items** → select the item → **Transfer** |
| Deposit cash / move money between accounts | **Cash & Bank → Transfer money** |
| Prepare GST returns | **GST → GSTR-1 / GSTR-3B** → Export |
| See profit | **Reports → Accounts → Profit & loss** |
| Add a staff member | **Settings → Users & roles** |
| Back up | **Settings → Backup & data** |

## How it works

### Sales flow

```mermaid
flowchart LR
    Q[Estimate] -->|convert| O[Sale order]
    O -->|convert| DC[Delivery challan]
    O -->|convert| INV[Sale invoice]
    Q -->|convert| INV
    INV -->|stock out · ledger posted| P{Payment}
    P -->|cash / UPI / bank / cheque| PAID([Paid])
    P -->|part payment| DUE([Balance due → reminder])
    INV -->|goods returned| CN[Credit note]
```

### Purchase flow

```mermaid
flowchart LR
    PO[Purchase order] -->|convert| PB[Purchase bill]
    PB -->|stock in · input GST| PAY{Payment out}
    PAY --> SETTLED([Settled])
    PB -->|goods returned| DN[Debit note]
```

### From transactions to reports

```mermaid
flowchart LR
    T[Invoices · bills · payments<br/>expenses · journals] --> L[(Double-entry ledger)]
    T --> S[(Stock movements)]
    L --> R1[Profit & loss · Balance sheet<br/>Trial balance · Cash flow]
    S --> R2[Stock summary · Low stock<br/>Godown-wise · Expiring]
    T --> G[GSTR-1 · GSTR-3B<br/>JSON export]
```

Saved invoices, bills, payments and stock movements cannot be edited or deleted silently. Mistakes are corrected with a cancellation or a return, which keeps your books and GST history consistent — exactly what an auditor expects.

## Your data and security

```mermaid
flowchart LR
    U[You] -->|password or PIN| APP[Stella]
    APP -->|encrypted read / write| DB[(Business database<br/>encrypted file)]
    KEY[Encryption key<br/>Windows Credential Manager<br/>macOS Keychain] --> APP
    APP -->|backup password| BK[(Encrypted backup<br/>pen drive / external disk)]
```

- **Stays on your computer.** Stella has no cloud account and sends no data anywhere. WhatsApp and email open your own apps with a message for you to review.
- **Encrypted at rest.** The database is encrypted with a 256-bit key that is stored in the operating system's secure key store, not next to the file.
- **Strong sign-in.** Passwords and PINs are stored as Argon2id hashes. Repeated wrong attempts are slowed down, and Stella locks itself when left idle.
- **Roles and permissions.** Give staff only what they need — a salesperson can bill without seeing profit or deleting anything.
- **Tamper-evident history.** Every important action is written to a hash-chained audit log, and **Verify data** checks that the books are intact.
- **Backups you control.** Backups are encrypted with a password you choose; restore checks the file first and keeps your current data aside until it succeeds.

Where the data lives:

| Windows | macOS |
|---|---|
| `%APPDATA%\in.stella.desktop\` | `~/Library/Application Support/in.stella.desktop/` |

## FAQ

<details>
<summary><b>Do I need the internet to use Stella?</b></summary>

No. Installing, billing, printing, GST and reports all work offline. Internet is only used if you choose to send something on WhatsApp or by email.
</details>

<details>
<summary><b>Is Stella really free?</b></summary>

Yes. Stella is open source under the MIT licence: free to use in your business, with every feature included and nothing that expires. If it helps you, a ⭐ star or a coffee is always appreciated.
</details>

<details>
<summary><b>Can I file GST directly from Stella?</b></summary>

Stella prepares GSTR-1 and GSTR-3B figures and exports the GSTR-1 JSON file. Filing itself is done on the GST portal (or through the GST offline tool) by you or your accountant.
</details>

<details>
<summary><b>Which printers work?</b></summary>

Any printer installed in Windows or macOS — regular A4/A5 printers and 3-inch (80 mm) or 2-inch (58 mm) thermal receipt printers.
</details>

<details>
<summary><b>Will I lose my data when I update Stella?</b></summary>

No. Data is stored outside the program folder, and Stella saves a safety copy before upgrading it. See [Update to a new version](#update-to-a-new-version).
</details>

<details>
<summary><b>Can I move Stella to a new computer?</b></summary>

Yes. Take a backup on the old computer, install Stella on the new one and restore the backup with your backup password.
</details>

<details>
<summary><b>Windows says "Windows protected your PC". Is it safe?</b></summary>

This message appears for apps that are not yet code-signed. Click <b>More info → Run anyway</b>. Only install Stella from this repository's official builds or one you built yourself.
</details>

---

## For developers

<details>
<summary><b>Tech stack, project layout and build commands</b></summary>

### Stack

| Layer | Technology | Where |
|---|---|---|
| UI | SvelteKit (static SPA), Svelte 5, strict TypeScript | `src/` |
| Desktop shell | Tauri 2 | `src-tauri/` |
| Business rules | Pure Rust: money, GST, GSTIN, ledger, financial year | `crates/stella-core/` |
| Database | SQLite + SQLCipher (rusqlite), checksummed migrations | `crates/stella-db/` |
| Key storage | Windows Credential Manager / macOS Keychain | `src-tauri/src/keystore.rs` |

### Principles enforced in code

- Money is integer paise; quantities are integer thousandths; rates are basis points.
- All calculation and validation runs in Rust; the UI only displays results.
- Posted documents, journals, payments and stock movements are immutable (database triggers).
- The UI can call only Stella's own commands (listed in `src-tauri/build.rs`, granted in `src-tauri/capabilities/main.json`); no shell, file-system or HTTP access; strict CSP.
- Migrations are never edited after release — add a new one.

### Build

Prerequisites: Node 20+, Rust (rustup), and Visual Studio Build Tools + WebView2 (Windows) or Xcode Command Line Tools (macOS).

```bash
npm install
```

```bash
npm run tauri dev
```

```bash
npm run verify
```

```bash
npm run tauri build
```

The first Rust build compiles SQLCipher and OpenSSL from source and takes a few minutes.
CI (`.github/workflows/build.yml`) runs type checks, unit tests, the command-wiring check, Rust tests and a dependency audit, then builds the offline Windows installer.

### Layout

```
crates/stella-core   pure business rules + unit tests
crates/stella-db     encrypted SQLite, migrations, repositories + tests
src-tauri/           Tauri commands, state, keystore, printing, security config
src/lib/components   design-system components
src/lib/modules      one folder per business module (UI + typed command client)
docs/                architecture notes, release checks, upgrade guide, screenshots
```

</details>

## Support Stella

Stella is free and built in spare time. If it helps your business:

- ⭐ **Star this repository** — it takes one click and helps others discover Stella.
- ☕ **Buy me a coffee** — email [premthadi25@gmail.com](mailto:premthadi25@gmail.com?subject=Coffee%20for%20Stella) and I'll send the details.
- 🐞 **Report bugs and ideas** in [Issues](https://github.com/Premkumar0000/Stella-windows/issues).
- 🔧 **Contribute** — pull requests are welcome.

Thank you! 🙏

## Contact

Stella is built by **Prem Kumar**.

- 🌐 Portfolio: **[portifolio-delta-three-90.vercel.app](https://portifolio-delta-three-90.vercel.app/)**
- ✉️ Email: **[premthadi25@gmail.com](mailto:premthadi25@gmail.com)** — installation help, training or questions

## Licence

Stella is open source under the [MIT licence](LICENSE). Copyright © 2026 Prem Kumar.
You are free to use, copy, modify and share it, including in your business.
