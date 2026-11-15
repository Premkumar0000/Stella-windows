//! Products and services. Stock on hand is always the sum of stock movements.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::ledger::JournalLine;
use stella_core::units::{is_valid_hsn_sac, is_valid_unit};
use stella_core::{Paise, Qty};

use crate::audit::{self, AuditEvent};
use crate::common::{self, clean};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemInput {
    pub name: String,
    /// goods | service
    pub item_type: String,
    pub code: Option<String>,
    pub barcode: Option<String>,
    pub hsn_sac: Option<String>,
    pub unit_code: String,
    pub category: Option<String>,
    pub sale_price: i64,
    pub sale_price_includes_tax: bool,
    pub purchase_price: i64,
    pub purchase_price_includes_tax: bool,
    pub mrp: Option<i64>,
    /// Hundredths of a percent (18% = 1800).
    pub gst_rate: u32,
    pub cess_rate: u32,
    pub track_stock: bool,
    /// Require a batch number (with expiry) on every stock movement.
    #[serde(default)]
    pub track_batches: bool,
    /// Thousandths of a unit.
    pub low_stock_qty: Option<i64>,
    pub description: Option<String>,
    /// Create only. Thousandths of a unit.
    #[serde(default)]
    pub opening_qty: i64,
    /// Create only. Paise per unit.
    #[serde(default)]
    pub opening_rate: i64,
    pub opening_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemRow {
    pub id: String,
    pub name: String,
    pub item_type: String,
    pub code: Option<String>,
    pub unit_code: String,
    pub sale_price: i64,
    pub sale_price_includes_tax: bool,
    pub purchase_price: i64,
    pub gst_rate: u32,
    pub track_stock: bool,
    pub track_batches: bool,
    pub stock_qty: i64,
    pub low_stock_qty: Option<i64>,
    pub is_low: bool,
    pub barcode: Option<String>,
    pub hsn_sac: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub item_type: String,
    pub code: Option<String>,
    pub barcode: Option<String>,
    pub hsn_sac: Option<String>,
    pub unit_code: String,
    pub category: Option<String>,
    pub sale_price: i64,
    pub sale_price_includes_tax: bool,
    pub purchase_price: i64,
    pub purchase_price_includes_tax: bool,
    pub mrp: Option<i64>,
    pub gst_rate: u32,
    pub cess_rate: u32,
    pub track_stock: bool,
    pub track_batches: bool,
    pub low_stock_qty: Option<i64>,
    pub description: Option<String>,
    pub stock_qty: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StockMove {
    pub id: String,
    pub date: String,
    pub qty: i64,
    pub source_type: String,
    pub source_id: Option<String>,
    pub note: Option<String>,
}

struct Valid {
    name: String,
    code: Option<String>,
    barcode: Option<String>,
    hsn_sac: Option<String>,
    category: Option<String>,
    description: Option<String>,
    track_stock: bool,
    track_batches: bool,
}

fn validate(i: &ItemInput) -> Result<Valid> {
    let name = common::required_text(&i.name, "the item name", 120)?;
    if !matches!(i.item_type.as_str(), "goods" | "service") {
        return Err(DbError::Validation("Choose product or service".into()));
    }
    if !is_valid_unit(&i.unit_code) {
        return Err(DbError::Validation("Choose a unit".into()));
    }
    let hsn_sac = clean(&i.hsn_sac);
    if let Some(h) = &hsn_sac {
        if !is_valid_hsn_sac(h) {
            return Err(DbError::Validation("HSN/SAC must be 4, 6 or 8 digits".into()));
        }
    }
    common::non_negative(i.sale_price, "Sale price")?;
    common::non_negative(i.purchase_price, "Purchase price")?;
    if let Some(m) = i.mrp {
        common::non_negative(m, "MRP")?;
    }
    if i.gst_rate > 10_000 || i.cess_rate > 10_000 {
        return Err(DbError::Validation("Tax rate cannot be more than 100%".into()));
    }
    if let Some(l) = i.low_stock_qty {
        common::non_negative(l, "Low stock level")?;
    }
    let track_stock = i.track_stock && i.item_type == "goods";
    let track_batches = track_stock && i.track_batches;
    Ok(Valid {
        name,
        code: common::optional_text(&i.code, "Item code", 40)?,
        barcode: common::optional_text(&i.barcode, "Barcode", 64)?,
        hsn_sac,
        category: common::optional_text(&i.category, "Category", 60)?,
        description: common::optional_text(&i.description, "Description", 500)?,
        track_stock,
        track_batches,
    })
}

fn check_unique(conn: &Connection, business_id: &str, v: &Valid, except: Option<&str>) -> Result<()> {
    let name: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM items WHERE business_id = ?1 AND name = ?2 COLLATE NOCASE AND archived_at IS NULL AND id IS NOT ?3)",
        params![business_id, v.name, except],
        |r| r.get(0),
    )?;
    if name {
        return Err(DbError::Conflict(format!("An item named \"{}\" already exists", v.name)));
    }
    if let Some(code) = &v.code {
        let dup: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM items WHERE business_id = ?1 AND code = ?2 AND archived_at IS NULL AND id IS NOT ?3)",
            params![business_id, code, except],
            |r| r.get(0),
        )?;
        if dup {
            return Err(DbError::Conflict(format!("Item code \"{code}\" is already used")));
        }
    }
    Ok(())
}

