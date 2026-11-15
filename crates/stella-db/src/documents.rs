//! Sales and purchase documents: invoices, estimates, orders, delivery challans, returns (credit/debit
//! notes), purchase bills and purchase orders. One engine; each kind has its own posting rules.
//! Calculation comes from stella-core; numbering, stock and accounting happen in one transaction.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::gst::{compute_line, summarize, supply_type, Discount, InvoiceTotals, LineInput, LineTax, Supply};
use stella_core::ledger::JournalLine;
use stella_core::units::{is_valid_hsn_sac, is_valid_unit};
use stella_core::money::distribute;
use stella_core::{Paise, Qty, Rate};

use crate::audit::{self, AuditEvent};
use crate::common::{self, clean};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};
use crate::payments;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Sale,
    Purchase,
}

#[derive(Debug, Clone, Copy)]
pub struct Kind {
    pub code: &'static str,
    pub side: Side,
    /// Posts to accounts and stock.
    pub posts: bool,
    /// Accounting direction is reversed (returns).
    pub reverse: bool,
    /// Stock direction per unit: −1 out, +1 in, 0 none.
    pub stock_sign: i64,
    pub prefix: &'static str,
    /// Payments can be allocated against this kind.
    pub payable: bool,
}

pub const KINDS: &[Kind] = &[
    Kind { code: "sale_invoice", side: Side::Sale, posts: true, reverse: false, stock_sign: -1, prefix: "", payable: true },
    Kind { code: "sale_return", side: Side::Sale, posts: true, reverse: true, stock_sign: 1, prefix: "CN-", payable: false },
    Kind { code: "estimate", side: Side::Sale, posts: false, reverse: false, stock_sign: 0, prefix: "EST-", payable: false },
    Kind { code: "sale_order", side: Side::Sale, posts: false, reverse: false, stock_sign: 0, prefix: "SO-", payable: false },
    Kind { code: "delivery_challan", side: Side::Sale, posts: false, reverse: false, stock_sign: 0, prefix: "DC-", payable: false },
    Kind { code: "purchase_bill", side: Side::Purchase, posts: true, reverse: false, stock_sign: 1, prefix: "PB-", payable: true },
    Kind { code: "purchase_return", side: Side::Purchase, posts: true, reverse: true, stock_sign: -1, prefix: "DN-", payable: false },
    Kind { code: "purchase_order", side: Side::Purchase, posts: false, reverse: false, stock_sign: 0, prefix: "PO-", payable: false },
];

pub fn kind(code: &str) -> Result<&'static Kind> {
    KINDS.iter().find(|k| k.code == code).ok_or_else(|| DbError::Validation("Unknown document type".into()))
}

