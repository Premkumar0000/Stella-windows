//! Double-entry rules and the default chart of accounts.

use crate::error::CoreError;
use crate::money::Paise;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Income,
    Expense,
}

impl AccountType {
    pub fn as_str(self) -> &'static str {
        match self {
            AccountType::Asset => "asset",
            AccountType::Liability => "liability",
            AccountType::Equity => "equity",
            AccountType::Income => "income",
            AccountType::Expense => "expense",
        }
    }

    /// Assets and expenses increase with debits; the rest with credits.
    pub fn debit_normal(self) -> bool {
        matches!(self, AccountType::Asset | AccountType::Expense)
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "asset" => AccountType::Asset,
            "liability" => AccountType::Liability,
            "equity" => AccountType::Equity,
            "income" => AccountType::Income,
            "expense" => AccountType::Expense,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalLine<A> {
    pub account: A,
    pub debit: Paise,
    pub credit: Paise,
}

/// A journal entry is valid when it has ≥ 2 lines, every line is one-sided and positive,
/// and total debits equal total credits.
pub fn validate_entry<A>(lines: &[JournalLine<A>]) -> Result<Paise, CoreError> {
    if lines.len() < 2 {
        return Err(CoreError::UnbalancedEntry("needs at least two lines".into()));
    }
    let mut dr = Paise::ZERO;
    let mut cr = Paise::ZERO;
    for l in lines {
        if l.debit.is_negative() || l.credit.is_negative() {
            return Err(CoreError::NegativeAmount);
        }
        if l.debit.is_zero() == l.credit.is_zero() {
            return Err(CoreError::UnbalancedEntry("each line must be either a debit or a credit".into()));
        }
        dr = dr.checked_add(l.debit)?;
        cr = cr.checked_add(l.credit)?;
    }
    if dr != cr {
        return Err(CoreError::UnbalancedEntry(format!("debits {dr} ≠ credits {cr}")));
    }
    Ok(dr)
}

/// Balance of an account in its natural direction (positive = normal balance).
pub fn natural_balance(kind: AccountType, debits: Paise, credits: Paise) -> Paise {
    if kind.debit_normal() {
        debits - credits
    } else {
        credits - debits
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AccountTemplate {
    pub code: &'static str,
    pub name: &'static str,
    pub kind: AccountType,
    /// Stable key used by posting rules; never shown to users.
    pub system_key: &'static str,
}

const fn acc(code: &'static str, name: &'static str, kind: AccountType, system_key: &'static str) -> AccountTemplate {
    AccountTemplate { code, name, kind, system_key }
}

/// Accounts created for every new business. Bank accounts, expense categories and
/// party sub-ledgers are added later by the user or by modules.
pub const DEFAULT_ACCOUNTS: &[AccountTemplate] = &[
    acc("1100", "Cash in Hand", AccountType::Asset, "cash"),
    acc("1300", "Accounts Receivable", AccountType::Asset, "receivable"),
    acc("1400", "Stock in Hand", AccountType::Asset, "inventory"),
    acc("1500", "Input CGST", AccountType::Asset, "input_cgst"),
    acc("1501", "Input SGST", AccountType::Asset, "input_sgst"),
    acc("1502", "Input UTGST", AccountType::Asset, "input_utgst"),
    acc("1503", "Input IGST", AccountType::Asset, "input_igst"),
    acc("1504", "Input Cess", AccountType::Asset, "input_cess"),
    acc("1600", "Fixed Assets", AccountType::Asset, "fixed_assets"),
    acc("2100", "Accounts Payable", AccountType::Liability, "payable"),
    acc("2200", "Output CGST", AccountType::Liability, "output_cgst"),
    acc("2201", "Output SGST", AccountType::Liability, "output_sgst"),
    acc("2202", "Output UTGST", AccountType::Liability, "output_utgst"),
    acc("2203", "Output IGST", AccountType::Liability, "output_igst"),
    acc("2204", "Output Cess", AccountType::Liability, "output_cess"),
    acc("2300", "Loans", AccountType::Liability, "loans"),
    acc("3100", "Owner's Capital", AccountType::Equity, "capital"),
    acc("3200", "Opening Balance Equity", AccountType::Equity, "opening_equity"),
    acc("3300", "Retained Earnings", AccountType::Equity, "retained_earnings"),
    acc("4100", "Sales", AccountType::Income, "sales"),
    acc("4200", "Other Income", AccountType::Income, "other_income"),
    acc("5100", "Purchases", AccountType::Expense, "purchases"),
    acc("5200", "General Expenses", AccountType::Expense, "expenses"),
    acc("5300", "Discount Allowed", AccountType::Expense, "discount_allowed"),
    acc("5400", "Round Off", AccountType::Expense, "round_off"),
    acc("5500", "Bad Debts", AccountType::Expense, "bad_debts"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn l(a: &'static str, d: i64, c: i64) -> JournalLine<&'static str> {
        JournalLine { account: a, debit: Paise(d), credit: Paise(c) }
    }

    #[test]
    fn balanced_sale_entry() {
        // Cash sale ₹1,180 = sales 1,000 + CGST 90 + SGST 90
        let e = [l("cash", 118_000, 0), l("sales", 0, 100_000), l("cgst", 0, 9_000), l("sgst", 0, 9_000)];
        assert_eq!(validate_entry(&e).unwrap(), Paise(118_000));
    }

    #[test]
    fn rejects_bad_entries() {
        assert!(validate_entry(&[l("cash", 100, 0)]).is_err());
        assert!(validate_entry(&[l("cash", 100, 0), l("sales", 0, 99)]).is_err());
        assert!(validate_entry(&[l("cash", 100, 100), l("sales", 0, 0)]).is_err());
        assert!(validate_entry(&[l("cash", -100, 0), l("sales", 0, -100)]).is_err());
    }

    #[test]
    fn natural_balances() {
        assert_eq!(natural_balance(AccountType::Asset, Paise(500), Paise(200)), Paise(300));
        assert_eq!(natural_balance(AccountType::Income, Paise(200), Paise(500)), Paise(300));
    }

    #[test]
    fn default_chart_is_unique() {
        let mut keys: Vec<_> = DEFAULT_ACCOUNTS.iter().map(|a| a.system_key).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), DEFAULT_ACCOUNTS.len());
        let mut codes: Vec<_> = DEFAULT_ACCOUNTS.iter().map(|a| a.code).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), DEFAULT_ACCOUNTS.len());
    }
}
