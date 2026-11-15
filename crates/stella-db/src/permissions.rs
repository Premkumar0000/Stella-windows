//! Permission catalogue and built-in roles.
//!
//! Permissions control what an *employee* may do. They are never tied to the licence:
//! every installation has every feature.

use rusqlite::{params, Connection};

use crate::error::{DbError, Result};

/// (key, module, description). Keys are stable; never rename one that has shipped.
pub const CATALOGUE: &[(&str, &str, &str)] = &[
    ("business.view", "business", "View business profile"),
    ("business.edit", "business", "Edit business profile and settings"),
    ("users.manage", "users", "Add users and change their roles"),
    ("dashboard.view", "dashboard", "View dashboard"),
    ("dashboard.view_financials", "dashboard", "See cash, bank and profit figures on the dashboard"),
    ("parties.view", "parties", "View customers and suppliers"),
    ("parties.edit", "parties", "Add and edit customers and suppliers"),
    ("items.view", "items", "View items and stock"),
    ("items.edit", "items", "Add and edit items"),
    ("items.view_cost", "items", "See purchase prices and stock value"),
    ("inventory.adjust", "inventory", "Adjust stock"),
    ("sales.create", "sales", "Create invoices and other sale documents"),
    ("sales.view", "sales", "View sale documents"),
    ("sales.modify_posted", "sales", "Edit or cancel issued invoices"),
    ("purchases.create", "purchases", "Record purchases"),
    ("purchases.view", "purchases", "View purchases"),
    ("purchases.modify_posted", "purchases", "Edit or cancel recorded purchases"),
    ("payments.record", "payments", "Record payments in and out"),
    ("expenses.record", "expenses", "Record expenses and other income"),
    ("bank.view", "bank", "View cash and bank accounts"),
    ("bank.manage", "bank", "Add bank accounts, transfers and reconciliation"),
    ("accounting.journal", "accounting", "Post manual journal entries"),
    ("accounting.close_period", "accounting", "Close or reopen financial periods"),
    ("reports.view", "reports", "View business reports"),
    ("reports.view_profit", "reports", "View profit and loss and balance sheet"),
    ("gst.view", "gst", "View and export GST reports"),
    ("backup.create", "backup", "Create backups"),
    ("backup.restore", "backup", "Restore a backup (replaces data)"),
    ("audit.view", "audit", "View the audit log"),
];

pub const BUILTIN_ROLES: &[(&str, &str)] = &[
    ("owner", "Owner"),
    ("admin", "Administrator"),
    ("accountant", "Accountant"),
    ("manager", "Manager"),
    ("salesperson", "Salesperson"),
];

/// Default permissions for a built-in role. Owners and administrators can change copies later.
pub fn builtin_permissions(role: &str) -> Vec<&'static str> {
    let all = CATALOGUE.iter().map(|p| p.0);
    match role {
        "owner" => all.collect(),
        "admin" => all.filter(|k| *k != "backup.restore").collect(),
        "accountant" => all
            .filter(|k| !matches!(*k, "users.manage" | "business.edit" | "backup.restore"))
            .collect(),
        "manager" => all
            .filter(|k| {
                !matches!(
                    *k,
                    "users.manage"
                        | "business.edit"
                        | "backup.restore"
                        | "accounting.journal"
                        | "accounting.close_period"
                        | "audit.view"
                )
            })
            .collect(),
        "salesperson" => vec![
            "business.view",
            "dashboard.view",
            "parties.view",
            "parties.edit",
            "items.view",
            "sales.create",
            "sales.view",
            "payments.record",
        ],
        _ => vec![],
    }
}

/// Inserts new catalogue entries. Never deletes: old keys may be referenced by roles.
pub fn sync_catalogue(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare(
        "INSERT INTO permissions (key, module, description) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO UPDATE SET module = excluded.module, description = excluded.description",
    )?;
    for (k, m, d) in CATALOGUE {
        stmt.execute(params![k, m, d])?;
    }
    Ok(())
}

/// Permission keys held by `user_id` in `business_id`. Owner accounts hold everything.
pub fn user_permissions(conn: &Connection, user_id: &str, business_id: &str) -> Result<Vec<String>> {
    let is_owner: bool = conn
        .query_row("SELECT is_owner FROM users WHERE id = ?1 AND status = 'active'", [user_id], |r| r.get(0))
        .map_err(|_| DbError::PermissionDenied)?;
    if is_owner {
        return Ok(CATALOGUE.iter().map(|p| p.0.to_string()).collect());
    }
    let mut stmt = conn.prepare(
        "SELECT rp.permission_key FROM user_business_roles ubr
         JOIN role_permissions rp ON rp.role_id = ubr.role_id
         WHERE ubr.user_id = ?1 AND ubr.business_id = ?2
         ORDER BY rp.permission_key",
    )?;
    let rows = stmt.query_map(params![user_id, business_id], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn require(conn: &Connection, user_id: &str, business_id: &str, permission: &str) -> Result<()> {
    if user_permissions(conn, user_id, business_id)?.iter().any(|p| p == permission) {
        Ok(())
    } else {
        Err(DbError::PermissionDenied)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_keys_are_unique_and_roles_reference_real_keys() {
        let mut keys: Vec<_> = CATALOGUE.iter().map(|p| p.0).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), CATALOGUE.len());
        for (role, _) in BUILTIN_ROLES {
            for p in builtin_permissions(role) {
                assert!(keys.contains(&p), "{role} references unknown {p}");
            }
        }
        assert!(!builtin_permissions("salesperson").contains(&"sales.modify_posted"));
        assert!(!builtin_permissions("salesperson").contains(&"items.view_cost"));
    }
}
