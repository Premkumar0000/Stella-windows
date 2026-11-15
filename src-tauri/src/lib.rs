mod api;
mod commands;
mod extras;
mod keystore;
mod modules;
mod printing;
mod restore;
mod state;

use std::sync::Mutex;

use tauri::Manager;

use state::{AppState, DbState};

/// Opens the encrypted database in the per-user app data directory
/// (never the installation directory, so updates cannot touch business data).
fn open_database(app: &tauri::AppHandle) -> DbState {
    let dir = match app.path().app_data_dir() {
        Ok(d) => d,
        Err(_) => return DbState::Failed { code: "storage", message: "Could not find the app data folder.".into() },
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return DbState::Failed { code: "storage", message: "Could not create the app data folder.".into() };
    }
    let path = dir.join("stella.db");
    let exists = path.exists();

    let key = match (keystore::load(), exists) {
        (Ok(k), _) => k,
        (Err(keystore::KeyError::Missing), false) => match keystore::create() {
            Ok(k) => k,
            Err(e) => {
                eprintln!("[stella] keystore: {e}");
                return DbState::Failed {
                    code: "keystore",
                    message: "Stella could not save its security key in the system keychain.".into(),
                };
            }
        },
        (Err(keystore::KeyError::Missing), true) => {
            return DbState::Failed {
                code: "key_missing",
                message: "Your data exists but its security key is missing from this computer's keychain. \
                          Restore from a backup, or contact support."
                    .into(),
            }
        }
        (Err(e), _) => {
            eprintln!("[stella] keystore: {e}");
            return DbState::Failed { code: "keystore", message: "Stella could not read the system keychain.".into() };
        }
    };

    match stella_db::open(&path, &key) {
        Ok(conn) => DbState::Ready(conn),
        Err(e) => {
            eprintln!("[stella] open database: {e}");
            DbState::Failed { code: e.code(), message: e.user_message() }
        }
    }
}

/// Development only: `STELLA_SEED_DEMO=1` adds sample data to the first business at startup.
#[cfg(debug_assertions)]
fn seed_demo_if_requested(db: &DbState) {
    if std::env::var("STELLA_SEED_DEMO").as_deref() != Ok("1") {
        return;
    }
    if let DbState::Ready(conn) = db {
        let target: Option<(String, String)> = conn
            .query_row(
                "SELECT b.id, u.id FROM businesses b JOIN users u ON u.is_owner = 1 WHERE b.archived_at IS NULL ORDER BY b.created_at LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        match target {
            Some((bid, uid)) => match stella_db::demo::seed(conn, &bid, &uid) {
                Ok(s) => eprintln!("[stella] sample data added: {s:?}"),
                Err(e) => eprintln!("[stella] sample data not added: {e}"),
            },
            None => eprintln!("[stella] sample data: no business yet"),
        }
    }
}

