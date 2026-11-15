//! Tauri commands. Each one: check session → check permission → call the database layer.
//! There is deliberately no command that runs arbitrary SQL or touches arbitrary files.

use std::time::Instant;

use stella_db::{auth, business, dashboard, integrity, permissions, Connection};
use tauri::State;

use crate::api::*;
use crate::state::{AppState, DbState, Session};

fn session_dto(conn: &Connection, s: &Session) -> ApiResult<SessionDto> {
    let (business, permissions) = match &s.business_id {
        Some(bid) => {
            let b = business::list_for_user(conn, &s.user.id)?
                .into_iter()
                .find(|b| &b.id == bid)
                .map(BusinessDto::from);
            (b, permissions::user_permissions(conn, &s.user.id, bid)?)
        }
        None => (None, vec![]),
    };
    Ok(SessionDto { user: UserDto::from(&s.user), business, permissions, locked: s.locked })
}

fn start_session(state: &AppState, conn: &Connection, user: auth::UserInfo) -> ApiResult<SessionDto> {
    let businesses = business::list_for_user(conn, &user.id)?;
    let business_id = if businesses.len() == 1 { Some(businesses[0].id.clone()) } else { None };
    let s = Session { user, business_id, locked: false, last_activity: Instant::now() };
    let dto = session_dto(conn, &s)?;
    *state.session.lock().map_err(|_| ApiError::internal())? = Some(s);
    Ok(dto)
}

fn require_business(s: &Session) -> ApiResult<String> {
    s.business_id.clone().ok_or_else(|| ApiError::new("no_business", "Open a business first"))
}

#[tauri::command]
pub async fn app_status(state: State<'_, AppState>, app: tauri::AppHandle) -> ApiResult<AppStatusDto> {
    let app_version = app.package_info().version.to_string();
    let guard = state.db.lock().map_err(|_| ApiError::internal())?;
    let conn = match &*guard {
        DbState::Ready(c) => c,
        DbState::Failed { code, message } => {
            return Ok(AppStatusDto {
                ready: false,
                error: Some(ApiError::new(code, message.clone())),
                has_owner: false,
                session: None,
                schema_version: 0,
                app_version,
            })
        }
    };
    let mut sess = state.session.lock().map_err(|_| ApiError::internal())?;
    if let Some(s) = sess.as_mut() {
        if !s.locked && s.last_activity.elapsed() > crate::state::IDLE_LOCK {
            s.locked = true;
        }
    }
    let session = match sess.as_ref() {
        Some(s) => Some(session_dto(conn, s)?),
        None => None,
    };
    Ok(AppStatusDto {
        ready: true,
        error: None,
        has_owner: auth::has_users(conn)?,
        session,
        schema_version: stella_db::connection::schema_version(conn)?,
        app_version,
    })
}

#[tauri::command]
pub async fn create_owner(
    state: State<'_, AppState>,
    username: String,
    display_name: String,
    password: String,
) -> ApiResult<SessionDto> {
    state.with_db(|conn| {
        let user = auth::create_owner(conn, &username, &display_name, &password)?;
        start_session(&state, conn, user)
    })
}

#[tauri::command]
pub async fn login(state: State<'_, AppState>, username: String, password: String) -> ApiResult<SessionDto> {
    state.with_db(|conn| {
        let user = auth::login(conn, &username, &password, AppState::now_unix())?;
        start_session(&state, conn, user)
    })
}

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> ApiResult<()> {
    let user_id = state.session.lock().map_err(|_| ApiError::internal())?.take().map(|s| s.user.id);
    if let Some(uid) = user_id {
        state.with_db(|conn| {
            stella_db::audit::append(
                conn,
                &stella_db::audit::AuditEvent {
                    user_id: Some(&uid),
                    business_id: None,
                    action: "user.logout",
                    entity_type: None,
                    entity_id: None,
                    details: None,
                },
            )?;
            Ok(())
        })?;
    }
    Ok(())
}

