//! Godowns (warehouses), stock transfers between them, batches and expiry.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use stella_core::calendar::Date;

use crate::audit::{self, AuditEvent};
use crate::common;
use crate::error::{DbError, Result};
use crate::ids::new_id;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Warehouse {
    pub id: String,
    pub name: String,
    pub address: Option<String>,
    pub is_default: bool,
    pub item_count: i64,
    pub stock_value: i64,
}

/// Every business has a default godown; stock recorded without a godown belongs to it.
pub fn default_warehouse(conn: &Connection, business_id: &str) -> Result<String> {
    if let Some(id) = conn
        .query_row("SELECT id FROM warehouses WHERE business_id = ?1 AND is_default = 1", [business_id], |r| r.get(0))
        .optional()?
    {
        return Ok(id);
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO warehouses (id, business_id, name, is_default) VALUES (?1, ?2, 'Main Godown', 1)",
        params![id, business_id],
    )?;
    Ok(id)
}

const WH_STOCK: &str = "SELECT coalesce(m.warehouse_id, ?2) AS wh, m.item_id, sum(m.qty) AS qty
     FROM stock_movements m WHERE m.business_id = ?1 GROUP BY 1, 2";

pub fn list(conn: &Connection, business_id: &str) -> Result<Vec<Warehouse>> {
    let def = default_warehouse(conn, business_id)?;
    let sql = format!(
        "SELECT w.id, w.name, w.address, w.is_default,
                coalesce((SELECT count(*) FROM ({WH_STOCK}) s WHERE s.wh = w.id AND s.qty > 0), 0),
                coalesce((SELECT sum((s.qty * i.purchase_price + 500) / 1000) FROM ({WH_STOCK}) s JOIN items i ON i.id = s.item_id
                          WHERE s.wh = w.id AND s.qty > 0), 0)
         FROM warehouses w WHERE w.business_id = ?1 AND w.archived_at IS NULL ORDER BY w.is_default DESC, w.name"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![business_id, def], |r| {
        Ok(Warehouse { id: r.get(0)?, name: r.get(1)?, address: r.get(2)?, is_default: r.get(3)?, item_count: r.get(4)?, stock_value: r.get(5)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn create(conn: &Connection, business_id: &str, user_id: &str, name: &str, address: Option<&str>) -> Result<Warehouse> {
    default_warehouse(conn, business_id)?;
    let name = common::required_text(name, "a godown name", 60)?;
    let dup: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM warehouses WHERE business_id = ?1 AND name = ?2 COLLATE NOCASE AND archived_at IS NULL)",
        params![business_id, name],
        |r| r.get(0),
    )?;
    if dup {
        return Err(DbError::Conflict("A godown with this name exists".into()));
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO warehouses (id, business_id, name, address) VALUES (?1, ?2, ?3, ?4)",
        params![id, business_id, name, address.map(str::trim).filter(|a| !a.is_empty())],
    )?;
    audit::append(conn, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "warehouse.create", entity_type: Some("warehouse"), entity_id: Some(&id), details: None })?;
    list(conn, business_id)?.into_iter().find(|w| w.id == id).ok_or(DbError::NotFound)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WarehouseStock {
    pub warehouse_id: String,
    pub warehouse_name: String,
    pub qty: i64,
}

pub fn item_by_warehouse(conn: &Connection, business_id: &str, item_id: &str) -> Result<Vec<WarehouseStock>> {
    let def = default_warehouse(conn, business_id)?;
    let mut stmt = conn.prepare(
        "SELECT w.id, w.name, coalesce((SELECT sum(qty) FROM stock_movements m
                 WHERE m.business_id = ?1 AND m.item_id = ?3 AND coalesce(m.warehouse_id, ?2) = w.id), 0)
         FROM warehouses w WHERE w.business_id = ?1 AND w.archived_at IS NULL ORDER BY w.is_default DESC, w.name",
    )?;
    let rows = stmt.query_map(params![business_id, def, item_id], |r| Ok(WarehouseStock { warehouse_id: r.get(0)?, warehouse_name: r.get(1)?, qty: r.get(2)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Moves stock of one item from one godown to another (two linked movements).
pub fn transfer(
    conn: &Connection,
    business_id: &str,
    user_id: &str,
    item_id: &str,
    qty: i64,
    from: &str,
    to: &str,
    date: &str,
    batch_id: Option<&str>,
) -> Result<()> {
    if from == to {
        return Err(DbError::Validation("Choose two different godowns".into()));
    }
    if qty <= 0 {
        return Err(DbError::Validation("Enter a quantity to move".into()));
    }
    let date = Date::parse_iso(date)?;
    let def = default_warehouse(conn, business_id)?;
    for w in [from, to] {
        let ok: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM warehouses WHERE id = ?1 AND business_id = ?2)", params![w, business_id], |r| r.get(0))?;
        if !ok {
            return Err(DbError::Validation("Choose a valid godown".into()));
        }
    }
    let track: bool = conn
        .query_row("SELECT track_stock FROM items WHERE id = ?1 AND business_id = ?2", params![item_id, business_id], |r| r.get(0))
        .optional()?
        .ok_or(DbError::NotFound)?;
    if !track {
        return Err(DbError::Validation("Stock is not tracked for this item".into()));
    }
    let available: i64 = conn.query_row(
        "SELECT coalesce(sum(qty), 0) FROM stock_movements WHERE business_id = ?1 AND item_id = ?2 AND coalesce(warehouse_id, ?3) = ?4",
        params![business_id, item_id, def, from],
        |r| r.get(0),
    )?;
    if qty > available {
        return Err(DbError::Validation("Not enough stock in that godown".into()));
    }
    let tx = conn.unchecked_transaction()?;
    let tid = new_id();
    for (wh, q) in [(from, -qty), (to, qty)] {
        tx.execute(
            "INSERT INTO stock_movements (id, business_id, item_id, movement_date, qty, source_type, source_id, note, created_by, warehouse_id, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, 'transfer', ?6, 'Godown transfer', ?7, ?8, ?9)",
            params![new_id(), business_id, item_id, date.iso(), q, tid, user_id, wh, batch_id],
        )?;
    }
    audit::append(&tx, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "stock.transfer", entity_type: Some("item"), entity_id: Some(item_id), details: Some(&format!("qty={qty}")) })?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    pub id: String,
    pub batch_no: String,
    pub expiry_date: Option<String>,
    pub qty: i64,
}

pub fn batches(conn: &Connection, business_id: &str, item_id: &str) -> Result<Vec<Batch>> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.batch_no, b.expiry_date, coalesce((SELECT sum(qty) FROM stock_movements m WHERE m.batch_id = b.id), 0)
         FROM item_batches b WHERE b.business_id = ?1 AND b.item_id = ?2
         ORDER BY CASE WHEN b.expiry_date IS NULL THEN 1 ELSE 0 END, b.expiry_date, b.batch_no",
    )?;
    let rows = stmt.query_map(params![business_id, item_id], |r| Ok(Batch { id: r.get(0)?, batch_no: r.get(1)?, expiry_date: r.get(2)?, qty: r.get(3)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::{self, tests::{doc, line}};
    use crate::items::{self, tests::rice};
    use crate::parties::{self, tests::customer};
    use crate::testutil::setup;

    #[test]
    fn godowns_and_transfers() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap(); // 20 units in default godown
        let main = default_warehouse(&conn, &bid).unwrap();
        let shop = create(&conn, &bid, &uid, "Shop counter", None).unwrap();
        transfer(&conn, &bid, &uid, &it.id, 8_000, &main, &shop.id, "2026-11-14", None).unwrap();
        assert!(transfer(&conn, &bid, &uid, &it.id, 50_000, &main, &shop.id, "2026-11-14", None).is_err(), "not enough stock");
        let by = item_by_warehouse(&conn, &bid, &it.id).unwrap();
        assert_eq!(by.iter().find(|w| w.warehouse_id == main).unwrap().qty, 12_000);
        assert_eq!(by.iter().find(|w| w.warehouse_id == shop.id).unwrap().qty, 8_000);
        assert_eq!(items::get(&conn, &bid, &it.id).unwrap().stock_qty, 20_000, "total unchanged");

        // Selling from the shop godown reduces only that godown.
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let mut d = doc(Some(p.id), vec![line(&it.id, 3_000, 120_00)]);
        d.warehouse_id = Some(shop.id.clone());
        documents::create(&conn, &bid, &uid, "sale_invoice", &d).unwrap();
        let by = item_by_warehouse(&conn, &bid, &it.id).unwrap();
        assert_eq!(by.iter().find(|w| w.warehouse_id == shop.id).unwrap().qty, 5_000);
        assert_eq!(list(&conn, &bid).unwrap().len(), 2);
    }

    #[test]
    fn batches_and_expiry() {
        let (conn, uid, bid) = setup();
        let mut i = rice();
        i.track_batches = true;
        let it = items::create(&conn, &bid, &uid, &i).unwrap();
        let mut s = customer("Supplier");
        s.party_type = "supplier".into();
        let s = parties::create(&conn, &bid, &uid, &s).unwrap();
        let mut l = line(&it.id, 10_000, 90_00);
        assert!(documents::create(&conn, &bid, &uid, "purchase_bill", &doc(Some(s.id.clone()), vec![l.clone()])).is_err(), "batch required");
        l.batch_no = Some("B-2611".into());
        l.expiry_date = Some("2027-05-31".into());
        documents::create(&conn, &bid, &uid, "purchase_bill", &doc(Some(s.id), vec![l])).unwrap();
        let bs = batches(&conn, &bid, &it.id).unwrap();
        assert_eq!(bs.len(), 2, "OPENING + B-2611");
        assert_eq!(bs.iter().find(|b| b.batch_no == "B-2611").unwrap().qty, 10_000);

        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let mut sl = line(&it.id, 4_000, 120_00);
        sl.batch_no = Some("NOPE".into());
        assert!(documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id.clone()), vec![sl.clone()])).is_err());
        sl.batch_no = Some("B-2611".into());
        let inv = documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id), vec![sl])).unwrap();
        assert_eq!(inv.lines[0].batch_no.as_deref(), Some("B-2611"));
        assert_eq!(batches(&conn, &bid, &it.id).unwrap().iter().find(|b| b.batch_no == "B-2611").unwrap().qty, 6_000);
    }
}
