//! Customers and suppliers. Balances come from the ledger, never from a stored field.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::gst::state_by_code;
use stella_core::gstin::{gstin_state, validate_gstin};
use stella_core::ledger::JournalLine;
use stella_core::Paise;

use crate::audit::{self, AuditEvent};
use crate::common::{self, clean};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartyInput {
    pub name: String,
    /// customer | supplier | both
    pub party_type: String,
    /// registered | composition | unregistered | consumer | overseas | sez
    pub gst_treatment: String,
    pub gstin: Option<String>,
    pub state_code: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub credit_limit: Option<i64>,
    pub credit_days: Option<i64>,
    /// Paise. Positive: they owe you (receivable). Negative: you owe them (payable). Create only.
    #[serde(default)]
    pub opening_balance: i64,
    pub opening_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyRow {
    pub id: String,
    pub name: String,
    pub party_type: String,
    pub phone: Option<String>,
    pub gstin: Option<String>,
    /// Positive: receivable from them; negative: payable to them.
    pub balance: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Party {
    pub id: String,
    pub name: String,
    pub party_type: String,
    pub gst_treatment: String,
    pub gstin: Option<String>,
    pub state_code: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub billing_address: Option<String>,
    pub shipping_address: Option<String>,
    pub credit_limit: Option<i64>,
    pub credit_days: Option<i64>,
    pub balance: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartyTxn {
    pub id: String,
    pub kind: String,
    pub number: String,
    pub date: String,
    pub amount: i64,
    pub status: String,
}

struct Valid {
    name: String,
    gstin: Option<String>,
    state_code: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    billing_address: Option<String>,
    shipping_address: Option<String>,
}

fn validate(p: &PartyInput) -> Result<Valid> {
    let name = common::required_text(&p.name, "the party name", 120)?;
    if !matches!(p.party_type.as_str(), "customer" | "supplier" | "both") {
        return Err(DbError::Validation("Choose customer, supplier or both".into()));
    }
    let (gstin, mut state_code) = match p.gst_treatment.as_str() {
        "registered" | "composition" | "sez" => {
            let raw = clean(&p.gstin).ok_or_else(|| DbError::Validation("Enter the party's GSTIN".into()))?;
            let g = validate_gstin(&raw)?;
            let st = gstin_state(&g).to_string();
            (Some(g), Some(st))
        }
        "unregistered" | "consumer" => {
            if clean(&p.gstin).is_some() {
                return Err(DbError::Validation("Unregistered parties do not have a GSTIN".into()));
            }
            (None, clean(&p.state_code))
        }
        "overseas" => (None, Some("96".to_string())),
        _ => return Err(DbError::Validation("Choose the party's GST type".into())),
    };
    if let (Some(given), Some(from_gstin)) = (clean(&p.state_code), &state_code) {
        if gstin.is_some() && &given != from_gstin {
            return Err(DbError::Validation("State does not match the GSTIN".into()));
        }
    }
    if let Some(s) = &state_code {
        let st = state_by_code(s).ok_or_else(|| DbError::Validation("Choose a valid state".into()))?;
        if !st.active {
            return Err(DbError::Validation("Choose a current state".into()));
        }
    } else {
        state_code = None;
    }
    if let Some(l) = p.credit_limit {
        common::non_negative(l, "Credit limit")?;
    }
    if let Some(d) = p.credit_days {
        if !(0..=3650).contains(&d) {
            return Err(DbError::Validation("Credit period must be 0–3650 days".into()));
        }
    }
    Ok(Valid {
        name,
        gstin,
        state_code,
        phone: common::phone(&p.phone)?,
        email: common::email(&p.email)?,
        billing_address: common::optional_text(&p.billing_address, "Billing address", 300)?,
        shipping_address: common::optional_text(&p.shipping_address, "Shipping address", 300)?,
    })
}

fn name_taken(conn: &Connection, business_id: &str, name: &str, except: Option<&str>) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM parties WHERE business_id = ?1 AND name = ?2 COLLATE NOCASE
                        AND archived_at IS NULL AND id IS NOT ?3)",
        params![business_id, name, except],
        |r| r.get(0),
    )?)
}

