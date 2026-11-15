//! Businesses (firms). Creating one seeds its chart of accounts, roles and first financial year.

use rusqlite::{params, Connection};
use stella_core::calendar::{financial_year_for, Date};
use stella_core::gst::state_by_code;
use stella_core::gstin::{gstin_state, validate_gstin};
use stella_core::ledger::DEFAULT_ACCOUNTS;

use crate::audit::{self, AuditEvent};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::permissions::{builtin_permissions, BUILTIN_ROLES};

#[derive(Debug, Clone, Default)]
pub struct NewBusiness {
    pub name: String,
    pub legal_name: Option<String>,
    /// "regular", "composition" or "unregistered"
    pub gst_registration: String,
    pub gstin: Option<String>,
    pub state_code: String,
    pub address_line1: Option<String>,
    pub address_line2: Option<String>,
    pub city: Option<String>,
    pub pincode: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub fy_start_month: u8,
    /// ISO date from which this business keeps books in Stella.
    pub books_start_date: String,
}

#[derive(Debug, Clone)]
pub struct BusinessSummary {
    pub id: String,
    pub name: String,
    pub gstin: Option<String>,
    pub gst_registration: String,
    pub state_code: String,
    pub current_fy_label: Option<String>,
}

fn clean(o: &Option<String>) -> Option<String> {
    o.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

struct Valid {
    name: String,
    legal_name: Option<String>,
    gstin: Option<String>,
    phone: Option<String>,
    email: Option<String>,
    pincode: Option<String>,
    books_start: Date,
}

fn validate(b: &NewBusiness) -> Result<Valid> {
    let name = b.name.trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Err(DbError::Validation("Enter a business name (up to 120 characters)".into()));
    }
    let state = state_by_code(&b.state_code).ok_or_else(|| DbError::Validation("Choose the business state".into()))?;
    if !state.active || matches!(state.code, "96" | "97") {
        return Err(DbError::Validation("Choose a current Indian state or UT".into()));
    }
    let gstin = match b.gst_registration.as_str() {
        "regular" | "composition" => {
            let raw = clean(&b.gstin).ok_or_else(|| DbError::Validation("Enter the GSTIN".into()))?;
            let g = validate_gstin(&raw)?;
            if gstin_state(&g) != state.code {
                return Err(DbError::Validation(format!(
                    "GSTIN state code {} does not match the selected state ({})",
                    gstin_state(&g),
                    state.code
                )));
            }
            Some(g)
        }
        "unregistered" => {
            if clean(&b.gstin).is_some() {
                return Err(DbError::Validation("Unregistered businesses do not have a GSTIN".into()));
            }
            None
        }
        _ => return Err(DbError::Validation("Choose a GST registration type".into())),
    };
    let pincode = clean(&b.pincode);
    if let Some(p) = &pincode {
        if p.len() != 6 || !p.chars().all(|c| c.is_ascii_digit()) || p.starts_with('0') {
            return Err(DbError::Validation("PIN code must be 6 digits".into()));
        }
    }
    let phone = clean(&b.phone).map(|p| p.replace([' ', '-'], ""));
    if let Some(p) = &phone {
        let digits = p.strip_prefix("+91").unwrap_or(p);
        if digits.len() != 10 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return Err(DbError::Validation("Phone must be a 10-digit Indian number".into()));
        }
    }
    let email = clean(&b.email);
    if let Some(e) = &email {
        let ok = e.len() <= 254 && e.split_once('@').is_some_and(|(u, d)| !u.is_empty() && d.contains('.'));
        if !ok {
            return Err(DbError::Validation("Email address is not valid".into()));
        }
    }
    if !(1..=12).contains(&b.fy_start_month) {
        return Err(DbError::Validation("Financial year start month is not valid".into()));
    }
    let books_start = Date::parse_iso(&b.books_start_date)?;
    Ok(Valid { name, legal_name: clean(&b.legal_name), gstin, phone, email, pincode, books_start })
}

