//! Commands for business modules. Pattern: active session → business → permission → repository call.

use serde::Deserialize;
use serde_json::Value;
use stella_db::{
    backup, banking, business, dashboard, demo, documents, expenses, gstr, items, parties, payments, permissions, reports,
    settings, Connection,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::api::{ApiError, ApiResult};
use crate::state::AppState;

pub(crate) struct Ctx {
    pub uid: String,
    pub bid: String,
}

pub(crate) fn ctx(state: &AppState) -> ApiResult<Ctx> {
    state.active_session(|s| {
        let bid = s.business_id.clone().ok_or_else(|| ApiError::new("no_business", "Open a business first"))?;
        Ok(Ctx { uid: s.user.id.clone(), bid })
    })
}

fn require(conn: &Connection, c: &Ctx, perm: &str) -> ApiResult<()> {
    Ok(permissions::require(conn, &c.uid, &c.bid, perm)?)
}

fn can(conn: &Connection, c: &Ctx, perm: &str) -> bool {
    permissions::require(conn, &c.uid, &c.bid, perm).is_ok()
}

fn to_json<T: serde::Serialize>(v: &T) -> ApiResult<Value> {
    serde_json::to_value(v).map_err(|_| ApiError::internal())
}

fn strip_cost(mut v: Value, allowed: bool) -> Value {
    if !allowed {
        let strip = |o: &mut serde_json::Map<String, Value>| {
            o.remove("purchasePrice");
            o.remove("purchasePriceIncludesTax");
        };
        match &mut v {
            Value::Object(o) => strip(o),
            Value::Array(a) => a.iter_mut().filter_map(Value::as_object_mut).for_each(strip),
            _ => {}
        }
    }
    v
}

fn doc_perms(doc_type: &str) -> ApiResult<(&'static str, &'static str, &'static str)> {
    let k = documents::kind(doc_type)?;
    Ok(match k.side {
        documents::Side::Sale => ("sales.view", "sales.create", "sales.modify_posted"),
        documents::Side::Purchase => ("purchases.view", "purchases.create", "purchases.modify_posted"),
    })
}

// ---------- Parties ----------

#[tauri::command]
pub async fn list_parties(state: State<'_, AppState>, search: String, offset: i64, limit: Option<i64>) -> ApiResult<Vec<parties::PartyRow>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "parties.view")?;
        Ok(parties::list(conn, &c.bid, &search, limit.unwrap_or(50).clamp(1, 500), offset)?)
    })
}

#[tauri::command]
pub async fn get_party(state: State<'_, AppState>, id: String) -> ApiResult<parties::Party> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "parties.view")?;
        Ok(parties::get(conn, &c.bid, &id)?)
    })
}

#[tauri::command]
pub async fn party_transactions(state: State<'_, AppState>, id: String) -> ApiResult<Vec<parties::PartyTxn>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "parties.view")?;
        Ok(parties::transactions(conn, &c.bid, &id, 200)?)
    })
}

#[tauri::command]
pub async fn create_party(state: State<'_, AppState>, input: parties::PartyInput) -> ApiResult<parties::Party> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "parties.edit")?;
        Ok(parties::create(conn, &c.bid, &c.uid, &input)?)
    })
}

#[tauri::command]
pub async fn update_party(state: State<'_, AppState>, id: String, input: parties::PartyInput) -> ApiResult<parties::Party> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "parties.edit")?;
        Ok(parties::update(conn, &c.bid, &c.uid, &id, &input)?)
    })
}

// ---------- Items ----------

#[derive(serde::Serialize)]
pub struct UnitDto {
    code: &'static str,
    name: &'static str,
}

#[tauri::command]
pub async fn list_units() -> ApiResult<Vec<UnitDto>> {
    Ok(stella_core::units::UNITS.iter().map(|(code, name)| UnitDto { code, name }).collect())
}

#[tauri::command]
pub async fn list_items(state: State<'_, AppState>, search: String, low_only: bool, offset: i64, limit: Option<i64>) -> ApiResult<Value> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.view")?;
        let rows = items::list(conn, &c.bid, &search, low_only, limit.unwrap_or(50).clamp(1, 500), offset)?;
        Ok(strip_cost(to_json(&rows)?, can(conn, &c, "items.view_cost")))
    })
}

#[tauri::command]
pub async fn get_item(state: State<'_, AppState>, id: String) -> ApiResult<Value> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.view")?;
        Ok(strip_cost(to_json(&items::get(conn, &c.bid, &id)?)?, can(conn, &c, "items.view_cost")))
    })
}