#[tauri::command]
pub async fn lock(state: State<'_, AppState>) -> ApiResult<()> {
    if let Some(s) = state.session.lock().map_err(|_| ApiError::internal())?.as_mut() {
        s.locked = true;
    }
    Ok(())
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, secret: String) -> ApiResult<SessionDto> {
    let user_id = state
        .session
        .lock()
        .map_err(|_| ApiError::internal())?
        .as_ref()
        .map(|s| s.user.id.clone())
        .ok_or_else(|| ApiError::new("not_signed_in", "Please sign in"))?;
    state.with_db(|conn| {
        let user = auth::unlock(conn, &user_id, &secret, AppState::now_unix())?;
        let mut guard = state.session.lock().map_err(|_| ApiError::internal())?;
        let s = guard.as_mut().ok_or_else(|| ApiError::new("not_signed_in", "Please sign in"))?;
        s.user = user;
        s.locked = false;
        s.last_activity = Instant::now();
        session_dto(conn, s)
    })
}

#[tauri::command]
pub async fn list_states() -> ApiResult<Vec<StateDto>> {
    Ok(stella_core::gst::STATES
        .iter()
        .filter(|s| s.active && !matches!(s.code, "96" | "97"))
        .map(|s| StateDto { code: s.code, name: s.name })
        .collect())
}

#[tauri::command]
pub async fn list_businesses(state: State<'_, AppState>) -> ApiResult<Vec<BusinessDto>> {
    let uid = state.active_session(|s| Ok(s.user.id.clone()))?;
    state.with_db(|conn| Ok(business::list_for_user(conn, &uid)?.into_iter().map(BusinessDto::from).collect()))
}

#[tauri::command]
pub async fn create_business(state: State<'_, AppState>, input: NewBusinessDto) -> ApiResult<SessionDto> {
    let (uid, is_owner) = state.active_session(|s| Ok((s.user.id.clone(), s.user.is_owner)))?;
    if !is_owner {
        // Additional businesses are an owner decision.
        return Err(ApiError::new("permission_denied", "Only the owner can add a business"));
    }
    state.with_db(|conn| {
        let nb: business::NewBusiness = input.into();
        let created = business::create(conn, &uid, &nb)?;
        state.active_session(|s| {
            s.business_id = Some(created.id.clone());
            session_dto(conn, s)
        })
    })
}

#[tauri::command]
pub async fn select_business(state: State<'_, AppState>, business_id: String) -> ApiResult<SessionDto> {
    let uid = state.active_session(|s| Ok(s.user.id.clone()))?;
    state.with_db(|conn| {
        let allowed = business::list_for_user(conn, &uid)?.iter().any(|b| b.id == business_id);
        if !allowed {
            return Err(ApiError::new("permission_denied", "You do not have access to this business"));
        }
        state.active_session(|s| {
            s.business_id = Some(business_id.clone());
            session_dto(conn, s)
        })
    })
}

#[tauri::command]
pub async fn dashboard_summary(state: State<'_, AppState>) -> ApiResult<DashboardDto> {
    let (uid, bid) = state.active_session(|s| Ok((s.user.id.clone(), require_business(s)?)))?;
    state.with_db(|conn| {
        permissions::require(conn, &uid, &bid, "dashboard.view")?;
        let show_money = permissions::require(conn, &uid, &bid, "dashboard.view_financials").is_ok();
        let show_cost = permissions::require(conn, &uid, &bid, "items.view_cost").is_ok();
        let d = dashboard::summary(conn, &bid)?;
        let m = |p: stella_core::Paise| show_money.then_some(p.0);
        Ok(DashboardDto {
            cash_in_hand: m(d.cash_in_hand),
            bank_balance: m(d.bank_balance),
            receivable: m(d.receivable),
            payable: m(d.payable),
            bank_account_count: d.bank_account_count,
            stock_value: show_cost.then_some(d.stock_value),
            low_stock_count: d.low_stock_count,
            sales_this_month: show_money.then_some(d.sales_this_month),
            sales_last_month: show_money.then_some(d.sales_last_month),
            received_this_month: show_money.then_some(d.received_this_month),
        })
    })
}

#[tauri::command]
pub async fn verify_data(state: State<'_, AppState>) -> ApiResult<IntegrityDto> {
    let (uid, bid) = state.active_session(|s| Ok((s.user.id.clone(), require_business(s)?)))?;
    state.with_db(|conn| {
        permissions::require(conn, &uid, &bid, "backup.create")?;
        let r = integrity::check(conn)?;
        Ok(IntegrityDto {
            healthy: r.is_healthy(),
            sqlite_ok: r.sqlite_ok,
            foreign_keys_ok: r.foreign_keys_ok,
            unbalanced_entries: r.unbalanced_entries.len(),
            audit_chain_ok: r.audit_broken_at.is_none(),
        })
    })
}