pub fn create(conn: &Connection, business_id: &str, user_id: &str, i: &ItemInput) -> Result<Item> {
    let v = validate(i)?;
    if i.opening_qty < 0 || i.opening_rate < 0 {
        return Err(DbError::Validation("Opening stock cannot be negative".into()));
    }
    let tx = conn.unchecked_transaction()?;
    check_unique(&tx, business_id, &v, None)?;
    let id = new_id();
    tx.execute(
        "INSERT INTO items (id, business_id, name, item_type, code, barcode, hsn_sac, unit_code, category, sale_price,
            sale_price_includes_tax, purchase_price, purchase_price_includes_tax, mrp, gst_rate, cess_rate, track_stock,
            low_stock_qty, description, created_by, track_batches)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
        params![
            id, business_id, v.name, i.item_type, v.code, v.barcode, v.hsn_sac, i.unit_code, v.category, i.sale_price,
            i.sale_price_includes_tax, i.purchase_price, i.purchase_price_includes_tax, i.mrp, i.gst_rate, i.cess_rate,
            v.track_stock, i.low_stock_qty, v.description, user_id, v.track_batches
        ],
    )?;
    if v.track_stock && i.opening_qty > 0 {
        let date = match clean(&i.opening_date) {
            Some(d) => Date::parse_iso(&d)?,
            None => common::today(&tx)?,
        };
        let opening_batch: Option<String> = if v.track_batches {
            let bid_ = new_id();
            tx.execute(
                "INSERT INTO item_batches (id, business_id, item_id, batch_no) VALUES (?1, ?2, ?3, 'OPENING')",
                params![bid_, business_id, id],
            )?;
            Some(bid_)
        } else {
            None
        };
        tx.execute(
            "INSERT INTO stock_movements (id, business_id, item_id, movement_date, qty, unit_cost, source_type, source_id, created_by, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'opening', ?3, ?7, ?8)",
            params![new_id(), business_id, id, date.iso(), i.opening_qty, i.opening_rate, user_id, opening_batch],
        )?;
        let value = Qty(i.opening_qty).times(Paise(i.opening_rate))?;
        if !value.is_zero() {
            ledger::post(
                &tx,
                &NewEntry {
                    business_id,
                    entry_date: &date.iso(),
                    narration: Some("Opening stock"),
                    source_type: "item_opening",
                    source_id: Some(&id),
                    created_by: user_id,
                    lines: vec![
                        JournalLine { account: (ledger::account_id_by_key(&tx, business_id, "inventory")?, None), debit: value, credit: Paise::ZERO },
                        JournalLine { account: (ledger::account_id_by_key(&tx, business_id, "opening_equity")?, None), debit: Paise::ZERO, credit: value },
                    ],
                },
            )?;
        }
    }
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "item.create", entity_type: Some("item"), entity_id: Some(&id), details: None },
    )?;
    tx.commit()?;
    get(conn, business_id, &id)
}

pub fn update(conn: &Connection, business_id: &str, user_id: &str, id: &str, i: &ItemInput) -> Result<Item> {
    let v = validate(i)?;
    let tx = conn.unchecked_transaction()?;
    let existing = get(&tx, business_id, id)?;
    if existing.track_stock && !v.track_stock && existing.stock_qty != 0 {
        return Err(DbError::Validation("Bring stock to zero before turning off stock tracking".into()));
    }
    check_unique(&tx, business_id, &v, Some(id))?;
    tx.execute(
        "UPDATE items SET name = ?3, item_type = ?4, code = ?5, barcode = ?6, hsn_sac = ?7, unit_code = ?8, category = ?9,
            sale_price = ?10, sale_price_includes_tax = ?11, purchase_price = ?12, purchase_price_includes_tax = ?13,
            mrp = ?14, gst_rate = ?15, cess_rate = ?16, track_stock = ?17, low_stock_qty = ?18, description = ?19,
            track_batches = ?20, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND business_id = ?2",
        params![
            id, business_id, v.name, i.item_type, v.code, v.barcode, v.hsn_sac, i.unit_code, v.category, i.sale_price,
            i.sale_price_includes_tax, i.purchase_price, i.purchase_price_includes_tax, i.mrp, i.gst_rate, i.cess_rate,
            v.track_stock, i.low_stock_qty, v.description, v.track_batches
        ],
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "item.update", entity_type: Some("item"), entity_id: Some(id), details: None },
    )?;
    tx.commit()?;
    get(conn, business_id, id)
}