pub fn create(conn: &Connection, created_by: &str, b: &NewBusiness) -> Result<BusinessSummary> {
    let v = validate(b)?;
    let fy = financial_year_for(v.books_start, b.fy_start_month)?;
    let id = new_id();

    let tx = conn.unchecked_transaction()?;
    if let Some(g) = &v.gstin {
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM businesses WHERE gstin = ?1 AND archived_at IS NULL)",
            [g],
            |r| r.get(0),
        )?;
        if exists {
            return Err(DbError::Conflict("A business with this GSTIN already exists".into()));
        }
    }
    tx.execute(
        "INSERT INTO businesses (id, name, legal_name, gst_registration, gstin, state_code, address_line1,
            address_line2, city, pincode, phone, email, fy_start_month, books_start_date, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            id,
            v.name,
            v.legal_name,
            b.gst_registration,
            v.gstin,
            b.state_code,
            clean(&b.address_line1),
            clean(&b.address_line2),
            clean(&b.city),
            v.pincode,
            v.phone,
            v.email,
            b.fy_start_month,
            v.books_start.iso(),
            created_by
        ],
    )?;

    {
        let mut acc = tx.prepare(
            "INSERT INTO accounts (id, business_id, code, name, kind, system_key, is_system) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
        )?;
        for a in DEFAULT_ACCOUNTS {
            acc.execute(params![new_id(), id, a.code, a.name, a.kind.as_str(), a.system_key])?;
        }
        let mut role = tx.prepare("INSERT INTO roles (id, business_id, name, builtin_key) VALUES (?1, ?2, ?3, ?4)")?;
        let mut grant = tx.prepare("INSERT INTO role_permissions (role_id, permission_key) VALUES (?1, ?2)")?;
        for (key, label) in BUILTIN_ROLES {
            let role_id = new_id();
            role.execute(params![role_id, id, label, key])?;
            for p in builtin_permissions(key) {
                grant.execute(params![role_id, p])?;
            }
            if *key == "owner" {
                tx.execute(
                    "INSERT INTO user_business_roles (user_id, business_id, role_id) VALUES (?1, ?2, ?3)",
                    params![created_by, id, role_id],
                )?;
            }
        }
    }
    tx.execute(
        "INSERT INTO financial_years (id, business_id, label, start_date, end_date) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![new_id(), id, fy.label(), fy.start.iso(), fy.end.iso()],
    )?;
    audit::append(
        &tx,
        &AuditEvent {
            user_id: Some(created_by),
            business_id: Some(&id),
            action: "business.create",
            entity_type: Some("business"),
            entity_id: Some(&id),
            details: None,
        },
    )?;
    tx.commit()?;

    Ok(BusinessSummary {
        id,
        name: v.name,
        gstin: v.gstin,
        gst_registration: b.gst_registration.clone(),
        state_code: b.state_code.clone(),
        current_fy_label: Some(fy.label()),
    })
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessProfile {
    pub id: String,
    pub name: String,
    pub legal_name: Option<String>,
    pub gst_registration: String,
    pub gstin: Option<String>,
    pub state_code: String,
    pub address_line1: Option<String>,
    pub address_line2: Option<String>,
    pub city: Option<String>,
    pub pincode: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
    pub fy_start_month: u8,
    pub books_start_date: String,
}

pub fn profile(conn: &Connection, business_id: &str) -> Result<BusinessProfile> {
    conn.query_row(
        "SELECT id, name, legal_name, gst_registration, gstin, state_code, address_line1, address_line2, city, pincode, phone,
                email, fy_start_month, books_start_date FROM businesses WHERE id = ?1",
        [business_id],
        |r| {
            Ok(BusinessProfile {
                id: r.get(0)?,
                name: r.get(1)?,
                legal_name: r.get(2)?,
                gst_registration: r.get(3)?,
                gstin: r.get(4)?,
                state_code: r.get(5)?,
                address_line1: r.get(6)?,
                address_line2: r.get(7)?,
                city: r.get(8)?,
                pincode: r.get(9)?,
                phone: r.get(10)?,
                email: r.get(11)?,
                fy_start_month: r.get(12)?,
                books_start_date: r.get(13)?,
            })
        },
    )
    .map_err(|_| DbError::NotFound)
}

