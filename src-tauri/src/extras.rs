//! Commands for accounting extras, godowns & batches, logo, CSV import, sharing and GSTR-1 JSON.

use base64::Engine;
use serde::Serialize;
use stella_db::{accounting, dashboard, documents, gstr, items, parties, permissions, settings, stock, Connection};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::api::{ApiError, ApiResult};
use crate::modules::{ctx, Ctx};
use crate::state::AppState;

fn require(conn: &Connection, c: &Ctx, perm: &str) -> ApiResult<()> {
    Ok(permissions::require(conn, &c.uid, &c.bid, perm)?)
}

// ---------- Accounting ----------

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> ApiResult<Vec<accounting::AccountRow>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.view")?;
        Ok(accounting::chart(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn transfer_money(state: State<'_, AppState>, from: String, to: String, amount: i64, date: String, note: Option<String>) -> ApiResult<String> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.manage")?;
        Ok(accounting::transfer(conn, &c.bid, &c.uid, &from, &to, amount, &date, note.as_deref())?)
    })
}

#[tauri::command]
pub async fn post_journal(state: State<'_, AppState>, date: String, narration: String, lines: Vec<accounting::JournalLineInput>) -> ApiResult<String> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "accounting.journal")?;
        Ok(accounting::post_journal(conn, &c.bid, &c.uid, &date, &narration, &lines)?)
    })
}

#[tauri::command]
pub async fn list_journals(state: State<'_, AppState>) -> ApiResult<Vec<accounting::JournalRow>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.view")?;
        Ok(accounting::list_journals(conn, &c.bid, 200)?)
    })
}

#[tauri::command]
pub async fn list_cheques(state: State<'_, AppState>) -> ApiResult<Vec<accounting::Cheque>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.view")?;
        Ok(accounting::cheques(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn set_cheque_status(state: State<'_, AppState>, payment_id: String, status: String, note: Option<String>) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.manage")?;
        Ok(accounting::set_cheque_status(conn, &c.bid, &c.uid, &payment_id, &status, note.as_deref())?)
    })
}

#[tauri::command]
pub async fn list_loans(state: State<'_, AppState>) -> ApiResult<Vec<accounting::Loan>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.view")?;
        Ok(accounting::loans(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn create_loan(state: State<'_, AppState>, input: accounting::LoanInput) -> ApiResult<accounting::Loan> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.manage")?;
        Ok(accounting::create_loan(conn, &c.bid, &c.uid, &input)?)
    })
}

#[tauri::command]
pub async fn pay_loan(state: State<'_, AppState>, loan_id: String, principal: i64, interest: i64, from_account: String, date: String) -> ApiResult<accounting::Loan> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "bank.manage")?;
        Ok(accounting::pay_loan(conn, &c.bid, &c.uid, &loan_id, principal, interest, &from_account, &date)?)
    })
}

// ---------- Godowns & batches ----------

#[tauri::command]
pub async fn list_warehouses(state: State<'_, AppState>) -> ApiResult<Vec<stock::Warehouse>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.view")?;
        Ok(stock::list(conn, &c.bid)?)
    })
}

#[tauri::command]
pub async fn create_warehouse(state: State<'_, AppState>, name: String, address: Option<String>) -> ApiResult<stock::Warehouse> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.edit")?;
        Ok(stock::create(conn, &c.bid, &c.uid, &name, address.as_deref())?)
    })
}

#[tauri::command]
pub async fn transfer_stock(
    state: State<'_, AppState>,
    item_id: String,
    qty: i64,
    from: String,
    to: String,
    date: String,
    batch_id: Option<String>,
) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "inventory.adjust")?;
        Ok(stock::transfer(conn, &c.bid, &c.uid, &item_id, qty, &from, &to, &date, batch_id.as_deref())?)
    })
}

#[tauri::command]
pub async fn item_warehouse_stock(state: State<'_, AppState>, item_id: String) -> ApiResult<Vec<stock::WarehouseStock>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.view")?;
        Ok(stock::item_by_warehouse(conn, &c.bid, &item_id)?)
    })
}

#[tauri::command]
pub async fn item_batches(state: State<'_, AppState>, item_id: String) -> ApiResult<Vec<stock::Batch>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "items.view")?;
        Ok(stock::batches(conn, &c.bid, &item_id)?)
    })
}

// ---------- Overdue & sharing ----------

#[tauri::command]
pub async fn overdue_invoices(state: State<'_, AppState>) -> ApiResult<Vec<dashboard::Overdue>> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "sales.view")?;
        Ok(dashboard::overdue(conn, &c.bid, 50)?)
    })
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn rupees(p: i64) -> String {
    stella_core::Paise(p).format_inr()
}