#[tauri::command]
pub async fn item_movements(state: State<'_, AppState>, id: String) -> ApiResult<Vec<items::StockMove>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.view")?;
        Ok(items::movements(conn, &c.bid, &id, 200)?)
    })
}

#[tauri::command]
pub async fn create_item(state: State<'_, AppState>, input: items::ItemInput) -> ApiResult<Value> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.edit")?;
        Ok(strip_cost(to_json(&items::create(conn, &c.bid, &c.uid, &input)?)?, can(conn, &c, "items.view_cost")))
    })
}

#[tauri::command]
pub async fn update_item(state: State<'_, AppState>, id: String, input: items::ItemInput) -> ApiResult<Value> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.edit")?;
        Ok(strip_cost(to_json(&items::update(conn, &c.bid, &c.uid, &id, &input)?)?, can(conn, &c, "items.view_cost")))
    })
}

#[tauri::command]
pub async fn adjust_stock(state: State<'_, AppState>, id: String, qty: i64, date: String, note: String) -> ApiResult<Value> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "inventory.adjust")?;
        let item = items::adjust_stock(conn, &c.bid, &c.uid, &id, qty, &date, &note)?;
        Ok(strip_cost(to_json(&item)?, can(conn, &c, "items.view_cost")))
    })
}

// ---------- Documents (sales & purchases) ----------

#[tauri::command]
pub async fn preview_document(state: State<'_, AppState>, doc_type: String, input: documents::DocumentInput) -> ApiResult<documents::Preview> {
    let c = ctx(&state)?;
    let (_, create, _) = doc_perms(&doc_type)?;
    state.with_db(|conn| {
        require(conn, &c, create)?;
        Ok(documents::preview(conn, &c.bid, &doc_type, &input)?)
    })
}

#[tauri::command]
pub async fn create_document(state: State<'_, AppState>, doc_type: String, input: documents::DocumentInput) -> ApiResult<documents::Document> {
    let c = ctx(&state)?;
    let (_, create, _) = doc_perms(&doc_type)?;
    state.with_db(|conn| {
        require(conn, &c, create)?;
        if input.received.as_ref().is_some_and(|r| r.amount > 0) {
            require(conn, &c, "payments.record")?;
        }
        Ok(documents::create(conn, &c.bid, &c.uid, &doc_type, &input)?)
    })
}

#[tauri::command]
pub async fn list_documents(
    state: State<'_, AppState>,
    doc_type: String,
    search: String,
    from: Option<String>,
    to: Option<String>,
    offset: i64,
    limit: Option<i64>,
) -> ApiResult<Vec<documents::DocRow>> {
    let c = ctx(&state)?;
    let (view, _, _) = doc_perms(&doc_type)?;
    state.with_db(|conn| {
        require(conn, &c, view)?;
        Ok(documents::list(conn, &c.bid, &doc_type, &search, from.as_deref(), to.as_deref(), limit.unwrap_or(50).clamp(1, 500), offset)?)
    })
}

#[tauri::command]
pub async fn get_document(state: State<'_, AppState>, id: String) -> ApiResult<documents::Document> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        let d = documents::get(conn, &c.bid, &id)?;
        let (view, _, _) = doc_perms(&d.doc_type)?;
        require(conn, &c, view)?;
        Ok(d)
    })
}

#[tauri::command]
pub async fn cancel_document(state: State<'_, AppState>, id: String, reason: String) -> ApiResult<documents::Document> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        let d = documents::get(conn, &c.bid, &id)?;
        let (_, _, modify) = doc_perms(&d.doc_type)?;
        require(conn, &c, modify)?;
        Ok(documents::cancel(conn, &c.bid, &c.uid, &id, &reason)?)
    })
}

// ---------- Payments & banking ----------

#[tauri::command]
pub async fn record_payment(state: State<'_, AppState>, direction: String, input: payments::PaymentInput) -> ApiResult<payments::PaymentRow> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "payments.record")?;
        Ok(payments::record(conn, &c.bid, &c.uid, &direction, &input)?)
    })
}

#[tauri::command]
pub async fn list_payments(state: State<'_, AppState>, direction: String, offset: i64, limit: Option<i64>) -> ApiResult<Vec<payments::PaymentRow>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, if direction == "in" { "sales.view" } else { "purchases.view" })?;
        Ok(payments::list(conn, &c.bid, &direction, limit.unwrap_or(50).clamp(1, 500), offset, None)?)
    })
}

