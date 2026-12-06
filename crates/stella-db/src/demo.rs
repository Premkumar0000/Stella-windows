//! Sample data for exploring Stella. Uses the normal repository functions, so every sample record
//! has proper stock movements, ledger entries and audit entries — exactly like real data.

use rusqlite::{params, Connection};
use serde::Serialize;
use stella_core::calendar::Date;
use stella_core::gstin::with_check_digit;

use crate::banking::{self, BankAccountInput};
use crate::common;
use crate::documents::{self, DocumentInput, LineInputDto, ReceivedInput};
use crate::error::{DbError, Result};
use crate::expenses::{self, CashEntryInput};
use crate::items::{self, ItemInput};
use crate::parties::{self, PartyInput};
use crate::payments::{self, PaymentInput};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemoSummary {
    pub parties: usize,
    pub items: usize,
    pub sales: usize,
    pub purchases: usize,
    pub payments: usize,
    pub expenses: usize,
}

/// Tiny deterministic random generator so sample data is the same every time.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
}

fn days_back(today: Date, n: u32) -> Date {
    let mut d = today;
    for _ in 0..n {
        d = if d.day > 1 {
            Date { day: d.day - 1, ..d }
        } else if d.month > 1 {
            Date { month: d.month - 1, day: stella_core::calendar::days_in_month(d.year, d.month - 1), ..d }
        } else {
            Date { year: d.year - 1, month: 12, day: 31 }
        };
    }
    d
}

struct P<'a> {
    name: &'a str,
    kind: &'a str,
    state: &'a str,
    pan: &'a str,
    phone: &'a str,
    city: &'a str,
    days: i64,
}

struct I<'a> {
    name: &'a str,
    hsn: &'a str,
    unit: &'a str,
    sale: i64,
    buy: i64,
    gst: u32,
    open_qty: i64,
    low: i64,
    cat: &'a str,
}

fn party_input(p: &P, business_state: &str) -> PartyInput {
    let gstin = if p.pan.is_empty() { None } else { with_check_digit(&format!("{}{}1Z", p.state, p.pan)) };
    PartyInput {
        name: p.name.into(),
        party_type: p.kind.into(),
        gst_treatment: if gstin.is_some() { "registered".into() } else if p.kind == "customer" { "consumer".into() } else { "unregistered".into() },
        gstin,
        state_code: if p.pan.is_empty() { Some(if p.state.is_empty() { business_state.into() } else { p.state.into() }) } else { None },
        phone: Some(p.phone.into()),
        email: None,
        billing_address: Some(p.city.into()),
        shipping_address: None,
        credit_limit: None,
        credit_days: Some(p.days),
        opening_balance: 0,
        opening_date: None,
    }
}