/// Opens WhatsApp (or the mail app) with a prepared message about a document. Stella never sends
/// anything itself: the person reviews and sends it. Only wa.me and mailto links can be opened.
#[tauri::command]
pub async fn share_document(state: State<'_, AppState>, id: String, channel: String, reminder: bool) -> ApiResult<()> {
    let c = ctx(&state)?;
    let (url, _) = state.with_db(|conn| {
        let d = documents::get(conn, &c.bid, &id)?;
        let side_perm = if d.doc_type.starts_with("purchase") { "purchases.view" } else { "sales.view" };
        require(conn, &c, side_perm)?;
        let biz = stella_db::business::profile(conn, &c.bid)?.name;
        let label = documents::label(&d.doc_type);
        let msg = if reminder {
            format!(
                "Dear {}, this is a friendly reminder that {} #{} dated {} has {} outstanding. Please arrange the payment at your earliest. Thank you — {}",
                d.party_name, label.to_lowercase(), d.doc_number, d.doc_date, rupees(d.balance), biz
            )
        } else {
            format!(
                "Dear {}, here are the details of {} #{} dated {}: total {}{}. Thank you for your business — {}",
                d.party_name,
                label.to_lowercase(),
                d.doc_number,
                d.doc_date,
                rupees(d.totals.grand_total),
                if d.balance > 0 { format!(", balance due {}", rupees(d.balance)) } else { String::new() },
                biz
            )
        };
        let url = match channel.as_str() {
            "whatsapp" => {
                let phone = d.party_phone.clone().unwrap_or_default().replace(['+', ' ', '-'], "");
                let phone = if phone.len() == 10 { format!("91{phone}") } else { phone };
                format!("https://wa.me/{}?text={}", phone, url_encode(&msg))
            }
            "email" => format!("mailto:?subject={}&body={}", url_encode(&format!("{label} #{} from {biz}", d.doc_number)), url_encode(&msg)),
            _ => return Err(ApiError::new("validation", "Unknown channel")),
        };
        Ok((url, ()))
    })?;
    if !(url.starts_with("https://wa.me/") || url.starts_with("mailto:")) {
        return Err(ApiError::internal());
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|_| ApiError::new("open_failed", "Could not open WhatsApp or the mail app"))
}

// ---------- Logo ----------

#[tauri::command]
pub async fn upload_logo(app: AppHandle, state: State<'_, AppState>) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    state.with_db(|conn| require(conn, &c, "business.edit"))?;
    let Some(path) = app.dialog().file().add_filter("Image", &["png", "jpg", "jpeg"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a file on this computer"))?;
    let meta = std::fs::metadata(&path).map_err(|_| ApiError::new("storage", "Could not read that file"))?;
    if meta.len() > 512 * 1024 {
        return Err(ApiError::new("validation", "Logo must be smaller than 512 KB"));
    }
    let bytes = std::fs::read(&path).map_err(|_| ApiError::new("storage", "Could not read that file"))?;
    state.with_db(|conn| {
        settings::set_logo(conn, &c.bid, &c.uid, &bytes)?;
        Ok(())
    })?;
    get_logo_inner(&state, &c)
}

fn get_logo_inner(state: &AppState, c: &Ctx) -> ApiResult<Option<String>> {
    state.with_db(|conn| {
        Ok(settings::get_logo(conn, &c.bid)?.map(|(mime, data)| format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(data))))
    })
}

#[tauri::command]
pub async fn get_logo(state: State<'_, AppState>) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    get_logo_inner(&state, &c)
}

#[tauri::command]
pub async fn remove_logo(state: State<'_, AppState>) -> ApiResult<()> {
    let c = ctx(&state)?;
    state.with_db(|conn| {
        require(conn, &c, "business.edit")?;
        Ok(settings::remove_logo(conn, &c.bid)?)
    })
}

// ---------- CSV import ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    created: usize,
    errors: Vec<String>,
}

const PARTY_HEADERS: &str = "name,type,gstin,state_code,phone,email,billing_address,credit_days,opening_balance";
const ITEM_HEADERS: &str = "name,type,hsn_sac,unit,sale_price,purchase_price,gst_rate,opening_stock,low_stock,category,barcode";