#[tauri::command]
pub async fn list_money_accounts(state: State<'_, AppState>) -> ApiResult<Value> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        if !can(conn, &c, "bank.view") && !can(conn, &c, "payments.record") && !can(conn, &c, "expenses.record") {
            return Err(ApiError::new("permission_denied", "You do not have permission to do this"));
        }
        let mut v = to_json(&banking::list_money_accounts(conn, &c.bid)?)?;
        if !can(conn, &c, "bank.view") {
            if let Value::Array(a) = &mut v {
                a.iter_mut().filter_map(Value::as_object_mut).for_each(|o| {
                    o.remove("balance");
                });
            }
        }
        Ok(v)
    })
}

#[tauri::command]
pub async fn create_bank_account(state: State<'_, AppState>, input: banking::BankAccountInput) -> ApiResult<banking::MoneyAccount> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.manage")?;
        Ok(banking::create_bank_account(conn, &c.bid, &c.uid, &input)?)
    })
}

// ---------- Expenses & other income ----------

#[tauri::command]
pub async fn list_categories(state: State<'_, AppState>, entry_type: String, from: Option<String>, to: Option<String>) -> ApiResult<Vec<expenses::Category>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "expenses.record")?;
        Ok(expenses::categories(conn, &c.bid, &entry_type, from.as_deref(), to.as_deref())?)
    })
}

#[tauri::command]
pub async fn create_category(state: State<'_, AppState>, entry_type: String, name: String) -> ApiResult<expenses::Category> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "expenses.record")?;
        Ok(expenses::create_category(conn, &c.bid, &entry_type, &name)?)
    })
}

#[tauri::command]
pub async fn create_cash_entry(state: State<'_, AppState>, input: expenses::CashEntryInput) -> ApiResult<expenses::CashEntry> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "expenses.record")?;
        Ok(expenses::create(conn, &c.bid, &c.uid, &input)?)
    })
}

#[tauri::command]
pub async fn list_cash_entries(
    state: State<'_, AppState>,
    entry_type: String,
    category_id: Option<String>,
    from: Option<String>,
    to: Option<String>,
) -> ApiResult<Vec<expenses::CashEntry>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "expenses.record")?;
        Ok(expenses::list(conn, &c.bid, &entry_type, category_id.as_deref(), from.as_deref(), to.as_deref(), 500)?)
    })
}

#[tauri::command]
pub async fn cancel_cash_entry(state: State<'_, AppState>, id: String, reason: String) -> ApiResult<expenses::CashEntry> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "expenses.record")?;
        require(conn, &c, "purchases.modify_posted")?;
        Ok(expenses::cancel(conn, &c.bid, &c.uid, &id, &reason)?)
    })
}

// ---------- Reports ----------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReportRequest {
    pub name: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub party_id: Option<String>,
    #[serde(default)]
    pub account_id: Option<String>,
}

fn build_report(conn: &Connection, c: &Ctx, r: &ReportRequest) -> ApiResult<reports::Report> {
    let from = r.from.clone().unwrap_or_else(|| "2000-01-01".into());
    let to = r.to.clone().unwrap_or_else(|| "2099-12-31".into());
    let profit = matches!(r.name.as_str(), "profit_loss" | "balance_sheet" | "trial_balance" | "cash_flow" | "account_book");
    let gst = r.name == "gstr3b";
    require(conn, c, if profit { "reports.view_profit" } else if gst { "gst.view" } else { "reports.view" })?;
    Ok(match r.name.as_str() {
        "sales" => reports::register(conn, &c.bid, "sale_invoice", &from, &to)?,
        "purchases" => reports::register(conn, &c.bid, "purchase_bill", &from, &to)?,
        "sale_returns" => reports::register(conn, &c.bid, "sale_return", &from, &to)?,
        "purchase_returns" => reports::register(conn, &c.bid, "purchase_return", &from, &to)?,
        "day_book" => reports::day_book(conn, &c.bid, &from, &to)?,
        "party_statement" => {
            let pid = r.party_id.as_deref().ok_or_else(|| ApiError::new("validation", "Choose a party"))?;
            reports::party_statement(conn, &c.bid, pid, &from, &to)?
        }
        "all_parties" => reports::all_parties(conn, &c.bid)?,
        "stock_summary" => reports::stock_summary(conn, &c.bid, false)?,
        "low_stock" => reports::stock_summary(conn, &c.bid, true)?,
        "item_sales" => reports::item_wise(conn, &c.bid, "sale", &from, &to)?,
        "item_purchases" => reports::item_wise(conn, &c.bid, "purchase", &from, &to)?,
        "expenses" => reports::cash_entry_report(conn, &c.bid, "expense", &from, &to)?,
        "other_income" => reports::cash_entry_report(conn, &c.bid, "other_income", &from, &to)?,
        "profit_loss" => reports::profit_loss(conn, &c.bid, &from, &to)?,
        "balance_sheet" => reports::balance_sheet(conn, &c.bid, &to)?,
        "trial_balance" => reports::trial_balance(conn, &c.bid, &to)?,
        "cash_flow" => reports::cash_flow(conn, &c.bid, &from, &to)?,
        "gstr3b" => gstr::gstr3b(conn, &c.bid, &from, &to)?,
        "account_book" => {
            let aid = r.account_id.as_deref().ok_or_else(|| ApiError::new("validation", "Choose an account"))?;
            reports::account_book(conn, &c.bid, aid, &from, &to)?
        }
        "expiring" => reports::expiring(conn, &c.bid, 30)?,
        "godown_stock" => reports::godown_stock(conn, &c.bid)?,
        _ => return Err(ApiError::new("validation", "Unknown report")),
    })
}