/// Which kinds can be converted into which (e.g. estimate → invoice).
pub fn can_convert(from: &str, to: &str) -> bool {
    matches!(
        (from, to),
        ("estimate", "sale_invoice")
            | ("estimate", "sale_order")
            | ("sale_order", "sale_invoice")
            | ("delivery_challan", "sale_invoice")
            | ("purchase_order", "purchase_bill")
            | ("sale_invoice", "sale_return")
            | ("purchase_bill", "purchase_return")
    )
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineInputDto {
    pub item_id: Option<String>,
    pub item_name: String,
    pub hsn_sac: Option<String>,
    pub unit_code: String,
    /// Thousandths of a unit.
    pub qty: i64,
    /// Paise per unit.
    pub unit_price: i64,
    pub price_includes_tax: bool,
    /// Hundredths of a percent.
    pub discount_percent: u32,
    pub gst_rate: u32,
    pub cess_rate: u32,
    /// Additional charge (freight, packing…): not discounted and never moves stock.
    #[serde(default)]
    pub is_charge: bool,
    /// Batch for batch-tracked items (required for them).
    #[serde(default)]
    pub batch_no: Option<String>,
    /// Expiry for a new batch coming in (purchases).
    #[serde(default)]
    pub expiry_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceivedInput {
    pub amount: i64,
    pub mode: String,
    pub bank_account_id: Option<String>,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentInput {
    /// `None` for a walk-in cash sale / cash purchase.
    pub party_id: Option<String>,
    pub party_name: Option<String>,
    pub place_of_supply: Option<String>,
    pub doc_date: String,
    pub due_date: Option<String>,
    /// Supplier's bill number (purchases) or customer's PO number.
    #[serde(default)]
    pub ref_number: Option<String>,
    /// Document this one is converted from (estimate → invoice, invoice → return…).
    #[serde(default)]
    pub source_doc_id: Option<String>,
    pub lines: Vec<LineInputDto>,
    /// Discount on the whole document (hundredths of a percent), spread across item lines before tax.
    #[serde(default)]
    pub extra_discount_percent: u32,
    /// Godown the stock moves from/to. None = default godown.
    #[serde(default)]
    pub warehouse_id: Option<String>,
    pub round_off: bool,
    pub notes: Option<String>,
    /// Money paid now (received for sales, paid for purchases). Only for invoices and bills.
    pub received: Option<ReceivedInput>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub gross: i64,
    pub discount: i64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub utgst: i64,
    pub igst: i64,
    pub cess: i64,
    pub subtotal: i64,
    pub round_off: i64,
    pub grand_total: i64,
}

impl From<InvoiceTotals> for Totals {
    fn from(t: InvoiceTotals) -> Self {
        Totals {
            gross: t.gross.0,
            discount: t.discount.0,
            taxable: t.taxable.0,
            cgst: t.cgst.0,
            sgst: t.sgst.0,
            utgst: t.utgst.0,
            igst: t.igst.0,
            cess: t.cess.0,
            subtotal: t.subtotal.0,
            round_off: t.round_off.0,
            grand_total: t.grand_total.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineResult {
    pub discount_amount: i64,
    pub taxable: i64,
    pub cgst: i64,
    pub sgst: i64,
    pub utgst: i64,
    pub igst: i64,
    pub cess: i64,
    pub total: i64,
}

impl From<&LineTax> for LineResult {
    fn from(t: &LineTax) -> Self {
        LineResult {
            discount_amount: t.discount.0,
            taxable: t.taxable.0,
            cgst: t.cgst.0,
            sgst: t.sgst.0,
            utgst: t.utgst.0,
            igst: t.igst.0,
            cess: t.cess.0,
            total: t.total.0,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub supply_type: String,
    pub place_of_supply: String,
    pub charges_gst: bool,
    pub lines: Vec<LineResult>,
    pub totals: Totals,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocRow {
    pub id: String,
    pub doc_type: String,
    pub doc_number: String,
    pub ref_number: Option<String>,
    pub doc_date: String,
    pub due_date: Option<String>,
    pub party_id: Option<String>,
    pub party_name: String,
    pub grand_total: i64,
    pub paid: i64,
    pub balance: i64,
    pub status: String,
    /// Number of the document this was converted into, if any.
    pub converted_to: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocLine {
    pub item_id: Option<String>,
    pub item_name: String,
    pub hsn_sac: Option<String>,
    pub unit_code: String,
    pub qty: i64,
    pub unit_price: i64,
    pub price_includes_tax: bool,
    pub discount_percent: u32,
    pub gst_rate: u32,
    pub cess_rate: u32,
    pub is_charge: bool,
    pub batch_no: Option<String>,
    pub expiry_date: Option<String>,
    #[serde(flatten)]
    pub result: LineResult,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocPayment {
    pub id: String,
    pub receipt_number: String,
    pub payment_date: String,
    pub mode: String,
    pub reference: Option<String>,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedDoc {
    pub id: String,
    pub doc_type: String,
    pub doc_number: String,
    pub grand_total: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: String,
    pub doc_type: String,
    pub doc_number: String,
    pub ref_number: Option<String>,
    pub doc_date: String,
    pub due_date: Option<String>,
    pub party_id: Option<String>,
    pub party_name: String,
    pub party_gstin: Option<String>,
    pub party_phone: Option<String>,
    pub billing_address: Option<String>,
    pub place_of_supply: String,
    pub supply_type: String,
    pub notes: Option<String>,
    pub status: String,
    pub cancel_reason: Option<String>,
    pub totals: Totals,
    /// Invoice-level discount included in `totals.discount`.
    pub extra_discount: i64,
    pub warehouse_id: Option<String>,
    pub amount_in_words: String,
    pub lines: Vec<DocLine>,
    pub payments: Vec<DocPayment>,
    pub paid: i64,
    pub balance: i64,
    pub source: Option<LinkedDoc>,
    pub derived: Vec<LinkedDoc>,
}

struct PartySnap {
    id: Option<String>,
    name: String,
    gstin: Option<String>,
    phone: Option<String>,
    address: Option<String>,
    state: Option<String>,
}

fn party_snapshot(conn: &Connection, business_id: &str, k: &Kind, input: &DocumentInput) -> Result<PartySnap> {
    match &input.party_id {
        Some(pid) => conn
            .query_row(
                "SELECT id, name, gstin, phone, billing_address, state_code FROM parties
                 WHERE id = ?1 AND business_id = ?2 AND archived_at IS NULL",
                params![pid, business_id],
                |r| {
                    Ok(PartySnap {
                        id: Some(r.get(0)?),
                        name: r.get(1)?,
                        gstin: r.get(2)?,
                        phone: r.get(3)?,
                        address: r.get(4)?,
                        state: r.get(5)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| DbError::Validation("Choose a valid party".into())),
        None => Ok(PartySnap {
            id: None,
            name: clean(&input.party_name).unwrap_or_else(|| {
                if k.side == Side::Sale { "Cash Sale".into() } else { "Cash Purchase".into() }
            }),
            gstin: None,
            phone: None,
            address: None,
            state: None,
        }),
    }
}

struct Computed {
    extra_discount: Paise,
    supply: Supply,
    pos: String,
    charges_gst: bool,
    lines: Vec<LineTax>,
    totals: InvoiceTotals,
}

fn compute(conn: &Connection, business_id: &str, k: &Kind, input: &DocumentInput, party: &PartySnap) -> Result<Computed> {
    let ctx = common::business_ctx(conn, business_id)?;
    if input.lines.is_empty() {
        return Err(DbError::Validation("Add at least one item".into()));
    }
    if input.lines.len() > 500 {
        return Err(DbError::Validation("A document can have at most 500 lines".into()));
    }
    let pos = clean(&input.place_of_supply).or_else(|| party.state.clone()).unwrap_or_else(|| ctx.state_code.clone());
    let supply = supply_type(&ctx.state_code, &pos)?;
    // Sales: only regular GST businesses charge GST. Purchases: the supplier's GST is always recorded.
    let charges_gst = match k.side {
        Side::Sale => ctx.charges_gst(),
        Side::Purchase => true,
    };
    if input.extra_discount_percent > 10_000 {
        return Err(DbError::Validation("Discount cannot be more than 100%".into()));
    }
    // Pass 1: each item line's value after its own discount — the basis for spreading the invoice discount.
    let mut base_discount = Vec::with_capacity(input.lines.len());
    let mut after = Vec::with_capacity(input.lines.len());
    for (i, l) in input.lines.iter().enumerate() {
        let n = i + 1;
        if l.item_name.trim().is_empty() {
            return Err(DbError::Validation(format!("Line {n}: enter an item name")));
        }
        if l.discount_percent > 10_000 {
            return Err(DbError::Validation(format!("Line {n}: discount cannot be more than 100%")));
        }
        if l.qty <= 0 || l.unit_price < 0 {
            return Err(DbError::Validation(format!("Line {n}: check quantity and price")));
        }
        let gross = Qty(l.qty).times(Paise(l.unit_price))?;
        let d = if l.is_charge { Paise::ZERO } else { gross.apply_rate(Rate(l.discount_percent))? };
        base_discount.push(d);
        after.push(if l.is_charge { Paise::ZERO } else { gross - d });
    }
    let item_total: Paise = after.iter().copied().sum();
    let extra_discount = item_total.apply_rate(Rate(input.extra_discount_percent))?;
    let shares = distribute(extra_discount, &after);

    let mut lines = Vec::with_capacity(input.lines.len());
    for (i, l) in input.lines.iter().enumerate() {
        let n = i + 1;
        let (gst, cess) = if charges_gst { (l.gst_rate, l.cess_rate) } else { (0, 0) };
        let disc = base_discount[i] + shares[i];
        let t = compute_line(
            &LineInput {
                qty: Qty(l.qty),
                unit_price: Paise(l.unit_price),
                price_includes_tax: l.price_includes_tax,
                discount: if disc.is_zero() { Discount::None } else { Discount::Amount(disc) },
                gst_rate: Rate(gst),
                cess_rate: Rate(cess),
            },
            supply,
        )
        .map_err(|e| DbError::Validation(format!("Line {n}: {e}")))?;
        lines.push(t);
    }
    let totals = summarize(&lines, input.round_off)?;
    Ok(Computed { extra_discount, supply, pos, charges_gst, lines, totals })
}

fn supply_str(s: Supply) -> &'static str {
    match s {
        Supply::Inter => "inter",
        Supply::Intra { utgst: true } => "intra_ut",
        Supply::Intra { utgst: false } => "intra",
    }
}

pub fn preview(conn: &Connection, business_id: &str, doc_type: &str, input: &DocumentInput) -> Result<Preview> {
    let k = kind(doc_type)?;
    let party = party_snapshot(conn, business_id, k, input)?;
    let c = compute(conn, business_id, k, input, &party)?;
    Ok(Preview {
        supply_type: supply_str(c.supply).into(),
        place_of_supply: c.pos,
        charges_gst: c.charges_gst,
        lines: c.lines.iter().map(LineResult::from).collect(),
        totals: c.totals.into(),
    })
}

/// Journal lines for a posting document, in its natural orientation.
fn journal_lines(
    conn: &Connection,
    business_id: &str,
    k: &Kind,
    t: &InvoiceTotals,
    party_id: &Option<String>,
    charges_gst_own: bool,
) -> Result<Vec<JournalLine<(String, Option<String>)>>> {
    let acc = |key: &str| ledger::account_id_by_key(conn, business_id, key);
    let mut out: Vec<JournalLine<(String, Option<String>)>> = vec![];
    // (account, debit?) builder; `dr` is for the non-reversed orientation.
    let mut push = |key: &str, party: Option<String>, amt: Paise, dr: bool| -> Result<()> {
        if amt.is_zero() {
            return Ok(());
        }
        let (amt, dr) = if amt.is_negative() { (-amt, !dr) } else { (amt, dr) };
        let dr = dr != k.reverse;
        out.push(JournalLine {
            account: (acc(key)?, party),
            debit: if dr { amt } else { Paise::ZERO },
            credit: if dr { Paise::ZERO } else { amt },
        });
        Ok(())
    };
    match k.side {
        Side::Sale => {
            push("receivable", party_id.clone(), t.grand_total, true)?;
            push("sales", None, t.taxable, false)?;
            push("output_cgst", None, t.cgst, false)?;
            push("output_sgst", None, t.sgst, false)?;
            push("output_utgst", None, t.utgst, false)?;
            push("output_igst", None, t.igst, false)?;
            push("output_cess", None, t.cess, false)?;
            push("round_off", None, t.round_off, false)?;
        }
        Side::Purchase => {
            push("payable", party_id.clone(), t.grand_total, false)?;
            if charges_gst_own {
                push("purchases", None, t.taxable, true)?;
                push("input_cgst", None, t.cgst, true)?;
                push("input_sgst", None, t.sgst, true)?;
                push("input_utgst", None, t.utgst, true)?;
                push("input_igst", None, t.igst, true)?;
                push("input_cess", None, t.cess, true)?;
            } else {
                // Composition / unregistered businesses cannot claim input tax: it is part of the cost.
                let cost = t.taxable + t.cgst + t.sgst + t.utgst + t.igst + t.cess;
                push("purchases", None, cost, true)?;
            }
            push("round_off", None, t.round_off, true)?;
        }
    }
    Ok(out)
}

pub fn create(conn: &Connection, business_id: &str, user_id: &str, doc_type: &str, input: &DocumentInput) -> Result<Document> {
    let k = kind(doc_type)?;
    let date = Date::parse_iso(&input.doc_date)?;
    let due = match clean(&input.due_date) {
        Some(d) => {
            let d = Date::parse_iso(&d)?;
            if d < date {
                return Err(DbError::Validation("Due date cannot be before the document date".into()));
            }
            Some(d.iso())
        }
        None => None,
    };
    let notes = common::optional_text(&input.notes, "Notes", 500)?;
    let ref_number = common::optional_text(&input.ref_number, "Reference number", 40)?;
    if k.side == Side::Purchase && k.posts && input.party_id.is_none() && input.received.is_none() {
        return Err(DbError::Validation("Choose the supplier".into()));
    }

    let tx = conn.unchecked_transaction()?;
    let party = party_snapshot(&tx, business_id, k, input)?;
    let c = compute(&tx, business_id, k, input, &party)?;
    let ctx = common::business_ctx(&tx, business_id)?;

    if let Some(src) = &input.source_doc_id {
        let (src_type, src_status, src_party): (String, String, Option<String>) = tx
            .query_row(
                "SELECT doc_type, status, party_id FROM documents WHERE id = ?1 AND business_id = ?2",
                params![src, business_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| DbError::Validation("Source document not found".into()))?;
        if !can_convert(&src_type, doc_type) {
            return Err(DbError::Validation("This document cannot be created from that one".into()));
        }
        if src_status != "issued" {
            return Err(DbError::Validation("The source document is cancelled".into()));
        }
        if k.reverse && src_party != party.id {
            return Err(DbError::Validation("A return must be for the same party as the original".into()));
        }
    }

    let warehouse = match clean(&input.warehouse_id) {
        Some(w) => {
            let ok: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM warehouses WHERE id = ?1 AND business_id = ?2 AND archived_at IS NULL)",
                params![w, business_id],
                |r| r.get(0),
            )?;
            if !ok {
                return Err(DbError::Validation("Choose a valid godown".into()));
            }
            Some(w)
        }
        None => None,
    };
    let moves_stock = k.posts && k.stock_sign != 0;
    let mut tracked = Vec::with_capacity(input.lines.len());
    let mut batch_ids: Vec<Option<String>> = Vec::with_capacity(input.lines.len());
    for (i, l) in input.lines.iter().enumerate() {
        let n = i + 1;
        if !is_valid_unit(&l.unit_code) {
            return Err(DbError::Validation(format!("Line {n}: choose a unit")));
        }
        if let Some(h) = clean(&l.hsn_sac) {
            if !is_valid_hsn_sac(&h) {
                return Err(DbError::Validation(format!("Line {n}: HSN/SAC must be 4, 6 or 8 digits")));
            }
        }
        let (track, batches) = match (&l.item_id, l.is_charge) {
            (Some(iid), false) => tx
                .query_row(
                    "SELECT track_stock, track_batches FROM items WHERE id = ?1 AND business_id = ?2 AND archived_at IS NULL",
                    params![iid, business_id],
                    |r| Ok((r.get::<_, bool>(0)?, r.get::<_, bool>(1)?)),
                )
                .optional()?
                .ok_or_else(|| DbError::Validation(format!("Line {n}: item not found")))?,
            _ => (false, false),
        };
        let batch_no = clean(&l.batch_no);
        let batch_id = if batches && track && moves_stock {
            let b = batch_no.clone().ok_or_else(|| DbError::Validation(format!("Line {n}: choose a batch for {}", l.item_name.trim())))?;
            let iid = l.item_id.as_deref().unwrap_or_default();
            let existing: Option<String> = tx
                .query_row("SELECT id FROM item_batches WHERE item_id = ?1 AND batch_no = ?2", params![iid, b], |r| r.get(0))
                .optional()?;
            match (existing, k.stock_sign > 0) {
                (Some(id), _) => Some(id),
                (None, true) => {
                    let expiry = match clean(&l.expiry_date) {
                        Some(e) => Some(Date::parse_iso(&e)?.iso()),
                        None => None,
                    };
                    let id = new_id();
                    tx.execute(
                        "INSERT INTO item_batches (id, business_id, item_id, batch_no, expiry_date) VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![id, business_id, iid, b, expiry],
                    )?;
                    Some(id)
                }
                (None, false) => return Err(DbError::Validation(format!("Line {n}: batch {b} not found for this item"))),
            }
        } else {
            None
        };
        tracked.push(track);
        batch_ids.push(batch_id);
    }

    let id = new_id();
    let number = common::next_number(&tx, business_id, k.code, date, k.prefix)?;
    let t = &c.totals;
    tx.execute(
        "INSERT INTO documents (id, business_id, doc_type, doc_number, doc_date, due_date, party_id, party_name, party_gstin,
            party_phone, billing_address, place_of_supply, supply_type, gross, discount, taxable, cgst, sgst, utgst, igst, cess,
            round_off, grand_total, notes, created_by, ref_number, source_doc_id, extra_discount, warehouse_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)",
        params![
            id, business_id, k.code, number, date.iso(), due, party.id, party.name, party.gstin, party.phone, party.address,
            c.pos, supply_str(c.supply), t.gross.0, t.discount.0, t.taxable.0, t.cgst.0, t.sgst.0, t.utgst.0, t.igst.0,
            t.cess.0, t.round_off.0, t.grand_total.0, notes, user_id, ref_number, input.source_doc_id, c.extra_discount.0, warehouse
        ],
    )?;

    {
        let mut line_stmt = tx.prepare(
            "INSERT INTO document_lines (id, document_id, line_no, item_id, item_name, hsn_sac, unit_code, qty, unit_price,
                price_includes_tax, discount_percent, discount_amount, gst_rate, cess_rate, taxable, cgst, sgst, utgst, igst, cess, total,
                line_kind, batch_no, expiry_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
        )?;
        let mut stock_stmt = tx.prepare(
            "INSERT INTO stock_movements (id, business_id, item_id, movement_date, qty, unit_cost, source_type, source_id, created_by,
                warehouse_id, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )?;
        for (i, (l, r)) in input.lines.iter().zip(&c.lines).enumerate() {
            let (gst, cess) = if c.charges_gst { (l.gst_rate, l.cess_rate) } else { (0, 0) };
            line_stmt.execute(params![
                new_id(), id, i as i64 + 1, l.item_id, l.item_name.trim(), clean(&l.hsn_sac), l.unit_code, l.qty, l.unit_price,
                l.price_includes_tax, l.discount_percent, r.discount.0, gst, cess, r.taxable.0, r.cgst.0, r.sgst.0, r.utgst.0,
                r.igst.0, r.cess.0, r.total.0, if l.is_charge { "charge" } else { "item" }, clean(&l.batch_no),
                clean(&l.expiry_date)
            ])?;
            if moves_stock && tracked[i] {
                // Unit cost recorded on stock coming in (taxable value per unit) for valuation.
                let unit_cost = if k.stock_sign > 0 && l.qty > 0 { Some(r.taxable.0 * 1000 / l.qty) } else { None };
                stock_stmt.execute(params![
                    new_id(), business_id, l.item_id, date.iso(), k.stock_sign * l.qty, unit_cost, k.code, id, user_id,
                    warehouse, batch_ids[i]
                ])?;
            }
        }
    }

    if k.posts && !t.grand_total.is_zero() {
        let lines = journal_lines(&tx, business_id, k, t, &party.id, ctx.charges_gst())?;
        ledger::post(
            &tx,
            &NewEntry {
                business_id,
                entry_date: &date.iso(),
                narration: Some(&format!("{} {number}", label(k.code))),
                source_type: k.code,
                source_id: Some(&id),
                created_by: user_id,
                lines,
            },
        )?;
    }

    // Money paid at the time of billing (invoices and purchase bills only).
    let paid_now = input.received.as_ref().filter(|r| r.amount > 0);
    if let Some(rcv) = paid_now {
        if !k.payable {
            return Err(DbError::Validation("Payments can only be recorded on invoices and bills".into()));
        }
        if rcv.amount > t.grand_total.0 {
            return Err(DbError::Validation("Amount paid cannot be more than the total".into()));
        }
        payments::insert(
            &tx,
            business_id,
            user_id,
            &payments::NewPayment {
                direction: if k.side == Side::Sale { "in" } else { "out" },
                party_id: party.id.clone(),
                party_name: party.name.clone(),
                date,
                amount: rcv.amount,
                mode: rcv.mode.clone(),
                bank_account_id: rcv.bank_account_id.clone(),
                reference: rcv.reference.clone(),
                notes: None,
                allocations: vec![(id.clone(), rcv.amount)],
            },
        )?;
    }
    if k.posts && k.payable && party.id.is_none() && paid_now.map(|r| r.amount) != Some(t.grand_total.0) && !t.grand_total.is_zero() {
        return Err(DbError::Validation("Without a saved party the full amount must be paid now".into()));
    }

    audit::append(
        &tx,
        &AuditEvent {
            user_id: Some(user_id),
            business_id: Some(business_id),
            action: &format!("{}.create", k.code),
            entity_type: Some("document"),
            entity_id: Some(&id),
            details: Some(&format!("number={number} total={}", t.grand_total.0)),
        },
    )?;
    tx.commit()?;
    get(conn, business_id, &id)
}

pub fn label(code: &str) -> &'static str {
    match code {
        "sale_invoice" => "Sale invoice",
        "sale_return" => "Credit note",
        "estimate" => "Estimate",
        "sale_order" => "Sale order",
        "delivery_challan" => "Delivery challan",
        "purchase_bill" => "Purchase bill",
        "purchase_return" => "Debit note",
        "purchase_order" => "Purchase order",
        _ => "Document",
    }
}

/// Amount settled on a document: payments allocated plus returns created from it.
const PAID_SQL: &str = "SELECT document_id, sum(amount) AS paid FROM (
        SELECT document_id, amount FROM payment_allocations
        WHERE payment_id NOT IN (SELECT payment_id FROM cheque_status WHERE status = 'bounced')
        UNION ALL
        SELECT source_doc_id, grand_total FROM documents
        WHERE source_doc_id IS NOT NULL AND status = 'issued' AND doc_type IN ('sale_return', 'purchase_return')
    ) GROUP BY document_id";

pub fn list(
    conn: &Connection,
    business_id: &str,
    doc_type: &str,
    search: &str,
    from: Option<&str>,
    to: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<DocRow>> {
    let k = kind(doc_type)?;
    let like = format!("%{}%", search.trim().replace('%', "").replace('_', ""));
    let sql = format!(
        "SELECT d.id, d.doc_type, d.doc_number, d.ref_number, d.doc_date, d.due_date, d.party_id, d.party_name, d.grand_total,
                coalesce(p.paid, 0), d.status,
                (SELECT doc_number FROM documents c WHERE c.source_doc_id = d.id AND c.status = 'issued'
                 AND c.doc_type NOT IN ('sale_return', 'purchase_return') LIMIT 1)
         FROM documents d LEFT JOIN ({PAID_SQL}) p ON p.document_id = d.id
         WHERE d.business_id = ?1 AND d.doc_type = ?2
           AND (?3 = '%%' OR d.doc_number LIKE ?3 OR d.party_name LIKE ?3 OR d.ref_number LIKE ?3)
           AND (?4 IS NULL OR d.doc_date >= ?4) AND (?5 IS NULL OR d.doc_date <= ?5)
         ORDER BY d.doc_date DESC, d.created_at DESC LIMIT ?6 OFFSET ?7"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![business_id, k.code, like, from, to, limit.clamp(1, 500), offset.max(0)], |r| {
        let total: i64 = r.get(8)?;
        let paid: i64 = r.get(9)?;
        let status: String = r.get(10)?;
        Ok(DocRow {
            id: r.get(0)?,
            doc_type: r.get(1)?,
            doc_number: r.get(2)?,
            ref_number: r.get(3)?,
            doc_date: r.get(4)?,
            due_date: r.get(5)?,
            party_id: r.get(6)?,
            party_name: r.get(7)?,
            grand_total: total,
            paid,
            balance: if status == "issued" && k.payable { (total - paid).max(0) } else { 0 },
            status,
            converted_to: r.get(11)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn linked(conn: &Connection, sql: &str, id: &str) -> Result<Vec<LinkedDoc>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([id], |r| {
        Ok(LinkedDoc { id: r.get(0)?, doc_type: r.get(1)?, doc_number: r.get(2)?, grand_total: r.get(3)?, status: r.get(4)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn get(conn: &Connection, business_id: &str, id: &str) -> Result<Document> {
    let (mut d, source_id) = conn
        .query_row(
            "SELECT id, doc_type, doc_number, ref_number, doc_date, due_date, party_id, party_name, party_gstin, party_phone,
                    billing_address, place_of_supply, supply_type, notes, status, cancel_reason, gross, discount, taxable,
                    cgst, sgst, utgst, igst, cess, round_off, grand_total, source_doc_id, extra_discount, warehouse_id
             FROM documents WHERE id = ?1 AND business_id = ?2",
            params![id, business_id],
            |r| {
                let taxable: i64 = r.get(18)?;
                let tax: i64 = (19..24).map(|i| r.get::<_, i64>(i)).sum::<rusqlite::Result<i64>>()?;
                let grand: i64 = r.get(25)?;
                Ok((
                    Document {
                        id: r.get(0)?,
                        doc_type: r.get(1)?,
                        doc_number: r.get(2)?,
                        ref_number: r.get(3)?,
                        doc_date: r.get(4)?,
                        due_date: r.get(5)?,
                        party_id: r.get(6)?,
                        party_name: r.get(7)?,
                        party_gstin: r.get(8)?,
                        party_phone: r.get(9)?,
                        billing_address: r.get(10)?,
                        place_of_supply: r.get(11)?,
                        supply_type: r.get(12)?,
                        notes: r.get(13)?,
                        status: r.get(14)?,
                        cancel_reason: r.get(15)?,
                        totals: Totals {
                            gross: r.get(16)?,
                            discount: r.get(17)?,
                            taxable,
                            cgst: r.get(19)?,
                            sgst: r.get(20)?,
                            utgst: r.get(21)?,
                            igst: r.get(22)?,
                            cess: r.get(23)?,
                            subtotal: taxable + tax,
                            round_off: r.get(24)?,
                            grand_total: grand,
                        },
                        extra_discount: r.get(27)?,
                        warehouse_id: r.get(28)?,
                        amount_in_words: stella_core::words::rupees_in_words(Paise(grand)),
                        lines: vec![],
                        payments: vec![],
                        paid: 0,
                        balance: 0,
                        source: None,
                        derived: vec![],
                    },
                    r.get::<_, Option<String>>(26)?,
                ))
            },
        )
        .optional()?
        .ok_or(DbError::NotFound)?;

    let mut stmt = conn.prepare(
        "SELECT item_id, item_name, hsn_sac, unit_code, qty, unit_price, price_includes_tax, discount_percent, gst_rate, cess_rate,
                discount_amount, taxable, cgst, sgst, utgst, igst, cess, total, line_kind, batch_no, expiry_date
         FROM document_lines WHERE document_id = ?1 ORDER BY line_no",
    )?;
    d.lines = stmt
        .query_map([id], |r| {
            Ok(DocLine {
                item_id: r.get(0)?,
                item_name: r.get(1)?,
                hsn_sac: r.get(2)?,
                unit_code: r.get(3)?,
                qty: r.get(4)?,
                unit_price: r.get(5)?,
                price_includes_tax: r.get(6)?,
                discount_percent: r.get(7)?,
                gst_rate: r.get(8)?,
                cess_rate: r.get(9)?,
                is_charge: r.get::<_, String>(18)? == "charge",
                batch_no: r.get(19)?,
                expiry_date: r.get(20)?,
                result: LineResult {
                    discount_amount: r.get(10)?,
                    taxable: r.get(11)?,
                    cgst: r.get(12)?,
                    sgst: r.get(13)?,
                    utgst: r.get(14)?,
                    igst: r.get(15)?,
                    cess: r.get(16)?,
                    total: r.get(17)?,
                },
            })
        })?
        .collect::<std::result::Result<_, _>>()?;

    let mut stmt = conn.prepare(
        "SELECT p.id, p.receipt_number, p.payment_date, p.mode, p.reference, a.amount
         FROM payment_allocations a JOIN payments p ON p.id = a.payment_id
         WHERE a.document_id = ?1 AND p.id NOT IN (SELECT payment_id FROM cheque_status WHERE status = 'bounced')
         ORDER BY p.payment_date, p.created_at",
    )?;
    d.payments = stmt
        .query_map([id], |r| {
            Ok(DocPayment {
                id: r.get(0)?,
                receipt_number: r.get(1)?,
                payment_date: r.get(2)?,
                mode: r.get(3)?,
                reference: r.get(4)?,
                amount: r.get(5)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    d.derived = linked(
        conn,
        "SELECT id, doc_type, doc_number, grand_total, status FROM documents WHERE source_doc_id = ?1 ORDER BY created_at",
        id,
    )?;
    if let Some(src) = source_id {
        d.source = linked(conn, "SELECT id, doc_type, doc_number, grand_total, status FROM documents WHERE id = ?1", &src)?.pop();
    }
    let returned: i64 = d
        .derived
        .iter()
        .filter(|x| x.status == "issued" && matches!(x.doc_type.as_str(), "sale_return" | "purchase_return"))
        .map(|x| x.grand_total)
        .sum();
    d.paid = d.payments.iter().map(|p| p.amount).sum::<i64>() + returned;
    let k = kind(&d.doc_type)?;
    d.balance = if d.status == "issued" && k.payable { (d.totals.grand_total - d.paid).max(0) } else { 0 };
    Ok(d)
}

/// Cancels a document: keeps its number, reverses accounting and stock for posting kinds.
pub fn cancel(conn: &Connection, business_id: &str, user_id: &str, id: &str, reason: &str) -> Result<Document> {
    let reason = common::required_text(reason, "a reason for cancelling", 200)?;
    let tx = conn.unchecked_transaction()?;
    let d = get(&tx, business_id, id)?;
    if d.status != "issued" {
        return Err(DbError::Conflict("This document is already cancelled".into()));
    }
    if d.derived.iter().any(|x| x.status == "issued" && matches!(x.doc_type.as_str(), "sale_return" | "purchase_return")) {
        return Err(DbError::Conflict("Cancel the returns made against this document first".into()));
    }
    let k = kind(&d.doc_type)?;
    let today = common::today(&tx)?.iso();
    tx.execute(
        "UPDATE documents SET status = 'cancelled', cancel_reason = ?3, cancelled_by = ?4,
            cancelled_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND business_id = ?2",
        params![id, business_id, reason, user_id],
    )?;
    if k.posts {
        let original: Option<String> = tx
            .query_row(
                "SELECT id FROM journal_entries WHERE business_id = ?1 AND source_type = ?2 AND source_id = ?3",
                params![business_id, k.code, id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(entry_id) = original {
            let mut stmt = tx.prepare("SELECT account_id, party_id, debit, credit FROM journal_lines WHERE entry_id = ?1 ORDER BY line_no")?;
            let lines: Vec<JournalLine<(String, Option<String>)>> = stmt
                .query_map([&entry_id], |r| Ok(JournalLine { account: (r.get(0)?, r.get(1)?), debit: Paise(r.get(3)?), credit: Paise(r.get(2)?) }))?
                .collect::<std::result::Result<_, _>>()?;
            drop(stmt);
            ledger::post(
                &tx,
                &NewEntry {
                    business_id,
                    entry_date: &today,
                    narration: Some(&format!("Cancelled {} {}", label(k.code).to_lowercase(), d.doc_number)),
                    source_type: &format!("{}_cancel", k.code),
                    source_id: Some(id),
                    created_by: user_id,
                    lines,
                },
            )?;
        }
        let moves: Vec<(String, i64)> = {
            let mut stmt = tx.prepare("SELECT item_id, qty FROM stock_movements WHERE business_id = ?1 AND source_type = ?2 AND source_id = ?3")?;
            let rows = stmt.query_map(params![business_id, k.code, id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect::<std::result::Result<_, _>>()?
        };
        for (item, qty) in moves {
            tx.execute(
                "INSERT INTO stock_movements (id, business_id, item_id, movement_date, qty, source_type, source_id, note, created_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'Cancelled', ?8)",
                params![new_id(), business_id, item, today, -qty, format!("{}_cancel", k.code), id, user_id],
            )?;
        }
    }
    audit::append(
        &tx,
        &AuditEvent {
            user_id: Some(user_id),
            business_id: Some(business_id),
            action: &format!("{}.cancel", k.code),
            entity_type: Some("document"),
            entity_id: Some(id),
            details: Some(&format!("number={}", d.doc_number)),
        },
    )?;
    tx.commit()?;
    get(conn, business_id, id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::items::tests::rice;
    use crate::parties::tests::customer;
    use crate::testutil::setup;
    use crate::{integrity, items, parties};

    pub fn line(item_id: &str, qty: i64, price: i64) -> LineInputDto {
        LineInputDto {
            item_id: Some(item_id.into()),
            item_name: "Basmati Rice 1kg".into(),
            hsn_sac: Some("1006".into()),
            unit_code: "PCS".into(),
            qty,
            unit_price: price,
            price_includes_tax: false,
            discount_percent: 0,
            gst_rate: 500,
            cess_rate: 0,
            is_charge: false,
            batch_no: None,
            expiry_date: None,
        }
    }

    pub fn doc(party_id: Option<String>, lines: Vec<LineInputDto>) -> DocumentInput {
        DocumentInput {
            party_id,
            party_name: None,
            place_of_supply: None,
            doc_date: "2026-11-14".into(),
            due_date: None,
            ref_number: None,
            source_doc_id: None,
            lines,
            extra_discount_percent: 0,
            warehouse_id: None,
            round_off: true,
            notes: None,
            received: None,
        }
    }

    fn supplier(conn: &Connection, bid: &str, uid: &str) -> String {
        let mut s = customer("Rao Wholesale");
        s.party_type = "supplier".into();
        parties::create(conn, bid, uid, &s).unwrap().id
    }

    #[test]
    fn credit_sale_posts_stock_and_ledger() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil Stores")).unwrap();
        let input = doc(Some(p.id.clone()), vec![line(&it.id, 3_000, 120_00)]);
        let pv = preview(&conn, &bid, "sale_invoice", &input).unwrap();
        assert_eq!(pv.supply_type, "intra");
        assert_eq!(pv.totals.grand_total, 378_00);

        let inv = create(&conn, &bid, &uid, "sale_invoice", &input).unwrap();
        assert_eq!(inv.doc_number, "1");
        assert_eq!(inv.amount_in_words, "Rupees Three Hundred Seventy Eight Only");
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 17_000);
        assert_eq!(parties::get(&conn, &bid, &p.id).unwrap().balance, 378_00);
        assert_eq!(create(&conn, &bid, &uid, "sale_invoice", &input).unwrap().doc_number, "2");
        assert!(integrity::check(&conn).unwrap().is_healthy());
        assert!(conn.execute("UPDATE documents SET grand_total = 1 WHERE id = ?1", [&inv.id]).is_err());
    }

    #[test]
    fn walk_in_sale_must_be_paid() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let mut cash = doc(None, vec![line(&it.id, 1_000, 100_00)]);
        assert!(create(&conn, &bid, &uid, "sale_invoice", &cash).is_err());
        cash.received = Some(ReceivedInput { amount: 105_00, mode: "cash".into(), bank_account_id: None, reference: None });
        let inv = create(&conn, &bid, &uid, "sale_invoice", &cash).unwrap();
        assert_eq!(inv.party_name, "Cash Sale");
        assert_eq!(inv.balance, 0);
    }

    #[test]
    fn purchase_bill_adds_stock_and_payable_with_input_tax() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let sid = supplier(&conn, &bid, &uid);
        let mut input = doc(Some(sid.clone()), vec![line(&it.id, 10_000, 90_00)]);
        input.ref_number = Some("RW/1123".into());
        let bill = create(&conn, &bid, &uid, "purchase_bill", &input).unwrap();
        assert_eq!(bill.doc_number, "PB-1");
        assert_eq!(bill.totals.grand_total, 945_00);
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 30_000);
        assert_eq!(parties::get(&conn, &bid, &sid).unwrap().balance, -945_00, "we owe the supplier");
        let itc = ledger::account_id_by_key(&conn, &bid, "input_cgst").unwrap();
        assert_eq!(ledger::account_balance(&conn, &bid, &itc).unwrap(), Paise(22_50));
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }

    #[test]
    fn returns_reverse_and_reduce_balance() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let inv = create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id.clone()), vec![line(&it.id, 4_000, 100_00)])).unwrap();
        let mut ret = doc(Some(p.id.clone()), vec![line(&it.id, 1_000, 100_00)]);
        ret.source_doc_id = Some(inv.id.clone());
        let cn = create(&conn, &bid, &uid, "sale_return", &ret).unwrap();
        assert_eq!(cn.doc_number, "CN-1");
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 17_000);
        assert_eq!(parties::get(&conn, &bid, &p.id).unwrap().balance, 420_00 - 105_00);
        assert_eq!(get(&conn, &bid, &inv.id).unwrap().balance, 315_00);
        assert!(cancel(&conn, &bid, &uid, &inv.id, "x").is_err(), "returns first");
        cancel(&conn, &bid, &uid, &cn.id, "mistake").unwrap();
        cancel(&conn, &bid, &uid, &inv.id, "mistake").unwrap();
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 20_000);
        assert_eq!(parties::get(&conn, &bid, &p.id).unwrap().balance, 0);
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }

    #[test]
    fn estimate_posts_nothing_and_converts() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let est = create(&conn, &bid, &uid, "estimate", &doc(Some(p.id.clone()), vec![line(&it.id, 2_000, 100_00)])).unwrap();
        assert_eq!(est.doc_number, "EST-1");
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 20_000);
        assert_eq!(parties::get(&conn, &bid, &p.id).unwrap().balance, 0);
        let mut inv = doc(Some(p.id.clone()), vec![line(&it.id, 2_000, 100_00)]);
        inv.source_doc_id = Some(est.id.clone());
        create(&conn, &bid, &uid, "sale_invoice", &inv).unwrap();
        let rows = list(&conn, &bid, "estimate", "", None, None, 10, 0).unwrap();
        assert_eq!(rows[0].converted_to.as_deref(), Some("1"));
        let mut bad = doc(Some(p.id), vec![line(&it.id, 1_000, 1_00)]);
        bad.source_doc_id = Some(est.id);
        assert!(create(&conn, &bid, &uid, "purchase_bill", &bad).is_err(), "estimate cannot become a purchase");
    }

    #[test]
    fn invoice_discount_and_charges() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let mut input = doc(Some(p.id), vec![line(&it.id, 2_000, 100_00), line(&it.id, 1_000, 100_00)]);
        input.extra_discount_percent = 1000; // 10% on the bill
        let mut freight = line(&it.id, 1_000, 50_00);
        freight.item_id = None;
        freight.item_name = "Freight".into();
        freight.hsn_sac = Some("9965".into());
        freight.gst_rate = 1800;
        freight.is_charge = true;
        input.lines.push(freight);
        let d = create(&conn, &bid, &uid, "sale_invoice", &input).unwrap();
        assert_eq!(d.extra_discount, 30_00);
        assert_eq!(d.totals.discount, 30_00);
        // Items: 300 − 30 = 270 @5% = 283.50; freight 50 @18% = 59 → 342.50 → 343 rounded
        assert_eq!(d.totals.taxable, 320_00);
        assert_eq!(d.totals.grand_total, 343_00);
        assert!(d.lines[2].is_charge);
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 17_000, "charges never move stock");
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }

    #[test]
    fn composition_rules() {
        let (conn, uid, bid) = crate::testutil::setup_with("composition");
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let pv = preview(&conn, &bid, "sale_invoice", &doc(Some(p.id), vec![line(&it.id, 1_000, 100_00)])).unwrap();
        assert!(!pv.charges_gst);
        assert_eq!(pv.totals.grand_total, 100_00);
        // Purchases still record the supplier's GST, but as cost (no input credit).
        let sid = supplier(&conn, &bid, &uid);
        create(&conn, &bid, &uid, "purchase_bill", &doc(Some(sid), vec![line(&it.id, 1_000, 100_00)])).unwrap();
        let itc = ledger::account_id_by_key(&conn, &bid, "input_cgst").unwrap();
        assert_eq!(ledger::account_balance(&conn, &bid, &itc).unwrap(), Paise(0));
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }
}