#[tauri::command]
pub async fn save_import_template(app: AppHandle, state: State<'_, AppState>, kind: String) -> ApiResult<Option<String>> {
    ctx(&state)?;
    let (name, body) = match kind.as_str() {
        "parties" => ("stella-parties-template.csv", format!("{PARTY_HEADERS}\nSri Lakshmi Stores,customer,,37,9848012345,,Vijayawada,15,0\n")),
        "items" => ("stella-items-template.csv", format!("{ITEM_HEADERS}\nToor Dal 1kg,goods,0713,PCS,165,138,5,100,20,Pulses,\n")),
        _ => return Err(ApiError::new("validation", "Unknown template")),
    };
    let Some(path) = app.dialog().file().add_filter("CSV", &["csv"]).set_file_name(name).blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a location on this computer"))?;
    std::fs::write(&path, body).map_err(|_| ApiError::new("storage", "Could not save the file"))?;
    Ok(Some(name.to_string()))
}

fn money(v: &str) -> Result<i64, String> {
    let t = v.trim().replace(',', "");
    if t.is_empty() {
        return Ok(0);
    }
    let neg = t.starts_with('-');
    let t = t.trim_start_matches('-');
    let (w, f) = t.split_once('.').unwrap_or((t, ""));
    if f.len() > 2 || !w.chars().all(|c| c.is_ascii_digit()) || !f.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("'{v}' is not an amount"));
    }
    let n: i64 = format!("{w}{f:0<2}").parse().map_err(|_| format!("'{v}' is not an amount"))?;
    Ok(if neg { -n } else { n })
}

fn scaled(v: &str, decimals: usize) -> Result<i64, String> {
    let t = v.trim();
    if t.is_empty() {
        return Ok(0);
    }
    let (w, f) = t.split_once('.').unwrap_or((t, ""));
    if f.len() > decimals || !w.chars().all(|c| c.is_ascii_digit()) || !f.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("'{v}' is not a number"));
    }
    format!("{w}{f:0<decimals$}").parse().map_err(|_| format!("'{v}' is not a number"))
}

#[tauri::command]
pub async fn import_csv(app: AppHandle, state: State<'_, AppState>, kind: String) -> ApiResult<Option<ImportResult>> {
    let c = ctx(&state)?;
    let perm = match kind.as_str() {
        "parties" => "parties.edit",
        "items" => "items.edit",
        _ => return Err(ApiError::new("validation", "Unknown import")),
    };
    state.with_db(|conn| require(conn, &c, perm))?;
    let Some(path) = app.dialog().file().add_filter("CSV", &["csv"]).blocking_pick_file() else { return Ok(None) };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a file on this computer"))?;
    if std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) > 5 * 1024 * 1024 {
        return Err(ApiError::new("validation", "File is larger than 5 MB"));
    }
    let mut rdr = csv::ReaderBuilder::new().flexible(true).trim(csv::Trim::All).from_path(&path).map_err(|_| ApiError::new("validation", "Could not read that CSV file"))?;
    let headers: Vec<String> = rdr.headers().map_err(|_| ApiError::new("validation", "The file has no header row"))?.iter().map(|h| h.to_lowercase()).collect();
    let col = |rec: &csv::StringRecord, name: &str| -> String { headers.iter().position(|h| h == name).and_then(|i| rec.get(i)).unwrap_or("").to_string() };
    let opt = |s: String| if s.trim().is_empty() { None } else { Some(s) };
    let today = state.with_db(|conn| Ok(conn.query_row("SELECT date('now','localtime')", [], |r| r.get::<_, String>(0)).unwrap_or_default()))?;
    let mut res = ImportResult { created: 0, errors: vec![] };
    for (i, rec) in rdr.records().enumerate() {
        let row = i + 2;
        let Ok(rec) = rec else {
            res.errors.push(format!("Row {row}: could not read"));
            continue;
        };
        if res.errors.len() > 200 {
            break;
        }
        let outcome: Result<(), String> = (|| {
            if kind == "parties" {
                let gstin = opt(col(&rec, "gstin"));
                let ptype = match col(&rec, "type").to_lowercase().as_str() {
                    "supplier" => "supplier",
                    "both" => "both",
                    _ => "customer",
                };
                let input = parties::PartyInput {
                    name: col(&rec, "name"),
                    party_type: ptype.into(),
                    gst_treatment: if gstin.is_some() { "registered".into() } else { "unregistered".into() },
                    gstin: gstin.clone(),
                    state_code: if gstin.is_some() { None } else { opt(col(&rec, "state_code")) },
                    phone: opt(col(&rec, "phone")),
                    email: opt(col(&rec, "email")),
                    billing_address: opt(col(&rec, "billing_address")),
                    shipping_address: None,
                    credit_limit: None,
                    credit_days: col(&rec, "credit_days").trim().parse().ok(),
                    opening_balance: money(&col(&rec, "opening_balance"))?,
                    opening_date: Some(today.clone()),
                };
                state.with_db(|conn| Ok(parties::create(conn, &c.bid, &c.uid, &input)?)).map(|_| ()).map_err(|e| e.message)
            } else {
                let service = col(&rec, "type").to_lowercase() == "service";
                let input = items::ItemInput {
                    name: col(&rec, "name"),
                    item_type: if service { "service".into() } else { "goods".into() },
                    code: None,
                    barcode: opt(col(&rec, "barcode")),
                    hsn_sac: opt(col(&rec, "hsn_sac")),
                    unit_code: { let u = col(&rec, "unit").to_uppercase(); if u.is_empty() { "PCS".into() } else { u } },
                    category: opt(col(&rec, "category")),
                    sale_price: money(&col(&rec, "sale_price"))?,
                    sale_price_includes_tax: false,
                    purchase_price: money(&col(&rec, "purchase_price"))?,
                    purchase_price_includes_tax: false,
                    mrp: None,
                    gst_rate: scaled(&col(&rec, "gst_rate"), 2)? as u32,
                    cess_rate: 0,
                    track_stock: !service,
                    track_batches: false,
                    low_stock_qty: { let l = scaled(&col(&rec, "low_stock"), 3)?; if l > 0 { Some(l) } else { None } },
                    description: None,
                    opening_qty: scaled(&col(&rec, "opening_stock"), 3)?,
                    opening_rate: money(&col(&rec, "purchase_price"))?,
                    opening_date: Some(today.clone()),
                };
                state.with_db(|conn| Ok(items::create(conn, &c.bid, &c.uid, &input)?)).map(|_| ()).map_err(|e| e.message)
            }
        })();
        match outcome {
            Ok(()) => res.created += 1,
            Err(e) => res.errors.push(format!("Row {row}: {e}")),
        }
    }
    Ok(Some(res))
}