#[tauri::command]
pub async fn run_report(state: State<'_, AppState>, request: ReportRequest) -> ApiResult<reports::Report> {
    let c = ctx(&state)?;
    state.with_db(|conn| build_report(conn, &c, &request))
}

#[tauri::command]
pub async fn gstr1_report(state: State<'_, AppState>, from: String, to: String) -> ApiResult<gstr::Gstr1> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "gst.view")?;
        Ok(gstr::gstr1(conn, &c.bid, &from, &to)?)
    })
}

fn csv_cell(v: &Value, kind: &str) -> String {
    let raw = match v {
        Value::Null => String::new(),
        Value::Number(n) => {
            let i = n.as_i64().unwrap_or(0);
            match kind {
                "money" => format!("{}{}.{:02}", if i < 0 { "-" } else { "" }, i.unsigned_abs() / 100, i.unsigned_abs() % 100),
                "qty" => format!("{}{}.{:03}", if i < 0 { "-" } else { "" }, i.unsigned_abs() / 1000, i.unsigned_abs() % 1000),
                "percent" => format!("{}.{:02}", i / 100, i % 100),
                _ => n.to_string(),
            }
        }
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    // Guard against spreadsheet formula injection from user-entered text.
    let safe = if raw.starts_with(['=', '+', '@']) || (raw.starts_with('-') && kind == "text") { format!("'{raw}") } else { raw };
    if safe.contains([',', '"', '\n']) { format!("\"{}\"", safe.replace('"', "\"\"")) } else { safe }
}

pub(crate) fn report_csv(r: &reports::Report) -> String {
    let mut out = String::new();
    out.push_str(&r.columns.iter().map(|c| csv_cell(&Value::String(c.label.into()), "text")).collect::<Vec<_>>().join(","));
    out.push('\n');
    for row in r.rows.iter().chain(r.totals.iter()) {
        out.push_str(&row.iter().zip(&r.columns).map(|(v, c)| csv_cell(v, c.kind)).collect::<Vec<_>>().join(","));
        out.push('\n');
    }
    out
}

fn save_text(app: &AppHandle, suggested: &str, ext: &str, content: &str) -> ApiResult<Option<String>> {
    let Some(path) = app.dialog().file().add_filter(ext.to_uppercase(), &[ext]).set_file_name(suggested).blocking_save_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a location on this computer"))?;
    std::fs::write(&path, content.as_bytes()).map_err(|_| ApiError::new("storage", "Could not save the file there"))?;
    Ok(path.file_name().map(|f| f.to_string_lossy().to_string()))
}

#[tauri::command]
pub async fn export_report(app: AppHandle, state: State<'_, AppState>, request: ReportRequest) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    let report = state.with_db(|conn| build_report(conn, &c, &request))?;
    let name = format!("{}.csv", report.title.replace([' ', '/', '—', '&'], "-").to_lowercase());
    save_text(&app, &name, "csv", &report_csv(&report))
}

#[tauri::command]
pub async fn export_gstr1(app: AppHandle, state: State<'_, AppState>, from: String, to: String) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    let g = state.with_db(|conn| {
        require(conn, &c, "gst.view")?;
        Ok(gstr::gstr1(conn, &c.bid, &from, &to)?)
    })?;
    let mut out = String::new();
    for section in [&g.b2b, &g.b2cl, &g.b2cs, &g.cdnr, &g.hsn, &g.docs] {
        out.push_str(&format!("{}\n", section.title));
        out.push_str(&report_csv(section));
        out.push('\n');
    }
    save_text(&app, &format!("gstr1-{from}-to-{to}.csv"), "csv", &out)
}