pub fn create(conn: &Connection, business_id: &str, user_id: &str, p: &PartyInput) -> Result<Party> {
    let v = validate(p)?;
    let tx = conn.unchecked_transaction()?;
    if name_taken(&tx, business_id, &v.name, None)? {
        return Err(DbError::Conflict(format!("A party named \"{}\" already exists", v.name)));
    }
    let id = new_id();
    tx.execute(
        "INSERT INTO parties (id, business_id, name, party_type, gst_treatment, gstin, state_code, phone, email,
            billing_address, shipping_address, credit_limit, credit_days, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            id, business_id, v.name, p.party_type, p.gst_treatment, v.gstin, v.state_code, v.phone, v.email,
            v.billing_address, v.shipping_address, p.credit_limit, p.credit_days, user_id
        ],
    )?;
    if p.opening_balance != 0 {
        let date = match clean(&p.opening_date) {
            Some(d) => Date::parse_iso(&d)?,
            None => common::today(&tx)?,
        };
        let amt = Paise(p.opening_balance.abs());
        let (party_acc, equity) = if p.opening_balance > 0 {
            (ledger::account_id_by_key(&tx, business_id, "receivable")?, ledger::account_id_by_key(&tx, business_id, "opening_equity")?)
        } else {
            (ledger::account_id_by_key(&tx, business_id, "payable")?, ledger::account_id_by_key(&tx, business_id, "opening_equity")?)
        };
        let party_line = |dr: bool| JournalLine {
            account: (party_acc.clone(), Some(id.clone())),
            debit: if dr { amt } else { Paise::ZERO },
            credit: if dr { Paise::ZERO } else { amt },
        };
        let eq_line = |dr: bool| JournalLine {
            account: (equity.clone(), None),
            debit: if dr { amt } else { Paise::ZERO },
            credit: if dr { Paise::ZERO } else { amt },
        };
        let receivable = p.opening_balance > 0;
        ledger::post(
            &tx,
            &NewEntry {
                business_id,
                entry_date: &date.iso(),
                narration: Some("Opening balance"),
                source_type: "party_opening",
                source_id: Some(&id),
                created_by: user_id,
                lines: vec![party_line(receivable), eq_line(!receivable)],
            },
        )?;
    }
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "party.create", entity_type: Some("party"), entity_id: Some(&id), details: None },
    )?;
    tx.commit()?;
    get(conn, business_id, &id)
}

pub fn update(conn: &Connection, business_id: &str, user_id: &str, id: &str, p: &PartyInput) -> Result<Party> {
    let v = validate(p)?;
    let tx = conn.unchecked_transaction()?;
    common::ensure_party_in_business(&tx, business_id, id)?;
    if name_taken(&tx, business_id, &v.name, Some(id))? {
        return Err(DbError::Conflict(format!("A party named \"{}\" already exists", v.name)));
    }
    tx.execute(
        "UPDATE parties SET name = ?3, party_type = ?4, gst_treatment = ?5, gstin = ?6, state_code = ?7, phone = ?8,
            email = ?9, billing_address = ?10, shipping_address = ?11, credit_limit = ?12, credit_days = ?13,
            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1 AND business_id = ?2",
        params![
            id, business_id, v.name, p.party_type, p.gst_treatment, v.gstin, v.state_code, v.phone, v.email,
            v.billing_address, v.shipping_address, p.credit_limit, p.credit_days
        ],
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "party.update", entity_type: Some("party"), entity_id: Some(id), details: None },
    )?;
    tx.commit()?;
    get(conn, business_id, id)
}

/// Ledger balance per party across receivable and payable: debits − credits.
/// Positive = they owe you; negative = you owe them.
pub(crate) const BALANCE_SQL: &str = "SELECT l.party_id AS party_id, sum(l.debit - l.credit) AS bal
     FROM journal_lines l JOIN accounts a ON a.id = l.account_id
     WHERE l.business_id = ?1 AND l.party_id IS NOT NULL AND a.system_key IN ('receivable', 'payable')
     GROUP BY l.party_id";