/// Updates the business profile. Financial-year settings and the books start date are fixed once set,
/// because changing them would move existing records between years.
pub fn update(conn: &Connection, business_id: &str, user_id: &str, b: &NewBusiness) -> Result<BusinessProfile> {
    let current = profile(conn, business_id)?;
    let mut b = b.clone();
    b.fy_start_month = current.fy_start_month;
    b.books_start_date = current.books_start_date.clone();
    let v = validate(&b)?;
    let tx = conn.unchecked_transaction()?;
    if let Some(g) = &v.gstin {
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM businesses WHERE gstin = ?1 AND archived_at IS NULL AND id <> ?2)",
            params![g, business_id],
            |r| r.get(0),
        )?;
        if exists {
            return Err(DbError::Conflict("Another business already uses this GSTIN".into()));
        }
    }
    tx.execute(
        "UPDATE businesses SET name = ?2, legal_name = ?3, gst_registration = ?4, gstin = ?5, state_code = ?6, address_line1 = ?7,
            address_line2 = ?8, city = ?9, pincode = ?10, phone = ?11, email = ?12, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?1",
        params![
            business_id, v.name, v.legal_name, b.gst_registration, v.gstin, b.state_code, clean(&b.address_line1),
            clean(&b.address_line2), clean(&b.city), v.pincode, v.phone, v.email
        ],
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "business.update", entity_type: Some("business"), entity_id: Some(business_id), details: None },
    )?;
    tx.commit()?;
    profile(conn, business_id)
}

/// Businesses the user can open. Owners see all active businesses.
pub fn list_for_user(conn: &Connection, user_id: &str) -> Result<Vec<BusinessSummary>> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.name, b.gstin, b.gst_registration, b.state_code,
                (SELECT label FROM financial_years f WHERE f.business_id = b.id AND f.status = 'open'
                 ORDER BY f.start_date DESC LIMIT 1)
         FROM businesses b
         WHERE b.archived_at IS NULL
           AND ((SELECT is_owner FROM users WHERE id = ?1) = 1
                OR EXISTS (SELECT 1 FROM user_business_roles r WHERE r.user_id = ?1 AND r.business_id = b.id))
         ORDER BY b.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([user_id], |r| {
        Ok(BusinessSummary {
            id: r.get(0)?,
            name: r.get(1)?,
            gstin: r.get(2)?,
            gst_registration: r.get(3)?,
            state_code: r.get(4)?,
            current_fy_label: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::auth::create_owner;
    use crate::connection::open_in_memory;

    pub fn sample() -> NewBusiness {
        NewBusiness {
            name: "Sharma Traders".into(),
            gst_registration: "regular".into(),
            gstin: Some("27AAPFU0939F1ZV".into()),
            state_code: "27".into(),
            city: Some("Pune".into()),
            pincode: Some("411001".into()),
            phone: Some("98765 43210".into()),
            fy_start_month: 4,
            books_start_date: "2026-11-14".into(),
            ..Default::default()
        }
    }

    #[test]
    fn create_seeds_accounts_roles_and_fy() {
        let conn = open_in_memory().unwrap();
        let owner = create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        let b = create(&conn, &owner.id, &sample()).unwrap();
        assert_eq!(b.current_fy_label.as_deref(), Some("2026-27"));

        let n: i64 = conn.query_row("SELECT count(*) FROM accounts WHERE business_id = ?1", [&b.id], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, DEFAULT_ACCOUNTS.len());
        let roles: i64 = conn.query_row("SELECT count(*) FROM roles WHERE business_id = ?1", [&b.id], |r| r.get(0)).unwrap();
        assert_eq!(roles, 5);
        let phone: String = conn.query_row("SELECT phone FROM businesses", [], |r| r.get(0)).unwrap();
        assert_eq!(phone, "9876543210");

        assert_eq!(list_for_user(&conn, &owner.id).unwrap().len(), 1);
        assert!(matches!(create(&conn, &owner.id, &sample()), Err(DbError::Conflict(_))), "duplicate GSTIN");
    }

    #[test]
    fn validation() {
        let conn = open_in_memory().unwrap();
        let owner = create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();

        let mut b = sample();
        b.state_code = "29".into();
        assert!(create(&conn, &owner.id, &b).is_err(), "GSTIN state mismatch");

        let mut b = sample();
        b.gstin = Some("27AAPFU0939F1ZX".into());
        assert!(create(&conn, &owner.id, &b).is_err(), "bad checksum");

        let mut b = sample();
        b.gst_registration = "unregistered".into();
        assert!(create(&conn, &owner.id, &b).is_err(), "unregistered with GSTIN");
        b.gstin = None;
        assert!(create(&conn, &owner.id, &b).is_ok());

        let mut b = sample();
        b.gstin = None;
        b.gst_registration = "unregistered".into();
        b.pincode = Some("12345".into());
        assert!(create(&conn, &owner.id, &b).is_err());
        b.pincode = None;
        b.email = Some("not-an-email".into());
        assert!(create(&conn, &owner.id, &b).is_err());
        b.email = None;
        b.state_code = "96".into();
        assert!(create(&conn, &owner.id, &b).is_err());
    }
}
