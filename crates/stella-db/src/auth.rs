//! Local accounts: Argon2id password and PIN hashing, login throttling.

use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};
use rusqlite::{params, Connection, OptionalExtension};

use crate::audit::{self, AuditEvent};
use crate::error::{DbError, Result};
use crate::ids::new_id;

/// Failed attempts allowed before lockouts start.
pub const FREE_ATTEMPTS: i64 = 5;
/// First lockout in seconds; doubles each further failure, capped at [`MAX_LOCK_SECS`].
pub const BASE_LOCK_SECS: i64 = 30;
pub const MAX_LOCK_SECS: i64 = 15 * 60;

fn hasher() -> Argon2<'static> {
    // 64 MiB, 3 passes, 1 lane ≈ 0.2–0.4 s on a typical desktop. Lighter in tests only.
    #[cfg(not(test))]
    let params = Params::new(64 * 1024, 3, 1, None).expect("valid argon2 params");
    #[cfg(test)]
    let params = Params::new(1024, 1, 1, None).expect("valid argon2 params");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub fn hash_secret(secret: &str) -> Result<String> {
    hasher()
        .hash_password(secret.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| DbError::Crypto(e.to_string()))
}

fn verify_secret(secret: &str, phc: &str) -> bool {
    match PasswordHash::new(phc) {
        Ok(parsed) => Argon2::default().verify_password(secret.as_bytes(), &parsed).is_ok(),
        Err(_) => false,
    }
}

pub fn validate_username(u: &str) -> Result<String> {
    let u = u.trim().to_lowercase();
    let ok_chars = u.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if !(3..=32).contains(&u.len()) || !ok_chars {
        return Err(DbError::Validation(
            "Username must be 3–32 characters: letters, numbers, dot, dash or underscore".into(),
        ));
    }
    Ok(u)
}

pub fn validate_password(p: &str) -> Result<()> {
    let n = p.chars().count();
    if n < 8 {
        return Err(DbError::Validation("Password must be at least 8 characters".into()));
    }
    if n > 128 {
        return Err(DbError::Validation("Password must be at most 128 characters".into()));
    }
    let first = p.chars().next().unwrap_or_default();
    if p.chars().all(|c| c == first) {
        return Err(DbError::Validation("Password is too easy to guess".into()));
    }
    Ok(())
}

pub fn validate_pin(pin: &str) -> Result<()> {
    if !(4..=6).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err(DbError::Validation("PIN must be 4 to 6 digits".into()));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct UserInfo {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub is_owner: bool,
    pub has_pin: bool,
}

pub fn has_users(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM users)", [], |r| r.get(0))?)
}

/// Creates the first (owner) account. Only allowed on a fresh installation.
pub fn create_owner(conn: &Connection, username: &str, display_name: &str, password: &str) -> Result<UserInfo> {
    if has_users(conn)? {
        return Err(DbError::Conflict("An owner account already exists".into()));
    }
    let username = validate_username(username)?;
    let display_name = display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 80 {
        return Err(DbError::Validation("Enter your name (up to 80 characters)".into()));
    }
    validate_password(password)?;
    let id = new_id();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO users (id, username, display_name, password_hash, is_owner) VALUES (?1, ?2, ?3, ?4, 1)",
        params![id, username, display_name, hash_secret(password)?],
    )?;
    audit::append(
        &tx,
        &AuditEvent {
            user_id: Some(&id),
            business_id: None,
            action: "user.create_owner",
            entity_type: Some("user"),
            entity_id: Some(&id),
            details: None,
        },
    )?;
    tx.commit()?;
    Ok(UserInfo { id, username, display_name: display_name.into(), is_owner: true, has_pin: false })
}

struct UserRow {
    id: String,
    username: String,
    display_name: String,
    password_hash: String,
    pin_hash: Option<String>,
    is_owner: bool,
    status: String,
    failed_attempts: i64,
    locked_until: Option<i64>,
}