// ---------- Dashboard ----------

#[tauri::command]
pub async fn sales_trend(state: State<'_, AppState>, period: String) -> ApiResult<Vec<dashboard::TrendPoint>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "dashboard.view_financials")?;
        Ok(dashboard::sales_trend(conn, &c.bid, &period)?)
    })
}

#[tauri::command]
pub async fn recent_transactions(state: State<'_, AppState>) -> ApiResult<Vec<dashboard::RecentTxn>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "sales.view")?;
        Ok(dashboard::recent(conn, &c.bid, 8)?)
    })
}

// ---------- Settings & users ----------

#[tauri::command]
pub async fn get_business_profile(state: State<'_, AppState>) -> ApiResult<business::BusinessProfile> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "business.view")?;
        Ok(business::profile(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn update_business(state: State<'_, AppState>, input: crate::api::NewBusinessDto) -> ApiResult<business::BusinessProfile> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "business.edit")?;
        Ok(business::update(conn, &c.bid, &c.uid, &input.into())?)
    })
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> ApiResult<std::collections::BTreeMap<String, String>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "business.view")?;
        Ok(settings::get_all(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn set_setting(state: State<'_, AppState>, key: String, value: String) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "business.edit")?;
        Ok(settings::set(conn, &c.bid, &c.uid, &key, &value)?)
    })
}

#[tauri::command]
pub async fn list_users(state: State<'_, AppState>) -> ApiResult<Vec<settings::StaffUser>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "users.manage")?;
        Ok(settings::users(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn list_roles(state: State<'_, AppState>) -> ApiResult<Vec<settings::RoleInfo>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "users.manage")?;
        Ok(settings::roles(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn add_user(state: State<'_, AppState>, input: settings::NewStaff) -> ApiResult<settings::StaffUser> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "users.manage")?;
        Ok(settings::add_user(conn, &c.bid, &c.uid, &input)?)
    })
}

#[tauri::command]
pub async fn set_user_role(state: State<'_, AppState>, user_id: String, role_key: String) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "users.manage")?;
        Ok(settings::set_role(conn, &c.bid, &c.uid, &user_id, &role_key)?)
    })
}

#[tauri::command]
pub async fn set_user_active(state: State<'_, AppState>, user_id: String, active: bool) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "users.manage")?;
        Ok(settings::set_status(conn, &c.bid, &c.uid, &user_id, active)?)
    })
}

#[tauri::command]
pub async fn reset_user_password(state: State<'_, AppState>, user_id: String, password: String) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "users.manage")?;
        Ok(settings::reset_password(conn, &c.bid, &c.uid, &user_id, &password)?)
    })
}

#[tauri::command]
pub async fn change_my_password(state: State<'_, AppState>, current: String, new_password: String) -> ApiResult<()> {
    let uid = state.active_session(|s| Ok(s.user.id.clone()))?;
    state.with_db(|conn| Ok(stella_db::auth::change_password(conn, &uid, &current, &new_password, AppState::now_unix())?))
}

#[tauri::command]
pub async fn set_my_pin(state: State<'_, AppState>, pin: Option<String>) -> ApiResult<()> {
    let uid = state.active_session(|s| Ok(s.user.id.clone()))?;
    state.with_db(|conn| {
        stella_db::auth::set_pin(conn, &uid, pin.as_deref())?;
        Ok(())
    })?;
    state.active_session(|s| {
        s.user.has_pin = pin.is_some();
        Ok(())
    })
}

#[tauri::command]
pub async fn add_sample_data(state: State<'_, AppState>) -> ApiResult<demo::DemoSummary> {
    let (c, owner) = {
        let c = ctx(&state)?;
        let owner = state.active_session(|s| Ok(s.user.is_owner))?;
        (c, owner)
    };
    if !owner {
        return Err(ApiError::new("permission_denied", "Only the owner can add sample data"));
    }
    state.with_db(|conn| Ok(demo::seed(conn, &c.bid, &c.uid)?))
}

