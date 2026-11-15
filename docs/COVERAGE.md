# Stella — Feature Coverage vs Reference (Vyapar)

Updated 14 November 2026 (v0.4.0). Rows follow [FEATURE-MATRIX.md](FEATURE-MATRIX.md) §4.
**Done** = built, tested and in the app · **Partial** = works with a stated gap · **Not yet** = not built · **Needs provider** = requires an external account (GSP, WhatsApp BSP, SMS gateway, payment gateway).

## Business & company
| Feature | Status | Notes |
|---|---|---|
| Business profile, GSTIN, logo | Done | Logo printed on invoices and receipts. |
| Multiple businesses / switching | Done | Switcher in the top bar; owner can add businesses. |
| Financial year | Done | Per business; numbering per FY. Year closing: Not yet. |
| Feature toggles | Not yet | |
| Custom fields (business/items/parties) | Not yet | |

## Parties
| Feature | Status | Notes |
|---|---|---|
| Customers & suppliers, GST type, GSTIN → state | Done | |
| Opening balance, credit period & limit | Done | Credit limit shown on invoice; not enforced as a block. |
| Party statement, balances, history | Done | |
| Party groups, shipping address on invoice | Partial | Shipping address stored; groups Not yet. |
| Import/export parties | Done | CSV import with template (Excel can save CSV); reports export to CSV. |

## Items & inventory
| Feature | Status | Notes |
|---|---|---|
| Products/services, HSN/SAC, UQC units, GST, cess, MRP | Done | |
| Opening stock, adjustments, movement ledger | Done | Stock is never overwritten. |
| Low-stock alert & report | Done | |
| Barcode field, scan-to-search, label printing | Done | Code 128 labels. |
| Batch & expiry tracking, expiry report | Done | |
| Secondary units, serial numbers | Not yet | |
| Multiple godowns, stock transfer, godown report | Done | |
| Item images, categories | Partial | Categories done; images Not yet. |
| Import items | Done | CSV import with template. Bulk edit: Not yet. |

## Sales
| Feature | Status | Notes |
|---|---|---|
| GST invoice / bill of supply, cash & credit sale | Done | |
| Estimates/quotations → invoice | Done | |
| Sale orders → invoice | Done | Partial fulfilment of orders: Not yet. |
| Delivery challans → invoice | Done | |
| Sale return / credit note | Done | Against original invoice; reduces its balance. |
| Payment-in, partial payments, oldest-first allocation | Done | |
| Line discount, discount on bill, additional charges, round-off, inclusive pricing | Done | |
| Numbering with custom prefixes | Done | |
| Cancel (keeps number, reverses stock & accounts) | Done | |
| Print / PDF, A4 / A5 / thermal 2" & 3", colour themes | Done | Via system print dialog (Save as PDF). |
| UPI QR & bank details on invoice | Done | Static UPI QR (no gateway). |
| Recurring invoices, multi-currency, TCS/TDS, loyalty | Not yet | |
| Show profit on invoice | Not yet | |

## Purchases
| Feature | Status | Notes |
|---|---|---|
| Purchase bills (supplier bill no.), stock in, ITC | Done | |
| Purchase orders → bill | Done | |
| Purchase return / debit note | Done | |
| Payment-out, partial, oldest-first | Done | |
| Reverse charge | Not yet | |
| OCR bill scanning | Not yet | |

## Expenses & other income
| Feature | Status | Notes |
|---|---|---|
| Categories, entries, GST with ITC | Done | |
| Other income | Done | |
| Fixed assets | Not yet | |

## Cash, bank & accounting
| Feature | Status | Notes |
|---|---|---|
| Cash in hand, bank accounts, opening balances | Done | |
| Double-entry ledger, immutable, audit trail | Done | |
| Deposit / withdrawal / transfer between accounts | Done | |
| Cheque tracking (clear / bounce), loans with EMI & interest | Done | |
| Manual journal entries, chart of accounts | Done | |
| Cash book / bank book | Done | |
| Bank statement import & reconciliation | Not yet | |

## Reports
| Report | Status |
|---|---|
| Sale, purchase, credit/debit note registers | Done |
| Day book | Done |
| Party statement, all parties | Done |
| Stock summary, low stock, item-wise sales/purchases | Done |
| Profit & loss, balance sheet, trial balance, cash flow | Done |
| Expense & other income reports | Done |
| Print & CSV export for all | Done |
| Bill-wise profit, party-wise P&L, ageing | Not yet |

## GST
| Feature | Status | Notes |
|---|---|---|
| CGST/SGST/UTGST/IGST, place of supply, cess | Done | |
| Composition & unregistered rules | Done | No GST charged; purchase GST as cost. |
| GSTR-1 working (B2B, B2CL, B2CS, CDNR, HSN B2B/B2C, documents) + CSV | Done | |
| GSTR-3B working summary | Done | |
| GSTR-1 JSON (one month) for the GST offline tool / portal | Done | Validate in the offline tool before upload. |
| GSTR-2B reconciliation, GSTR-4/9 | Not yet | |
| E-invoice / e-way bill API | Needs provider | |

## Settings, users, security, data
| Feature | Status | Notes |
|---|---|---|
| Owner + staff users, roles, disable, reset password | Done | Custom roles editor: Not yet. |
| Password change, PIN unlock, auto-lock | Done | Touch ID / Windows Hello: Not yet. |
| Encrypted database, OS keychain key | Done | |
| Encrypted backup & safe restore | Done | Automatic scheduled backup: Not yet. |
| Verify data | Done | |
| Invoice terms, footer, signatory, prefixes | Done | |
| Installation activation (vendor password) | Not yet | Packaging phase. |
| Auto-updates, signed installers | Not yet | Packaging phase. |

## Sharing & integrations
| Feature | Status |
|---|---|
| WhatsApp / email share (prepared message) | Done |
| Payment reminders (overdue list + WhatsApp reminder) | Done |
| Automated WhatsApp/SMS, payment links | Needs provider |
| Tally import/export | Not yet |
| Multi-device sync, mobile, online store | Decide (separate phase) |