const STOCK_SQL: &str = "SELECT item_id, sum(qty) AS qty FROM stock_movements WHERE business_id = ?1 GROUP BY item_id";

pub fn list(conn: &Connection, business_id: &str, search: &str, low_only: bool, limit: i64, offset: i64) -> Result<Vec<ItemRow>> {
    let like = format!("%{}%", search.trim().replace('%', "").replace('_', ""));
    let sql = format!(
        "SELECT i.id, i.name, i.item_type, i.code, i.unit_code, i.sale_price, i.sale_price_includes_tax, i.purchase_price,
                i.gst_rate, i.track_stock, coalesce(s.qty, 0) AS qty, i.low_stock_qty, i.track_batches, i.barcode, i.hsn_sac
         FROM items i LEFT JOIN ({STOCK_SQL}) s ON s.item_id = i.id
         WHERE i.business_id = ?1 AND i.archived_at IS NULL
           AND (?2 = '%%' OR i.name LIKE ?2 OR i.code LIKE ?2 OR i.barcode = ?5)
           AND (?6 = 0 OR (i.track_stock = 1 AND i.low_stock_qty IS NOT NULL AND coalesce(s.qty, 0) <= i.low_stock_qty))
         ORDER BY i.name COLLATE NOCASE LIMIT ?3 OFFSET ?4"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(
        params![business_id, like, limit.clamp(1, 500), offset.max(0), search.trim(), low_only],
        |r| {
            let track: bool = r.get(9)?;
            let qty: i64 = r.get(10)?;
            let low: Option<i64> = r.get(11)?;
            Ok(ItemRow {
                id: r.get(0)?,
                name: r.get(1)?,
                item_type: r.get(2)?,
                code: r.get(3)?,
                unit_code: r.get(4)?,
                sale_price: r.get(5)?,
                sale_price_includes_tax: r.get(6)?,
                purchase_price: r.get(7)?,
                gst_rate: r.get(8)?,
                track_stock: track,
                stock_qty: qty,
                low_stock_qty: low,
                is_low: track && low.is_some_and(|l| qty <= l),
                track_batches: r.get(12)?,
                barcode: r.get(13)?,
                hsn_sac: r.get(14)?,
            })
        },
    )?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn get(conn: &Connection, business_id: &str, id: &str) -> Result<Item> {
    let sql = format!(
        "SELECT i.id, i.name, i.item_type, i.code, i.barcode, i.hsn_sac, i.unit_code, i.category, i.sale_price,
                i.sale_price_includes_tax, i.purchase_price, i.purchase_price_includes_tax, i.mrp, i.gst_rate, i.cess_rate,
                i.track_stock, i.low_stock_qty, i.description, coalesce(s.qty, 0), i.track_batches
         FROM items i LEFT JOIN ({STOCK_SQL}) s ON s.item_id = i.id
         WHERE i.business_id = ?1 AND i.id = ?2 AND i.archived_at IS NULL"
    );
    conn.query_row(&sql, params![business_id, id], |r| {
        Ok(Item {
            id: r.get(0)?,
            name: r.get(1)?,
            item_type: r.get(2)?,
            code: r.get(3)?,
            barcode: r.get(4)?,
            hsn_sac: r.get(5)?,
            unit_code: r.get(6)?,
            category: r.get(7)?,
            sale_price: r.get(8)?,
            sale_price_includes_tax: r.get(9)?,
            purchase_price: r.get(10)?,
            purchase_price_includes_tax: r.get(11)?,
            mrp: r.get(12)?,
            gst_rate: r.get(13)?,
            cess_rate: r.get(14)?,
            track_stock: r.get(15)?,
            low_stock_qty: r.get(16)?,
            description: r.get(17)?,
            stock_qty: r.get(18)?,
            track_batches: r.get(19)?,
        })
    })
    .optional()?
    .ok_or(DbError::NotFound)
}

/// Manual stock correction (damage, count difference). `qty` is signed, in thousandths.
pub fn adjust_stock(conn: &Connection, business_id: &str, user_id: &str, item_id: &str, qty: i64, date: &str, note: &str) -> Result<Item> {
    let item = get(conn, business_id, item_id)?;
    if !item.track_stock {
        return Err(DbError::Validation("Stock is not tracked for this item".into()));
    }
    if qty == 0 {
        return Err(DbError::Validation("Enter a quantity to add or remove".into()));
    }
    let note = common::required_text(note, "a reason", 200)?;
    let date = Date::parse_iso(date)?;
    let tx = conn.unchecked_transaction()?;
    let id = new_id();
    tx.execute(
        "INSERT INTO stock_movements (id, business_id, item_id, movement_date, qty, source_type, source_id, note, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, 'adjustment', ?1, ?6, ?7)",
        params![id, business_id, item_id, date.iso(), qty, note, user_id],
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "stock.adjust", entity_type: Some("item"), entity_id: Some(item_id), details: Some(&format!("qty={qty}")) },
    )?;
    tx.commit()?;
    get(conn, business_id, item_id)
}