pub fn list(conn: &Connection, business_id: &str, search: &str, limit: i64, offset: i64) -> Result<Vec<PartyRow>> {
    let like = format!("%{}%", search.trim().replace('%', "").replace('_', ""));
    let sql = format!(
        "SELECT p.id, p.name, p.party_type, p.phone, p.gstin, coalesce(b.bal, 0)
         FROM parties p LEFT JOIN ({BALANCE_SQL}) b ON b.party_id = p.id
         WHERE p.business_id = ?1 AND p.archived_at IS NULL
           AND (?2 = '%%' OR p.name LIKE ?2 OR p.phone LIKE ?2 OR p.gstin LIKE ?2)
         ORDER BY p.name COLLATE NOCASE LIMIT ?3 OFFSET ?4"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![business_id, like, limit.clamp(1, 500), offset.max(0)], |r| {
        Ok(PartyRow { id: r.get(0)?, name: r.get(1)?, party_type: r.get(2)?, phone: r.get(3)?, gstin: r.get(4)?, balance: r.get(5)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn get(conn: &Connection, business_id: &str, id: &str) -> Result<Party> {
    let sql = format!(
        "SELECT p.id, p.name, p.party_type, p.gst_treatment, p.gstin, p.state_code, p.phone, p.email,
                p.billing_address, p.shipping_address, p.credit_limit, p.credit_days, coalesce(b.bal, 0)
         FROM parties p LEFT JOIN ({BALANCE_SQL}) b ON b.party_id = p.id
         WHERE p.business_id = ?1 AND p.id = ?2 AND p.archived_at IS NULL"
    );
    conn.query_row(&sql, params![business_id, id], |r| {
        Ok(Party {
            id: r.get(0)?,
            name: r.get(1)?,
            party_type: r.get(2)?,
            gst_treatment: r.get(3)?,
            gstin: r.get(4)?,
            state_code: r.get(5)?,
            phone: r.get(6)?,
            email: r.get(7)?,
            billing_address: r.get(8)?,
            shipping_address: r.get(9)?,
            credit_limit: r.get(10)?,
            credit_days: r.get(11)?,
            balance: r.get(12)?,
        })
    })
    .optional()?
    .ok_or(DbError::NotFound)
}

pub fn transactions(conn: &Connection, business_id: &str, party_id: &str, limit: i64) -> Result<Vec<PartyTxn>> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, number, date, amount, status FROM (
            SELECT id, doc_type AS kind, doc_number AS number, doc_date AS date, grand_total AS amount, status, created_at
            FROM documents WHERE business_id = ?1 AND party_id = ?2
            UNION ALL
            SELECT id, 'payment_' || direction, receipt_number, payment_date, amount, 'recorded', created_at
            FROM payments WHERE business_id = ?1 AND party_id = ?2
         ) ORDER BY date DESC, created_at DESC LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![business_id, party_id, limit.clamp(1, 500)], |r| {
        Ok(PartyTxn { id: r.get(0)?, kind: r.get(1)?, number: r.get(2)?, date: r.get(3)?, amount: r.get(4)?, status: r.get(5)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testutil::setup;

    pub fn customer(name: &str) -> PartyInput {
        PartyInput {
            name: name.into(),
            party_type: "customer".into(),
            gst_treatment: "unregistered".into(),
            gstin: None,
            state_code: Some("27".into()),
            phone: Some("9876543210".into()),
            email: None,
            billing_address: None,
            shipping_address: None,
            credit_limit: None,
            credit_days: Some(30),
            opening_balance: 0,
            opening_date: None,
        }
    }

    #[test]
    fn create_list_update_with_opening_balance() {
        let (conn, uid, bid) = setup();
        let mut c = customer("Anil Stores");
        c.opening_balance = 1_500_00;
        let p = create(&conn, &bid, &uid, &c).unwrap();
        assert_eq!(p.balance, 1_500_00);

        let mut s = customer("Bharat Supplies");
        s.party_type = "supplier".into();
        s.opening_balance = -700_00;
        let s = create(&conn, &bid, &uid, &s).unwrap();
        assert_eq!(s.balance, -700_00);

        assert!(matches!(create(&conn, &bid, &uid, &customer("anil stores")), Err(DbError::Conflict(_))));
        let rows = list(&conn, &bid, "anil", 50, 0).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(list(&conn, &bid, "", 50, 0).unwrap().len(), 2);

        let mut upd = customer("Anil General Stores");
        upd.phone = None;
        let p2 = update(&conn, &bid, &uid, &p.id, &upd).unwrap();
        assert_eq!(p2.name, "Anil General Stores");
        assert_eq!(p2.balance, 1_500_00, "editing details never changes the balance");
        assert!(crate::integrity::check(&conn).unwrap().is_healthy());
    }

    #[test]
    fn gst_rules() {
        let (conn, uid, bid) = setup();
        let mut c = customer("GST Party");
        c.gst_treatment = "registered".into();
        assert!(create(&conn, &bid, &uid, &c).is_err(), "GSTIN required");
        c.gstin = Some("29ABCDE1234F1ZW".into());
        c.state_code = None;
        let p = create(&conn, &bid, &uid, &c).unwrap();
        assert_eq!(p.state_code.as_deref(), Some("29"), "state comes from GSTIN");

        let mut bad = customer("Mismatch");
        bad.gst_treatment = "registered".into();
        bad.gstin = Some("29ABCDE1234F1ZW".into());
        bad.state_code = Some("27".into());
        assert!(create(&conn, &bid, &uid, &bad).is_err());
    }
}