// ---------- GSTR-1 JSON ----------

#[tauri::command]
pub async fn export_gstr1_json(app: AppHandle, state: State<'_, AppState>, from: String, to: String) -> ApiResult<Option<String>> {
    let c = ctx(&state)?;
    let json = state.with_db(|conn| {
        require(conn, &c, "gst.view")?;
        Ok(gstr::gstr1_json(conn, &c.bid, &from, &to)?)
    })?;
    let fp = json["fp"].as_str().unwrap_or("period").to_string();
    let name = format!("GSTR1_{}_{}.json", json["gstin"].as_str().unwrap_or(""), fp);
    let body = serde_json::to_string_pretty(&json).map_err(|_| ApiError::internal())?;
    let Some(path) = app.dialog().file().add_filter("JSON", &["json"]).set_file_name(&name).blocking_save_file() else { return Ok(None) };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a location on this computer"))?;
    std::fs::write(&path, body).map_err(|_| ApiError::new("storage", "Could not save the file"))?;
    Ok(Some(name))
}

// ---------- Printing ----------

/// Opens the operating system's print dialog for what is on screen (see `printing.rs`).
#[tauri::command]
pub async fn print_page(window: tauri::WebviewWindow, paper: Option<String>) -> ApiResult<()> {
    crate::printing::run(&window, paper.as_deref().unwrap_or("A4"), None).map_err(|e| ApiError::new("print_failed", e))
}

/// Saves what is on screen as a PDF file chosen by the user.
#[tauri::command]
pub async fn save_pdf(app: AppHandle, window: tauri::WebviewWindow, paper: Option<String>, file_name: String) -> ApiResult<Option<String>> {
    let safe: String = file_name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_ .#".contains(c) { c } else { '-' }).collect();
    let Some(path) = app.dialog().file().add_filter("PDF", &["pdf"]).set_file_name(format!("{safe}.pdf")).blocking_save_file() else {
        return Ok(None);
    };
    let path = path.into_path().map_err(|_| ApiError::new("storage", "Choose a location on this computer"))?;
    let _ = std::fs::remove_file(&path);
    crate::printing::run(&window, paper.as_deref().unwrap_or("A4"), Some(path.clone())).map_err(|e| ApiError::new("print_failed", e))?;
    if !crate::printing::wait_for_file(&path, std::time::Duration::from_secs(20)) {
        return Err(ApiError::new("print_failed", "The PDF could not be created"));
    }
    Ok(path.file_name().map(|f| f.to_string_lossy().to_string()))
}

// ---------- Development diagnostics ----------

/// Receives UI smoke-test results (debug builds only; does nothing in release builds).
#[tauri::command]
pub async fn dev_report(page: String, data: String) -> ApiResult<()> {
    #[cfg(debug_assertions)]
    eprintln!("[smoke] {page} {data}");
    #[cfg(not(debug_assertions))]
    let _ = (page, data);
    Ok(())
}
