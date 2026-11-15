//! Types sent to and from the UI. Money is always integer paise.

use serde::{Deserialize, Serialize};
use stella_db::auth::UserInfo;
use stella_db::business::BusinessSummary;
use stella_db::DbError;

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        ApiError { code: code.into(), message: message.into() }
    }

    pub fn internal() -> Self {
        ApiError::new("internal", "Something went wrong. Please restart Stella.")
    }
}

impl From<DbError> for ApiError {
    fn from(e: DbError) -> Self {
        if matches!(e, DbError::Sqlite(_) | DbError::Crypto(_)) {
            // Details stay in the local log; the UI only gets a safe message.
            eprintln!("[stella] {e}");
        }
        ApiError::new(e.code(), e.user_message())
    }
}

pub type ApiResult<T> = Result<T, ApiError>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserDto {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub is_owner: bool,
    pub has_pin: bool,
}

impl From<&UserInfo> for UserDto {
    fn from(u: &UserInfo) -> Self {
        UserDto {
            id: u.id.clone(),
            username: u.username.clone(),
            display_name: u.display_name.clone(),
            is_owner: u.is_owner,
            has_pin: u.has_pin,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessDto {
    pub id: String,
    pub name: String,
    pub gstin: Option<String>,
    pub gst_registration: String,
    pub state_code: String,
    pub current_fy_label: Option<String>,
}

impl From<BusinessSummary> for BusinessDto {
    fn from(b: BusinessSummary) -> Self {
        BusinessDto {
            id: b.id,
            name: b.name,
            gstin: b.gstin,
            gst_registration: b.gst_registration,
            state_code: b.state_code,
            current_fy_label: b.current_fy_label,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDto {
    pub user: UserDto,
    pub business: Option<BusinessDto>,
    pub permissions: Vec<String>,
    pub locked: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatusDto {
    pub ready: bool,
    pub error: Option<ApiError>,
    pub has_owner: bool,
    pub session: Option<SessionDto>,
    pub schema_version: i64,
    pub app_version: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateDto {
    pub code: &'static str,
    pub name: &'static str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewBusinessDto {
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardDto {
    /// `None` when the user lacks `dashboard.view_financials`.
    pub cash_in_hand: Option<i64>,
    pub bank_balance: Option<i64>,
    pub receivable: Option<i64>,
    pub payable: Option<i64>,
    pub bank_account_count: i64,
    pub stock_value: Option<i64>,
    pub low_stock_count: i64,
    pub sales_this_month: Option<i64>,
    pub sales_last_month: Option<i64>,
    pub received_this_month: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityDto {
    pub healthy: bool,
    pub sqlite_ok: bool,
    pub foreign_keys_ok: bool,
    pub unbalanced_entries: usize,
    pub audit_chain_ok: bool,
}

impl From<NewBusinessDto> for stella_db::business::NewBusiness {
    fn from(i: NewBusinessDto) -> Self {
        stella_db::business::NewBusiness {
            name: i.name,
            legal_name: i.legal_name,
            gst_registration: i.gst_registration,
            gstin: i.gstin,
            state_code: i.state_code,
            address_line1: i.address_line1,
            address_line2: i.address_line2,
            city: i.city,
            pincode: i.pincode,
            phone: i.phone,
            email: i.email,
            fy_start_month: i.fy_start_month,
            books_start_date: i.books_start_date,
        }
    }
}
