use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    Overflow,
    NegativeAmount,
    InvalidQuantity,
    InvalidRate(u32),
    DiscountExceedsAmount,
    UnknownState(String),
    InvalidBusinessState,
    InvalidGstin(String),
    InvalidDate,
    UnbalancedEntry(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Overflow => write!(f, "Amount is too large"),
            CoreError::NegativeAmount => write!(f, "Amount cannot be negative"),
            CoreError::InvalidQuantity => write!(f, "Quantity must be greater than zero"),
            CoreError::InvalidRate(r) => write!(f, "Rate {}.{:02}% is not valid", r / 100, r % 100),
            CoreError::DiscountExceedsAmount => write!(f, "Discount cannot be more than the amount"),
            CoreError::UnknownState(s) => write!(f, "Unknown state code '{s}'"),
            CoreError::InvalidBusinessState => write!(f, "Business state must be an Indian state or UT"),
            CoreError::InvalidGstin(why) => write!(f, "GSTIN is not valid: {why}"),
            CoreError::InvalidDate => write!(f, "Date is not valid"),
            CoreError::UnbalancedEntry(why) => write!(f, "Accounting entry is not balanced: {why}"),
        }
    }
}

impl std::error::Error for CoreError {}