/// Development only: `STELLA_PDF_SELFTEST=<folder>` signs in as the owner, opens pages and writes
/// them to PDF through the real print path, so printing can be checked without clicking.
#[cfg(debug_assertions)]
fn pdf_selftest(app: tauri::AppHandle) {
    let Ok(dir) = std::env::var("STELLA_PDF_SELFTEST") else { return };
    std::thread::spawn(move || {
        let dir = std::path::PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        std::thread::sleep(std::time::Duration::from_secs(3));
        let state = app.state::<AppState>();
        let picked = state.with_db(|conn| {
            let (uid, uname, dname): (String, String, String) =
                conn.query_row("SELECT id, username, display_name FROM users WHERE is_owner = 1", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .map_err(|e| api::ApiError::new("selftest", e.to_string()))?;
            let bid: String = conn
                .query_row("SELECT id FROM businesses WHERE archived_at IS NULL ORDER BY created_at LIMIT 1", [], |r| r.get(0))
                .map_err(|e| api::ApiError::new("selftest", e.to_string()))?;
            let doc: String = conn
                .query_row(
                    "SELECT d.id FROM documents d WHERE d.business_id = ?1 AND d.doc_type = 'sale_invoice' AND d.status = 'issued'
                     ORDER BY (SELECT count(*) FROM document_lines l WHERE l.document_id = d.id) DESC, d.doc_date DESC LIMIT 1",
                    [&bid],
                    |r| r.get(0),
                )
                .map_err(|e| api::ApiError::new("selftest", e.to_string()))?;
            Ok((uid, uname, dname, bid, doc))
        });
        let Ok((uid, uname, dname, bid, doc)) = picked else {
            eprintln!("[stella] selftest: no invoice to print");
            return;
        };
        if let Ok(mut s) = state.session.lock() {
            *s = Some(state::Session {
                user: stella_db::auth::UserInfo { id: uid, username: uname, display_name: dname, is_owner: true, has_pin: false },
                business_id: Some(bid),
                locked: false,
                last_activity: std::time::Instant::now(),
            });
        }
        let Some(win) = app.get_webview_window("main") else { return };
        // Remember the paper setting so the thermal test can restore it afterwards.
        let saved_paper: Option<String> = state
            .with_db(|conn| Ok(conn.query_row("SELECT value FROM business_settings WHERE key = 'paper_size' LIMIT 1", [], |r| r.get(0)).ok()))
            .unwrap_or(None);
        let set_paper = |v: Option<&str>| {
            let _ = state.with_db(|conn| {
                let bid: String = conn.query_row("SELECT id FROM businesses ORDER BY created_at LIMIT 1", [], |r| r.get(0)).unwrap_or_default();
                match v {
                    Some(v) => conn.execute(
                        "INSERT INTO business_settings (business_id, key, value) VALUES (?1, 'paper_size', ?2)
                         ON CONFLICT (business_id, key) DO UPDATE SET value = excluded.value",
                        stella_db::params![bid, v],
                    ),
                    None => conn.execute("DELETE FROM business_settings WHERE business_id = ?1 AND key = 'paper_size'", [&bid]),
                }
                .ok();
                Ok(())
            });
        };
        for (name, url, paper) in [
            ("invoice-a4", format!("/documents/{doc}"), "A4"),
            ("invoice-thermal80", format!("/documents/{doc}"), "thermal80"),
            ("report-pl", "/reports?r=profit_loss".to_string(), "A4"),
            ("gst", "/gst".to_string(), "A4L"),
            ("report-sales", "/reports?r=sales".to_string(), "A4L"),
            ("sales-list", "/sales".to_string(), "A4"),
        ] {
            set_paper(if paper.starts_with("thermal") { Some(paper) } else { saved_paper.as_deref() });
            let _ = win.eval(&format!("location.href = '{url}'"));
            std::thread::sleep(std::time::Duration::from_secs(6));
            let _ = win.eval("window.dispatchEvent(new Event('stella-print-start'))");
            std::thread::sleep(std::time::Duration::from_millis(500));
            let out = dir.join(format!("{name}.pdf"));
            let _ = std::fs::remove_file(&out);
            let started = printing::run(&win, paper, Some(out.clone()));
            let ok = started.is_ok() && printing::wait_for_file(&out, std::time::Duration::from_secs(20));
            let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
            eprintln!("[stella] selftest {name}: started={started:?} written={ok} bytes={size}");
        }
        set_paper(saved_paper.as_deref());
        eprintln!("[stella] selftest done");
        if std::env::var("STELLA_UI_SMOKE").as_deref() == Ok("1") {
            let _ = win.eval("location.href = '/'");
            std::thread::sleep(std::time::Duration::from_secs(5));
            let _ = win.eval(include_str!("../smoke/ui-smoke.js"));
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Used only from Rust (save/open dialogs for backups and exports); the UI is not granted it.
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let db = open_database(app.handle());
            #[cfg(debug_assertions)]
            seed_demo_if_requested(&db);
            #[cfg(debug_assertions)]
            pdf_selftest(app.handle().clone());
            let db_path = app.path().app_data_dir().ok().map(|d| d.join("stella.db"));
            app.manage(AppState {
                db: Mutex::new(db),
                session: Mutex::new(None),
                db_path: Mutex::new(db_path),
                pending_restore: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::create_owner,
            commands::login,
            commands::logout,
            commands::lock,
            commands::unlock,
            commands::list_states,
            commands::list_businesses,
            commands::create_business,
            commands::select_business,
            commands::dashboard_summary,
            commands::verify_data,
            modules::list_parties,
            modules::get_party,
            modules::party_transactions,
            modules::create_party,
            modules::update_party,
            modules::list_units,
            modules::list_items,
            modules::get_item,
            modules::item_movements,
            modules::create_item,
            modules::update_item,
            modules::adjust_stock,
            modules::preview_document,
            modules::create_document,
            modules::list_documents,
            modules::get_document,
            modules::cancel_document,
            modules::record_payment,
            modules::list_payments,
            modules::list_money_accounts,
            modules::create_bank_account,
            modules::list_categories,
            modules::create_category,
            modules::create_cash_entry,
            modules::list_cash_entries,
            modules::cancel_cash_entry,
            modules::run_report,
            modules::gstr1_report,
            modules::export_report,
            modules::export_gstr1,
            modules::sales_trend,
            modules::recent_transactions,
            modules::get_business_profile,
            modules::update_business,
            modules::get_settings,
            modules::set_setting,
            modules::list_users,
            modules::list_roles,
            modules::add_user,
            modules::set_user_role,
            modules::set_user_active,
            modules::reset_user_password,
            modules::change_my_password,
            modules::set_my_pin,
            modules::add_sample_data,
            modules::create_backup,
            modules::choose_backup_file,
            modules::inspect_backup,
            modules::restore_backup,
            modules::document_upi_qr,
            extras::list_accounts,
            extras::transfer_money,
            extras::post_journal,
            extras::list_journals,
            extras::list_cheques,
            extras::set_cheque_status,
            extras::list_loans,
            extras::create_loan,
            extras::pay_loan,
            extras::list_warehouses,
            extras::create_warehouse,
            extras::transfer_stock,
            extras::item_warehouse_stock,
            extras::item_batches,
            extras::overdue_invoices,
            extras::share_document,
            extras::upload_logo,
            extras::get_logo,
            extras::remove_logo,
            extras::save_import_template,
            extras::import_csv,
            extras::export_gstr1_json,
            extras::print_page,
            extras::save_pdf,
            extras::dev_report,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Stella");
}