// ---------- Backup & restore ----------

#[tauri::command]
pub async fn create_backup(app: AppHandle, state: State<'_, AppState>, password: String) -> ApiResult<Option<backup::BackupInfo>> {
    let c = ctx(&state)?;
    state.with_db(|conn| require(conn, &c, "backup.create"))?;
    let stamp = state.with_db(|conn| conn.query_row("SELECT strftime('%Y-%m-%d-%H%M', 'now', 'localtime')", [], |r| r.get::<_, String>(0))
            .map_err(|e| ApiError::from(stella_db::DbError::from(e))))?;
    let Some(path) = app
        .dialog()
        .file()
        .add_filter("Stella backup", &[backup::EXTENSION])
        .set_file_name(format!("stella-{stamp}.{}", backup::EXTENSION))
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a location on this computer"))?;
    state.with_db(|conn| Ok(Some(backup::create(conn, &path, &password, Some(&c.uid), "manual")?)))
}

#[tauri::command]
pub async fn choose_backup_file(app: AppHandle, state: State<'_, AppState>) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    state.with_db(|conn| require(conn, &c, "backup.restore"))?;
    let Some(path) = app.dialog().file().add_filter("Stella backup", &[backup::EXTENSION]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a file on this computer"))?;
    let name = path.file_name().map(|f| f.to_string_lossy().to_string());
    // The path stays in the backend; the UI never supplies file paths.
    *state.pending_restore.lock().map_err(|_| ApiError::internal())? = Some(path);
    Ok(name)
}

#[tauri::command]
pub async fn inspect_backup(state: State<'_, AppState>, password: String) -> ApiResult<backup::BackupInfo> {
    let c = ctx(&state)?;
    state.with_db(|conn| require(conn, &c, "backup.restore"))?;
    let path = state.pending_restore.lock().map_err(|_| ApiError::internal())?.clone().ok_or_else(|| ApiError::new("validation", "Choose a backup file first"))?;
    Ok(backup::inspect(&path, &password)?)
}

#[tauri::command]
pub async fn restore_backup(state: State<'_, AppState>, password: String) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| require(conn, &c, "backup.restore"))?;
    let path = state.pending_restore.lock().map_err(|_| ApiError::internal())?.clone().ok_or_else(|| ApiError::new("validation", "Choose a backup file first"))?;
    crate::restore::restore(&state, &path, &password)?;
    *state.pending_restore.lock().map_err(|_| ApiError::internal())? = None;
    *state.session.lock().map_err(|_| ApiError::internal())? = None;
    Ok(())
}

// ---------- UPI QR for printed invoices ----------

/// SVG QR code for paying a document by UPI (static `upi://pay` link — no payment gateway involved).
/// Returns None when no bank account with a UPI ID is chosen for printing.
#[tauri::command]
pub async fn document_upi_qr(state: State<'_, AppState>, id: String) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        let d = documents::get(conn, &c.bid, &id)?;
        let (view, _, _) = doc_perms(&d.doc_type)?;
        require(conn, &c, view)?;
        if d.doc_type != "sale_invoice" || d.balance <= 0 {
            return Ok(None);
        }
        let s = settings::get_all(conn, &c.bid)?;
        let Some(acc_id) = s.get("print_bank_account") else { return Ok(None) };
        let acc = banking::list_money_accounts(conn, &c.bid)?.into_iter().find(|a| &a.account_id == acc_id);
        let Some(upi) = acc.and_then(|a| a.upi_id) else { return Ok(None) };
        let name = business::profile(conn, &c.bid)?.name;
        let enc = |v: &str| v.chars().map(|ch| if ch.is_ascii_alphanumeric() || "-_.@".contains(ch) { ch.to_string() } else { format!("%{:02X}", ch as u32 & 0xFF) }).collect::<String>();
        let amount = format!("{}.{:02}", d.balance / 100, d.balance % 100);
        let link = format!("upi://pay?pa={}&pn={}&am={}&cu=INR&tn={}", enc(&upi), enc(&name), amount, enc(&format!("Invoice {}", d.doc_number)));
        let code = qrcode::QrCode::new(link.as_bytes()).map_err(|_| ApiError::internal())?;
        let svg = code.render::<qrcode::render::svg::Color>().min_dimensions(140, 140).quiet_zone(true).build();
        Ok(Some(svg))
    })
}