fn load_user(conn: &Connection, where_sql: &str, arg: &str) -> Result<Option<UserRow>> {
    let sql = format!(
        "SELECT id, username, display_name, password_hash, pin_hash, is_owner, status, failed_attempts, locked_until
         FROM users WHERE {where_sql}"
    );
    Ok(conn
        .query_row(&sql, [arg], |r| {
            Ok(UserRow {
                id: r.get(0)?,
                username: r.get(1)?,
                display_name: r.get(2)?,
                password_hash: r.get(3)?,
                pin_hash: r.get(4)?,
                is_owner: r.get(5)?,
                status: r.get(6)?,
                failed_attempts: r.get(7)?,
                locked_until: r.get(8)?,
            })
        })
        .optional()?)
}

fn lock_secs_after(failures: i64) -> Option<i64> {
    if failures < FREE_ATTEMPTS {
        return None;
    }
    let exp = (failures - FREE_ATTEMPTS).min(10) as u32;
    Some((BASE_LOCK_SECS * 2i64.pow(exp)).min(MAX_LOCK_SECS))
}

fn check_secret(conn: &Connection, u: &UserRow, secret_ok: bool, now: i64, action: &str) -> Result<UserInfo> {
    if secret_ok {
        conn.execute(
            "UPDATE users SET failed_attempts = 0, locked_until = NULL,
             last_login_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            [&u.id],
        )?;
        audit::append(
            conn,
            &AuditEvent { user_id: Some(&u.id), business_id: None, action, entity_type: Some("user"), entity_id: Some(&u.id), details: None },
        )?;
        return Ok(UserInfo {
            id: u.id.clone(),
            username: u.username.clone(),
            display_name: u.display_name.clone(),
            is_owner: u.is_owner,
            has_pin: u.pin_hash.is_some(),
        });
    }
    let failures = u.failed_attempts + 1;
    let locked_until = lock_secs_after(failures).map(|s| now + s);
    conn.execute(
        "UPDATE users SET failed_attempts = ?2, locked_until = ?3 WHERE id = ?1",
        params![u.id, failures, locked_until],
    )?;
    let fail_action = format!("{action}.failed");
    audit::append(
        conn,
        &AuditEvent { user_id: Some(&u.id), business_id: None, action: &fail_action, entity_type: Some("user"), entity_id: Some(&u.id), details: None },
    )?;
    match locked_until {
        Some(t) => Err(DbError::LockedOut(t - now)),
        None => Err(DbError::InvalidCredentials),
    }
}

fn guard(u: &UserRow, now: i64) -> Result<()> {
    if u.status != "active" {
        return Err(DbError::UserDisabled);
    }
    if let Some(t) = u.locked_until {
        if t > now {
            return Err(DbError::LockedOut(t - now));
        }
    }
    Ok(())
}

/// Password login. `now` is unix seconds (passed in so throttling is testable).
pub fn login(conn: &Connection, username: &str, password: &str, now: i64) -> Result<UserInfo> {
    let username = username.trim().to_lowercase();
    let Some(u) = load_user(conn, "username = ?1", &username)? else {
        // Spend comparable time so response time does not reveal which usernames exist.
        let _ = hash_secret(password);
        return Err(DbError::InvalidCredentials);
    };
    guard(&u, now)?;
    let ok = verify_secret(password, &u.password_hash);
    check_secret(conn, &u, ok, now, "user.login")
}

/// Unlock a locked screen with the user's PIN (if set) or password.
pub fn unlock(conn: &Connection, user_id: &str, secret: &str, now: i64) -> Result<UserInfo> {
    let u = load_user(conn, "id = ?1", user_id)?.ok_or(DbError::NotFound)?;
    guard(&u, now)?;
    let ok = verify_secret(secret, &u.password_hash) || u.pin_hash.as_deref().is_some_and(|h| verify_secret(secret, h));
    check_secret(conn, &u, ok, now, "user.unlock")
}