/// Adds sample customers, suppliers, items and about four months of transactions to a business.
/// Refuses to run twice for the same business.
pub fn seed(conn: &Connection, business_id: &str, user_id: &str) -> Result<DemoSummary> {
    let done: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM business_settings WHERE business_id = ?1 AND key = 'demo_seeded')",
        [business_id],
        |r| r.get(0),
    )?;
    if done {
        return Err(DbError::Conflict("Sample data was already added to this business".into()));
    }
    let ctx = common::business_ctx(conn, business_id)?;
    let today = common::today(conn)?;
    let mut rng = Rng(20261114);

    let party_defs = [
        P { name: "Sri Lakshmi Kirana Stores", kind: "customer", state: "", pan: "", phone: "9848012345", city: "Benz Circle, Vijayawada", days: 15 },
        P { name: "Venkateswara Hotels", kind: "customer", state: "37", pan: "AAKFV2231M", phone: "9849023456", city: "Brodipet, Guntur", days: 30 },
        P { name: "Hyderabad Foods Pvt Ltd", kind: "customer", state: "36", pan: "AADCH4410K", phone: "9000034567", city: "Madhapur, Hyderabad", days: 30 },
        P { name: "Chennai Retail Mart", kind: "customer", state: "33", pan: "AAGFC7788P", phone: "9840045678", city: "T. Nagar, Chennai", days: 21 },
        P { name: "Anjali Caterers", kind: "customer", state: "", pan: "", phone: "9959056789", city: "Governorpet, Vijayawada", days: 7 },
        P { name: "Bangalore Fresh Basket", kind: "customer", state: "29", pan: "AAHCB9021Q", phone: "9845067890", city: "Indiranagar, Bengaluru", days: 30 },
        P { name: "Ravi Teja", kind: "customer", state: "", pan: "", phone: "9701078901", city: "Kakinada", days: 0 },
        P { name: "Godavari Rice Mills", kind: "supplier", state: "37", pan: "AABFG1122R", phone: "9866011111", city: "Rajahmundry", days: 30 },
        P { name: "Krishna Oil Industries", kind: "supplier", state: "37", pan: "AACFK3344S", phone: "9866022222", city: "Machilipatnam", days: 21 },
        P { name: "Deccan Spices & Masala", kind: "supplier", state: "36", pan: "AADFD5566T", phone: "9866033333", city: "Begum Bazar, Hyderabad", days: 15 },
        P { name: "Annapurna Flour Mills", kind: "supplier", state: "37", pan: "AAEFA7788U", phone: "9866044444", city: "Nellore", days: 30 },
        P { name: "Coastal Beverages Distributors", kind: "supplier", state: "27", pan: "AAFCC9900V", phone: "9866055555", city: "Navi Mumbai", days: 30 },
    ];
    let mut customers = vec![];
    let mut suppliers = vec![];
    for p in &party_defs {
        let mut input = party_input(p, &ctx.state_code);
        let created = match parties::create(conn, business_id, user_id, &input) {
            Ok(x) => x,
            Err(DbError::Conflict(_)) => {
                input.name = format!("{} (Sample)", p.name);
                parties::create(conn, business_id, user_id, &input)?
            }
            Err(e) => return Err(e),
        };
        if p.kind == "customer" { customers.push(created) } else { suppliers.push(created) }
    }

    let item_defs = [
        I { name: "Sona Masoori Rice 25kg", hsn: "1006", unit: "BAG", sale: 1_650_00, buy: 1_420_00, gst: 500, open_qty: 180, low: 10, cat: "Grains" },
        I { name: "Toor Dal 1kg", hsn: "0713", unit: "PCS", sale: 165_00, buy: 138_00, gst: 500, open_qty: 520, low: 30, cat: "Pulses" },
        I { name: "Sunflower Oil 1L", hsn: "1512", unit: "BTL", sale: 155_00, buy: 128_00, gst: 500, open_qty: 520, low: 40, cat: "Oils" },
        I { name: "Wheat Atta 10kg", hsn: "1101", unit: "BAG", sale: 460_00, buy: 395_00, gst: 500, open_qty: 240, low: 15, cat: "Grains" },
        I { name: "Sugar 1kg", hsn: "1701", unit: "PCS", sale: 48_00, buy: 41_00, gst: 500, open_qty: 600, low: 50, cat: "Essentials" },
        I { name: "Tea Powder 500g", hsn: "0902", unit: "PAC", sale: 285_00, buy: 236_00, gst: 500, open_qty: 420, low: 20, cat: "Beverages" },
        I { name: "Red Chilli Powder 200g", hsn: "0904", unit: "PAC", sale: 72_00, buy: 55_00, gst: 500, open_qty: 420, low: 25, cat: "Spices" },
        I { name: "Turmeric Powder 200g", hsn: "0910", unit: "PAC", sale: 58_00, buy: 44_00, gst: 500, open_qty: 420, low: 25, cat: "Spices" },
        I { name: "Pure Ghee 1L", hsn: "0405", unit: "BTL", sale: 640_00, buy: 560_00, gst: 500, open_qty: 140, low: 8, cat: "Dairy" },
        I { name: "Fresh Paneer 1kg", hsn: "0406", unit: "KGS", sale: 380_00, buy: 320_00, gst: 0, open_qty: 320, low: 5, cat: "Dairy" },
        I { name: "Aerated Drink 750ml", hsn: "2202", unit: "BTL", sale: 45_00, buy: 30_00, gst: 4000, open_qty: 480, low: 24, cat: "Beverages" },
        I { name: "Dishwash Liquid 500ml", hsn: "3402", unit: "BTL", sale: 110_00, buy: 82_00, gst: 1800, open_qty: 420, low: 12, cat: "Household" },
    ];
    let start = days_back(today, 125);
    let mut item_rows = vec![];
    for i in &item_defs {
        let input = ItemInput {
            name: i.name.into(),
            item_type: "goods".into(),
            code: None,
            barcode: None,
            hsn_sac: Some(i.hsn.into()),
            unit_code: i.unit.into(),
            category: Some(i.cat.into()),
            sale_price: i.sale,
            sale_price_includes_tax: false,
            purchase_price: i.buy,
            purchase_price_includes_tax: false,
            mrp: Some(i.sale * 112 / 100 / 100 * 100),
            gst_rate: i.gst,
            cess_rate: 0,
            track_stock: true,
            track_batches: false,
            low_stock_qty: Some(i.low * 1000),
            description: None,
            opening_qty: i.open_qty * 1000,
            opening_rate: i.buy,
            opening_date: Some(start.iso()),
        };
        let created = match items::create(conn, business_id, user_id, &input) {
            Ok(x) => x,
            Err(DbError::Conflict(_)) => items::create(conn, business_id, user_id, &ItemInput { name: format!("{} (Sample)", i.name), ..input })?,
            Err(e) => return Err(e),
        };
        item_rows.push((created, i));
    }
    let delivery = items::create(
        conn,
        business_id,
        user_id,
        &ItemInput {
            name: "Home Delivery Charges".into(),
            item_type: "service".into(),
            code: None,
            barcode: None,
            hsn_sac: Some("996812".into()),
            unit_code: "NOS".into(),
            category: Some("Services".into()),
            sale_price: 50_00,
            sale_price_includes_tax: false,
            purchase_price: 0,
            purchase_price_includes_tax: false,
            mrp: None,
            gst_rate: 1800,
            cess_rate: 0,
            track_stock: false,
            track_batches: false,
            low_stock_qty: None,
            description: None,
            opening_qty: 0,
            opening_rate: 0,
            opening_date: None,
        },
    )
    .ok();

    let bank = banking::create_bank_account(
        conn,
        business_id,
        user_id,
        &BankAccountInput {
            display_name: "SBI Current Account".into(),
            bank_name: Some("State Bank of India".into()),
            account_number: Some("38912345678".into()),
            ifsc: Some("SBIN0000813".into()),
            holder_name: None,
            upi_id: Some("foodstore@sbi".into()),
            print_on_invoice: true,
            opening_balance: 8_00_000_00,
            opening_date: Some(start.iso()),
        },
    )?;

    let line = |item: &items::Item, def: &I, qty_units: i64, purchase: bool| LineInputDto {
        item_id: Some(item.id.clone()),
        item_name: item.name.clone(),
        hsn_sac: Some(def.hsn.into()),
        unit_code: def.unit.into(),
        qty: qty_units * 1000,
        unit_price: if purchase { def.buy } else { def.sale },
        price_includes_tax: false,
        discount_percent: 0,
        gst_rate: def.gst,
        cess_rate: 0,
        is_charge: false,
        batch_no: None,
        expiry_date: None,
    };
    let doc_input = |party: Option<String>, date: Date, lines: Vec<LineInputDto>| DocumentInput {
        party_id: party,
        party_name: None,
        place_of_supply: None,
        doc_date: date.iso(),
        due_date: None,
        ref_number: None,
        source_doc_id: None,
        lines,
        extra_discount_percent: 0,
        warehouse_id: None,
        round_off: true,
        notes: None,
        received: None,
    };

    let mut sum = DemoSummary { parties: customers.len() + suppliers.len(), items: item_rows.len() + 1, sales: 0, purchases: 0, payments: 0, expenses: 0 };

    // Purchases: restock every ~3 weeks.
    let mut purchase_ids = vec![];
    for week in 0..6u32 {
        let date = days_back(today, 120 - week * 21);
        for (si, sup) in suppliers.iter().enumerate() {
            let picks: Vec<usize> = match si {
                0 => vec![0],
                1 => vec![2, 8],
                2 => vec![5, 6, 7],
                3 => vec![1, 3, 4],
                _ => vec![10, 11, 9],
            };
            let lines = picks
                .iter()
                .map(|&ix| {
                    let (it, def) = &item_rows[ix];
                    line(it, def, rng.range(20, 60), true)
                })
                .collect();
            let mut d = doc_input(Some(sup.id.clone()), date, lines);
            d.ref_number = Some(format!("{}/{}", &sup.name[..3].to_uppercase(), 1000 + week * 7 + si as u32));
            let bill = documents::create(conn, business_id, user_id, "purchase_bill", &d)?;
            purchase_ids.push((bill.id, sup.id.clone(), bill.totals.grand_total, date));
            sum.purchases += 1;
        }
    }

    // Sales: 1–3 invoices most days.
    let mut invoices = vec![];
    for back in (0..=118u32).rev() {
        let date = days_back(today, back);
        let n = rng.range(0, 3);
        for _ in 0..n {
            let ci = rng.range(0, customers.len() as i64 - 1) as usize;
            let walk_in = rng.range(0, 4) == 0;
            let nlines = rng.range(1, 4);
            let mut lines = vec![];
            for _ in 0..nlines {
                let ix = rng.range(0, item_rows.len() as i64 - 1) as usize;
                if lines.iter().any(|l: &LineInputDto| l.item_id.as_deref() == Some(item_rows[ix].0.id.as_str())) {
                    continue;
                }
                let (it, def) = &item_rows[ix];
                let q = if def.sale > 1000_00 { rng.range(1, 4) } else { rng.range(2, 20) };
                let mut l = line(it, def, q, false);
                if rng.range(0, 5) == 0 {
                    l.discount_percent = 500;
                }
                lines.push(l);
            }
            if let (Some(d), true) = (&delivery, rng.range(0, 6) == 0) {
                lines.push(LineInputDto {
                    item_id: Some(d.id.clone()),
                    item_name: d.name.clone(),
                    hsn_sac: Some("996812".into()),
                    unit_code: "NOS".into(),
                    qty: 1000,
                    unit_price: 50_00,
                    price_includes_tax: false,
                    discount_percent: 0,
                    gst_rate: 1800,
                    cess_rate: 0,
                is_charge: false,
                batch_no: None,
                expiry_date: None,
                });
            }
            let mut input = doc_input(if walk_in { None } else { Some(customers[ci].id.clone()) }, date, lines);
            let pv = documents::preview(conn, business_id, "sale_invoice", &input)?;
            let total = pv.totals.grand_total;
            if walk_in {
                input.received = Some(ReceivedInput { amount: total, mode: if rng.range(0, 1) == 0 { "cash".into() } else { "upi".into() }, bank_account_id: Some(bank.account_id.clone()), reference: Some(format!("UPI{}", rng.range(100000, 999999))) });
                if input.received.as_ref().is_some_and(|r| r.mode == "cash") {
                    input.received.as_mut().unwrap().bank_account_id = None;
                    input.received.as_mut().unwrap().reference = None;
                }
            } else if rng.range(0, 2) == 0 {
                let part = if rng.range(0, 1) == 0 { total } else { (total / 2 / 100) * 100 };
                input.received = Some(ReceivedInput { amount: part, mode: "cash".into(), bank_account_id: None, reference: None });
            }
            if let Ok(inv) = documents::create(conn, business_id, user_id, "sale_invoice", &input) {
                if !walk_in {
                    invoices.push((inv.id, customers[ci].id.clone(), back));
                }
                sum.sales += 1;
            }
        }
    }

    // Customers settle older invoices by UPI / bank transfer.
    for c in &customers {
        let bal = parties::get(conn, business_id, &c.id)?.balance;
        if bal > 0 {
            let amount = (bal * 7 / 10 / 100) * 100;
            if amount > 0 {
                payments::record(
                    conn,
                    business_id,
                    user_id,
                    "in",
                    &PaymentInput {
                        party_id: c.id.clone(),
                        payment_date: days_back(today, rng.range(1, 10) as u32).iso(),
                        amount,
                        mode: if rng.range(0, 1) == 0 { "upi".into() } else { "bank_transfer".into() },
                        bank_account_id: Some(bank.account_id.clone()),
                        reference: Some(format!("UTR{}", rng.range(10_000_000, 99_999_999))),
                        notes: None,
                        allocations: vec![],
                    },
                )?;
                sum.payments += 1;
            }
        }
    }
    // Pay suppliers for most bills.
    for s in &suppliers {
        let owed = -parties::get(conn, business_id, &s.id)?.balance;
        if owed > 0 {
            let amount = (owed * 8 / 10 / 100) * 100;
            payments::record(
                conn,
                business_id,
                user_id,
                "out",
                &PaymentInput {
                    party_id: s.id.clone(),
                    payment_date: days_back(today, rng.range(2, 15) as u32).iso(),
                    amount,
                    mode: "bank_transfer".into(),
                    bank_account_id: Some(bank.account_id.clone()),
                    reference: Some(format!("NEFT{}", rng.range(100_000, 999_999))),
                    notes: None,
                    allocations: vec![],
                },
            )?;
            sum.payments += 1;
        }
    }

    // A sale return, a purchase return, estimates/orders/challan and one cancelled invoice.
    if let Some((inv_id, cust, back)) = invoices.iter().find(|(_, _, b)| *b > 20 && *b < 60).cloned() {
        let inv = documents::get(conn, business_id, &inv_id)?;
        if let Some(l) = inv.lines.first() {
            let mut ret = doc_input(Some(cust), days_back(today, back as u32 - 2), vec![LineInputDto {
                item_id: l.item_id.clone(),
                item_name: l.item_name.clone(),
                hsn_sac: l.hsn_sac.clone(),
                unit_code: l.unit_code.clone(),
                qty: 1000,
                unit_price: l.unit_price,
                price_includes_tax: l.price_includes_tax,
                discount_percent: 0,
                gst_rate: l.gst_rate,
                cess_rate: 0,
                is_charge: false,
                batch_no: None,
                expiry_date: None,
            }]);
            ret.source_doc_id = Some(inv_id.clone());
            ret.notes = Some("Damaged packet returned".into());
            let _ = documents::create(conn, business_id, user_id, "sale_return", &ret);
        }
    }
    if let Some((bill_id, sup, _, date)) = purchase_ids.get(6).cloned() {
        let bill = documents::get(conn, business_id, &bill_id)?;
        if let Some(l) = bill.lines.first() {
            let mut ret = doc_input(Some(sup), date.next_day().next_day(), vec![LineInputDto {
                item_id: l.item_id.clone(),
                item_name: l.item_name.clone(),
                hsn_sac: l.hsn_sac.clone(),
                unit_code: l.unit_code.clone(),
                qty: 2000,
                unit_price: l.unit_price,
                price_includes_tax: false,
                discount_percent: 0,
                gst_rate: l.gst_rate,
                cess_rate: 0,
                is_charge: false,
                batch_no: None,
                expiry_date: None,
            }]);
            ret.source_doc_id = Some(bill_id);
            ret.notes = Some("Short expiry — returned to supplier".into());
            let _ = documents::create(conn, business_id, user_id, "purchase_return", &ret);
        }
    }
    let (rice, rice_def) = &item_rows[0];
    let (oil, oil_def) = &item_rows[2];
    let est = documents::create(conn, business_id, user_id, "estimate", &doc_input(Some(customers[1].id.clone()), days_back(today, 9), vec![line(rice, rice_def, 10, false), line(oil, oil_def, 24, false)]))?;
    let mut conv = doc_input(Some(customers[1].id.clone()), days_back(today, 6), vec![line(rice, rice_def, 10, false), line(oil, oil_def, 24, false)]);
    conv.source_doc_id = Some(est.id);
    documents::create(conn, business_id, user_id, "sale_invoice", &conv)?;
    documents::create(conn, business_id, user_id, "estimate", &doc_input(Some(customers[2].id.clone()), days_back(today, 3), vec![line(&item_rows[3].0, item_rows[3].1, 50, false)]))?;
    documents::create(conn, business_id, user_id, "sale_order", &doc_input(Some(customers[3].id.clone()), days_back(today, 2), vec![line(&item_rows[5].0, item_rows[5].1, 30, false)]))?;
    documents::create(conn, business_id, user_id, "delivery_challan", &doc_input(Some(customers[5].id.clone()), days_back(today, 1), vec![line(&item_rows[1].0, item_rows[1].1, 40, false)]))?;
    documents::create(conn, business_id, user_id, "purchase_order", &doc_input(Some(suppliers[0].id.clone()), today, vec![line(rice, rice_def, 30, true)]))?;
    if let Some((id, _, _)) = invoices.iter().rev().nth(3) {
        let _ = documents::cancel(conn, business_id, user_id, id, "Entered twice by mistake");
    }

    // Monthly expenses and some other income.
    let exp = expenses::categories(conn, business_id, "expense", None, None)?;
    let inc = expenses::categories(conn, business_id, "other_income", None, None)?;
    let cat = |list: &[expenses::Category], name: &str| list.iter().find(|c| c.name == name).map(|c| c.id.clone());
    for m in 0..4u32 {
        let date = days_back(today, 110 - m * 30);
        let entries = [
            ("Rent", 25_000_00, 1800u32, "bank_transfer", "Shop rent"),
            ("Electricity", rng.range(3_500, 6_500) * 100, 0, "upi", "APSPDCL bill"),
            ("Salaries & Wages", 42_000_00, 0, "bank_transfer", "Staff salaries"),
            ("Transport & Freight", rng.range(2_000, 5_000) * 100, 500, "cash", "Lorry freight"),
            ("Telephone & Internet", 1_179_00, 1800, "upi", "Broadband"),
        ];
        for (name, amount, gst, mode, desc) in entries {
            if let Some(cid) = cat(&exp, name) {
                expenses::create(
                    conn,
                    business_id,
                    user_id,
                    &CashEntryInput {
                        entry_type: "expense".into(),
                        entry_date: date.iso(),
                        category_id: cid,
                        party_id: None,
                        party_name: None,
                        party_gstin: None,
                        description: Some(desc.into()),
                        amount,
                        amount_includes_tax: gst > 0,
                        gst_rate: gst,
                        mode: mode.into(),
                        bank_account_id: if mode == "cash" { None } else { Some(bank.account_id.clone()) },
                        reference: None,
                    },
                )?;
                sum.expenses += 1;
            }
        }
        if let Some(cid) = cat(&inc, "Interest Received") {
            expenses::create(
                conn,
                business_id,
                user_id,
                &CashEntryInput {
                    entry_type: "other_income".into(),
                    entry_date: days_back(today, 100 - m * 30).iso(),
                    category_id: cid,
                    party_id: None,
                    party_name: Some("State Bank of India".into()),
                    party_gstin: None,
                    description: Some("Savings interest".into()),
                    amount: rng.range(300, 900) * 100,
                    amount_includes_tax: false,
                    gst_rate: 0,
                    mode: "bank_transfer".into(),
                    bank_account_id: Some(bank.account_id.clone()),
                    reference: None,
                },
            )?;
        }
    }

    crate::settings::set(conn, business_id, user_id, "invoice_terms", "1. Goods once sold will not be taken back.\n2. Payment due within the agreed credit period.\n3. Subject to Vijayawada jurisdiction.")?;
    crate::settings::set(conn, business_id, user_id, "print_bank_account", &bank.account_id)?;
    conn.execute(
        "INSERT INTO business_settings (business_id, key, value) VALUES (?1, 'demo_seeded', ?2)",
        params![business_id, today.iso()],
    )?;
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::setup;
    use crate::{integrity, reports};

    #[test]
    fn sample_data_is_consistent() {
        let (conn, uid, bid) = setup();
        let s = seed(&conn, &bid, &uid).unwrap();
        assert!(s.sales > 50, "sales: {}", s.sales);
        assert!(s.purchases >= 20);
        assert!(integrity::check(&conn).unwrap().is_healthy());
        let bs = reports::balance_sheet(&conn, &bid, "2099-12-31").unwrap();
        assert!(bs.note.is_none(), "balance sheet balances after sample data");
        assert!(seed(&conn, &bid, &uid).is_err(), "only once");
    }
}