pub fn movements(conn: &Connection, business_id: &str, item_id: &str, limit: i64) -> Result<Vec<StockMove>> {
    let mut stmt = conn.prepare(
        "SELECT id, movement_date, qty, source_type, source_id, note FROM stock_movements
         WHERE business_id = ?1 AND item_id = ?2 ORDER BY movement_date DESC, created_at DESC LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![business_id, item_id, limit.clamp(1, 500)], |r| {
        Ok(StockMove { id: r.get(0)?, date: r.get(1)?, qty: r.get(2)?, source_type: r.get(3)?, source_id: r.get(4)?, note: r.get(5)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Stock value at purchase price, and count of items at or below their low-stock level.
pub fn stock_summary(conn: &Connection, business_id: &str) -> Result<(i64, i64)> {
    let sql = format!(
        "SELECT coalesce(sum(CASE WHEN coalesce(s.qty, 0) > 0 THEN (coalesce(s.qty, 0) * i.purchase_price + 500) / 1000 ELSE 0 END), 0),
                coalesce(sum(CASE WHEN i.low_stock_qty IS NOT NULL AND coalesce(s.qty, 0) <= i.low_stock_qty THEN 1 ELSE 0 END), 0)
         FROM items i LEFT JOIN ({STOCK_SQL}) s ON s.item_id = i.id
         WHERE i.business_id = ?1 AND i.archived_at IS NULL AND i.track_stock = 1"
    );
    Ok(conn.query_row(&sql, [business_id], |r| Ok((r.get(0)?, r.get(1)?)))?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testutil::setup;

    pub fn rice() -> ItemInput {
        ItemInput {
            name: "Basmati Rice 1kg".into(),
            item_type: "goods".into(),
            code: Some("RICE1".into()),
            barcode: None,
            hsn_sac: Some("1006".into()),
            unit_code: "PCS".into(),
            category: Some("Grocery".into()),
            sale_price: 120_00,
            sale_price_includes_tax: false,
            purchase_price: 90_00,
            purchase_price_includes_tax: false,
            mrp: Some(150_00),
            gst_rate: 500,
            cess_rate: 0,
            track_stock: true,
            track_batches: false,
            low_stock_qty: Some(5_000),
            description: None,
            opening_qty: 20_000,
            opening_rate: 90_00,
            opening_date: None,
        }
    }

    #[test]
    fn create_with_opening_stock_and_adjust() {
        let (conn, uid, bid) = setup();
        let it = create(&conn, &bid, &uid, &rice()).unwrap();
        assert_eq!(it.stock_qty, 20_000);
        let inv = ledger::account_id_by_key(&conn, &bid, "inventory").unwrap();
        assert_eq!(ledger::account_balance(&conn, &bid, &inv).unwrap(), Paise(1_800_00));

        let it = adjust_stock(&conn, &bid, &uid, &it.id, -16_000, "2026-11-14", "Damaged").unwrap();
        assert_eq!(it.stock_qty, 4_000);
        let rows = list(&conn, &bid, "", true, 50, 0).unwrap();
        assert_eq!(rows.len(), 1, "now below low-stock level");
        assert!(rows[0].is_low);
        assert_eq!(movements(&conn, &bid, &it.id, 10).unwrap().len(), 2);
        assert_eq!(stock_summary(&conn, &bid).unwrap(), (360_00, 1));
    }

    #[test]
    fn validation_and_uniqueness() {
        let (conn, uid, bid) = setup();
        create(&conn, &bid, &uid, &rice()).unwrap();
        assert!(matches!(create(&conn, &bid, &uid, &rice()), Err(DbError::Conflict(_))));
        let mut bad = rice();
        bad.name = "Other".into();
        bad.code = None;
        bad.hsn_sac = Some("123".into());
        assert!(create(&conn, &bid, &uid, &bad).is_err());
        bad.hsn_sac = None;
        bad.unit_code = "kg".into();
        assert!(create(&conn, &bid, &uid, &bad).is_err());

        let mut svc = rice();
        svc.name = "Delivery".into();
        svc.code = None;
        svc.item_type = "service".into();
        svc.hsn_sac = Some("996812".into());
        let s = create(&conn, &bid, &uid, &svc).unwrap();
        assert!(!s.track_stock, "services never track stock");
        assert_eq!(s.stock_qty, 0);
    }
}