pub fn change_password(conn: &Connection, user_id: &str, current: &str, new: &str, now: i64) -> Result<()> {
    let u = load_user(conn, "id = ?1", user_id)?.ok_or(DbError::NotFound)?;
    guard(&u, now)?;
    if !verify_secret(current, &u.password_hash) {
        check_secret(conn, &u, false, now, "user.change_password")?;
    }
    validate_password(new)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE users SET password_hash = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![user_id, hash_secret(new)?],
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: None, action: "user.change_password", entity_type: Some("user"), entity_id: Some(user_id), details: None },
    )?;
    tx.commit()?;
    Ok(())
}

pub fn set_pin(conn: &Connection, user_id: &str, pin: Option<&str>) -> Result<()> {
    let hash = match pin {
        Some(p) => {
            validate_pin(p)?;
            Some(hash_secret(p)?)
        }
        None => None,
    };
    let tx = conn.unchecked_transaction()?;
    let n = tx.execute(
        "UPDATE users SET pin_hash = ?2, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
        params![user_id, hash],
    )?;
    if n == 0 {
        return Err(DbError::NotFound);
    }
    let action = if pin.is_some() { "user.set_pin" } else { "user.remove_pin" };
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: None, action, entity_type: Some("user"), entity_id: Some(user_id), details: None },
    )?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::open_in_memory;

    #[test]
    fn owner_signup_and_login() {
        let conn = open_in_memory().unwrap();
        assert!(!has_users(&conn).unwrap());
        let u = create_owner(&conn, "Ravi", "Ravi Kumar", "s3cure-pass").unwrap();
        assert_eq!(u.username, "ravi");
        assert!(create_owner(&conn, "other", "Other", "s3cure-pass").is_err(), "only one owner");

        let hash: String = conn.query_row("SELECT password_hash FROM users", [], |r| r.get(0)).unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains("s3cure-pass"));

        assert_eq!(login(&conn, "RAVI", "s3cure-pass", 1000).unwrap().id, u.id);
        assert!(matches!(login(&conn, "ravi", "wrong-pass", 1000), Err(DbError::InvalidCredentials)));
        assert!(matches!(login(&conn, "nobody", "whatever1", 1000), Err(DbError::InvalidCredentials)));
    }

    #[test]
    fn throttling_locks_and_releases() {
        let conn = open_in_memory().unwrap();
        create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        for _ in 0..4 {
            assert!(matches!(login(&conn, "ravi", "bad-pass-1", 1000), Err(DbError::InvalidCredentials)));
        }
        assert!(matches!(login(&conn, "ravi", "bad-pass-1", 1000), Err(DbError::LockedOut(30))));
        // Even the correct password is refused while locked.
        assert!(matches!(login(&conn, "ravi", "s3cure-pass", 1010), Err(DbError::LockedOut(20))));
        // After the lock expires, the next failure doubles the lock.
        assert!(matches!(login(&conn, "ravi", "bad-pass-1", 1031), Err(DbError::LockedOut(60))));
        assert!(login(&conn, "ravi", "s3cure-pass", 1100).is_ok());
        let f: i64 = conn.query_row("SELECT failed_attempts FROM users", [], |r| r.get(0)).unwrap();
        assert_eq!(f, 0);
    }

    #[test]
    fn pin_unlock_and_password_change() {
        let conn = open_in_memory().unwrap();
        let u = create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        assert!(set_pin(&conn, &u.id, Some("12a4")).is_err());
        set_pin(&conn, &u.id, Some("4821")).unwrap();
        assert!(unlock(&conn, &u.id, "4821", 0).is_ok());
        assert!(unlock(&conn, &u.id, "s3cure-pass", 0).is_ok());
        assert!(unlock(&conn, &u.id, "0000", 0).is_err());

        assert!(change_password(&conn, &u.id, "wrong-one", "new-pass-99", 0).is_err());
        change_password(&conn, &u.id, "s3cure-pass", "new-pass-99", 0).unwrap();
        assert!(login(&conn, "ravi", "new-pass-99", 0).is_ok());
    }

    #[test]
    fn validation_rules() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("aaaaaaaa").is_err());
        assert!(validate_password("good-pass").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("has space").is_err());
        assert!(validate_pin("123").is_err());
        assert!(validate_pin("123456").is_ok());
    }
}
