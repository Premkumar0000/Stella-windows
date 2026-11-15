//! GST rules: states, place of supply, and line/invoice tax calculation.
//!
//! Rules implemented here (all amounts in paise, see `money`):
//! - Same state (business state == place of supply) → CGST + SGST, or CGST + UTGST
//!   for Union Territories **without** a legislature.
//! - Different state, export (96) or other territory (97) → IGST.
//! - Tax-exclusive price: taxable = qty × price − discount; each tax = taxable × rate, rounded per line.
//!   CGST and SGST/UTGST are each computed at half the rate, so they are always equal.
//! - Tax-inclusive price: the line total is exactly the inclusive amount the customer sees.
//!   taxable = round(inclusive ÷ (1 + gst + cess)); the remaining paise are tax. For intra-state,
//!   an odd paisa goes to CGST.
//! - Cess is ad valorem on the taxable value.
//!
//! Rates are passed in, never hard-coded: rate slabs change (e.g. the 2025 rate rationalisation),
//! and issued invoices keep the rate they were issued with.

use crate::error::CoreError;
use crate::money::{div_round, to_i64, Paise, Qty, Rate, RATE_SCALE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// Two-digit GST state code, e.g. "27".
    pub code: &'static str,
    pub name: &'static str,
    /// Union Territory without its own legislature → UTGST instead of SGST.
    pub utgst: bool,
    /// False for historical codes that should not be chosen for new records.
    pub active: bool,
}

const fn st(code: &'static str, name: &'static str, utgst: bool, active: bool) -> State {
    State { code, name, utgst, active }
}

/// GST state codes. Delhi (07), Puducherry (34) and Jammu & Kashmir (01) have legislatures and
/// levy SGST; the other UTs levy UTGST.
pub const STATES: &[State] = &[
    st("01", "Jammu and Kashmir", false, true),
    st("02", "Himachal Pradesh", false, true),
    st("03", "Punjab", false, true),
    st("04", "Chandigarh", true, true),
    st("05", "Uttarakhand", false, true),
    st("06", "Haryana", false, true),
    st("07", "Delhi", false, true),
    st("08", "Rajasthan", false, true),
    st("09", "Uttar Pradesh", false, true),
    st("10", "Bihar", false, true),
    st("11", "Sikkim", false, true),
    st("12", "Arunachal Pradesh", false, true),
    st("13", "Nagaland", false, true),
    st("14", "Manipur", false, true),
    st("15", "Mizoram", false, true),
    st("16", "Tripura", false, true),
    st("17", "Meghalaya", false, true),
    st("18", "Assam", false, true),
    st("19", "West Bengal", false, true),
    st("20", "Jharkhand", false, true),
    st("21", "Odisha", false, true),
    st("22", "Chhattisgarh", false, true),
    st("23", "Madhya Pradesh", false, true),
    st("24", "Gujarat", false, true),
    st("25", "Daman and Diu (before 2020 merger)", true, false),
    st("26", "Dadra and Nagar Haveli and Daman and Diu", true, true),
    st("27", "Maharashtra", false, true),
    st("28", "Andhra Pradesh (before 2014 division)", false, false),
    st("29", "Karnataka", false, true),
    st("30", "Goa", false, true),
    st("31", "Lakshadweep", true, true),
    st("32", "Kerala", false, true),
    st("33", "Tamil Nadu", false, true),
    st("34", "Puducherry", false, true),
    st("35", "Andaman and Nicobar Islands", true, true),
    st("36", "Telangana", false, true),
    st("37", "Andhra Pradesh", false, true),
    st("38", "Ladakh", true, true),
    st("96", "Foreign Country", false, true),
    st("97", "Other Territory", false, true),
];

pub fn state_by_code(code: &str) -> Option<&'static State> {
    STATES.iter().find(|s| s.code == code)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supply {
    /// Same state. `utgst` = true when the state is a UT without legislature.
    Intra { utgst: bool },
    Inter,
}

/// Decide CGST+SGST/UTGST vs IGST.
pub fn supply_type(business_state: &str, place_of_supply: &str) -> Result<Supply, CoreError> {
    let biz = state_by_code(business_state).ok_or_else(|| CoreError::UnknownState(business_state.into()))?;
    let pos = state_by_code(place_of_supply).ok_or_else(|| CoreError::UnknownState(place_of_supply.into()))?;
    if matches!(biz.code, "96" | "97") {
        return Err(CoreError::InvalidBusinessState);
    }
    if biz.code == pos.code {
        Ok(Supply::Intra { utgst: biz.utgst })
    } else {
        Ok(Supply::Inter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Discount {
    None,
    Percent(Rate),
    Amount(Paise),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineInput {
    pub qty: Qty,
    pub unit_price: Paise,
    pub price_includes_tax: bool,
    pub discount: Discount,
    pub gst_rate: Rate,
    pub cess_rate: Rate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LineTax {
    /// qty × unit price (before discount; inclusive of tax if the price was).
    pub gross: Paise,
    pub discount: Paise,
    pub taxable: Paise,
    pub cgst: Paise,
    pub sgst: Paise,
    pub utgst: Paise,
    pub igst: Paise,
    pub cess: Paise,
    pub total: Paise,
}

impl LineTax {
    pub fn total_tax(&self) -> Paise {
        self.cgst + self.sgst + self.utgst + self.igst + self.cess
    }
}

fn split_intra(gst: Paise, utgst: bool) -> (Paise, Paise, Paise) {
    let cgst = Paise(div_round(gst.0 as i128, 2) as i64);
    let state_part = gst - cgst;
    if utgst {
        (cgst, Paise::ZERO, state_part)
    } else {
        (cgst, state_part, Paise::ZERO)
    }
}

pub fn compute_line(input: &LineInput, supply: Supply) -> Result<LineTax, CoreError> {
    if input.qty.0 <= 0 {
        return Err(CoreError::InvalidQuantity);
    }
    if input.unit_price.is_negative() {
        return Err(CoreError::NegativeAmount);
    }
    let gst_rate = input.gst_rate.validate()?;
    let cess_rate = input.cess_rate.validate()?;

    let gross = input.qty.times(input.unit_price)?;
    let discount = match input.discount {
        Discount::None => Paise::ZERO,
        Discount::Percent(r) => gross.apply_rate(r.validate()?)?,
        Discount::Amount(a) => {
            if a.is_negative() {
                return Err(CoreError::NegativeAmount);
            }
            a
        }
    };
    if discount > gross {
        return Err(CoreError::DiscountExceedsAmount);
    }
    let after_discount = gross.checked_sub(discount)?;

    let mut out = LineTax { gross, discount, ..Default::default() };

    if input.price_includes_tax {
        let den = RATE_SCALE + gst_rate.0 as i128 + cess_rate.0 as i128;
        let taxable = Paise(to_i64(div_round(after_discount.0 as i128 * RATE_SCALE, den))?);
        let cess = taxable.apply_rate(cess_rate)?;
        let gst = after_discount - taxable - cess;
        out.taxable = taxable;
        out.cess = cess;
        match supply {
            Supply::Inter => out.igst = gst,
            Supply::Intra { utgst } => {
                let (c, s, u) = split_intra(gst, utgst);
                out.cgst = c;
                out.sgst = s;
                out.utgst = u;
            }
        }
        out.total = after_discount;
    } else {
        let taxable = after_discount;
        out.taxable = taxable;
        out.cess = taxable.apply_rate(cess_rate)?;
        match supply {
            Supply::Inter => out.igst = taxable.apply_rate(gst_rate)?,
            Supply::Intra { utgst } => {
                // Each half at rate/2, rounded independently so CGST == SGST/UTGST.
                let half = Paise(to_i64(div_round(taxable.0 as i128 * gst_rate.0 as i128, RATE_SCALE * 2))?);
                out.cgst = half;
                if utgst {
                    out.utgst = half;
                } else {
                    out.sgst = half;
                }
            }
        }
        out.total = taxable.checked_add(out.total_tax())?;
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InvoiceTotals {
    pub gross: Paise,
    pub discount: Paise,
    pub taxable: Paise,
    pub cgst: Paise,
    pub sgst: Paise,
    pub utgst: Paise,
    pub igst: Paise,
    pub cess: Paise,
    /// Sum of line totals before round-off.
    pub subtotal: Paise,
    /// Amount added (+) or removed (−) to reach a whole rupee.
    pub round_off: Paise,
    pub grand_total: Paise,
}

pub fn summarize(lines: &[LineTax], round_to_rupee: bool) -> Result<InvoiceTotals, CoreError> {
    let mut t = InvoiceTotals::default();
    for l in lines {
        t.gross = t.gross.checked_add(l.gross)?;
        t.discount = t.discount.checked_add(l.discount)?;
        t.taxable = t.taxable.checked_add(l.taxable)?;
        t.cgst = t.cgst.checked_add(l.cgst)?;
        t.sgst = t.sgst.checked_add(l.sgst)?;
        t.utgst = t.utgst.checked_add(l.utgst)?;
        t.igst = t.igst.checked_add(l.igst)?;
        t.cess = t.cess.checked_add(l.cess)?;
        t.subtotal = t.subtotal.checked_add(l.total)?;
    }
    t.grand_total = if round_to_rupee { t.subtotal.round_to_rupee() } else { t.subtotal };
    t.round_off = t.grand_total - t.subtotal;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(qty: i64, price: i64, incl: bool, rate: u32) -> LineInput {
        LineInput {
            qty: Qty(qty),
            unit_price: Paise(price),
            price_includes_tax: incl,
            discount: Discount::None,
            gst_rate: Rate(rate),
            cess_rate: Rate::ZERO,
        }
    }

    #[test]
    fn supply_types() {
        assert_eq!(supply_type("27", "27").unwrap(), Supply::Intra { utgst: false });
        assert_eq!(supply_type("27", "29").unwrap(), Supply::Inter);
        assert_eq!(supply_type("04", "04").unwrap(), Supply::Intra { utgst: true });
        // Delhi has a legislature → SGST, not UTGST
        assert_eq!(supply_type("07", "07").unwrap(), Supply::Intra { utgst: false });
        assert_eq!(supply_type("27", "96").unwrap(), Supply::Inter);
        assert!(supply_type("27", "99").is_err());
        assert!(supply_type("96", "27").is_err());
    }

    #[test]
    fn exclusive_intra_18() {
        // 2 × ₹500.00 at 18% → taxable 1000.00, CGST 90.00, SGST 90.00
        let t = compute_line(&line(2_000, 50_000, false, 1800), Supply::Intra { utgst: false }).unwrap();
        assert_eq!(t.taxable, Paise(100_000));
        assert_eq!(t.cgst, Paise(9_000));
        assert_eq!(t.sgst, Paise(9_000));
        assert_eq!(t.igst, Paise::ZERO);
        assert_eq!(t.total, Paise(118_000));
    }

    #[test]
    fn exclusive_inter_igst() {
        let t = compute_line(&line(1_000, 99_999, false, 1200), Supply::Inter).unwrap();
        // 12% of 999.99 = 119.9988 → 120.00
        assert_eq!(t.igst, Paise(12_000));
        assert_eq!(t.total, Paise(111_999));
    }

    #[test]
    fn exclusive_utgst() {
        let t = compute_line(&line(1_000, 10_000, false, 500), Supply::Intra { utgst: true }).unwrap();
        assert_eq!(t.cgst, Paise(250));
        assert_eq!(t.utgst, Paise(250));
        assert_eq!(t.sgst, Paise::ZERO);
    }

    #[test]
    fn inclusive_total_is_exact() {
        // MRP ₹100.00 incl. 18%: taxable = 84.75, tax = 15.25 → CGST 7.63 (odd paisa), SGST 7.62
        let t = compute_line(&line(1_000, 10_000, true, 1800), Supply::Intra { utgst: false }).unwrap();
        assert_eq!(t.taxable, Paise(8_475));
        assert_eq!(t.cgst + t.sgst, Paise(1_525));
        assert_eq!(t.cgst, Paise(763));
        assert_eq!(t.sgst, Paise(762));
        assert_eq!(t.total, Paise(10_000));
    }

    #[test]
    fn inclusive_with_cess() {
        // ₹1,280.00 incl. 28% GST + 12% cess → taxable = 1280/1.40 = 914.29
        let mut l = line(1_000, 128_000, true, 2800);
        l.cess_rate = Rate::percent(12);
        let t = compute_line(&l, Supply::Inter).unwrap();
        assert_eq!(t.taxable, Paise(91_429));
        assert_eq!(t.cess, Paise(10_971)); // 12% of 914.29 = 109.71
        assert_eq!(t.igst, Paise(128_000 - 91_429 - 10_971));
        assert_eq!(t.total, Paise(128_000));
    }

    #[test]
    fn discounts() {
        let mut l = line(1_000, 10_000, false, 1800);
        l.discount = Discount::Percent(Rate::percent(10));
        let t = compute_line(&l, Supply::Inter).unwrap();
        assert_eq!(t.discount, Paise(1_000));
        assert_eq!(t.taxable, Paise(9_000));
        assert_eq!(t.igst, Paise(1_620));

        l.discount = Discount::Amount(Paise(2_500));
        let t = compute_line(&l, Supply::Inter).unwrap();
        assert_eq!(t.taxable, Paise(7_500));

        l.discount = Discount::Amount(Paise(10_001));
        assert_eq!(compute_line(&l, Supply::Inter), Err(CoreError::DiscountExceedsAmount));
    }

    #[test]
    fn zero_rated_and_validation() {
        let t = compute_line(&line(3_000, 1_234, false, 0), Supply::Inter).unwrap();
        assert_eq!(t.total, Paise(3_702));
        assert_eq!(t.total_tax(), Paise::ZERO);
        assert_eq!(compute_line(&line(0, 100, false, 0), Supply::Inter), Err(CoreError::InvalidQuantity));
        assert_eq!(compute_line(&line(1, -1, false, 0), Supply::Inter), Err(CoreError::NegativeAmount));
        assert!(compute_line(&line(1, 1, false, 10_001), Supply::Inter).is_err());
    }

    #[test]
    fn invoice_round_off() {
        let a = compute_line(&line(1_000, 10_050, false, 0), Supply::Inter).unwrap();
        let b = compute_line(&line(1_000, 1_000, false, 1800), Supply::Intra { utgst: false }).unwrap();
        let t = summarize(&[a, b], true).unwrap();
        // 100.50 + 11.80 = 112.30 → 112.00, round-off −0.30
        assert_eq!(t.subtotal, Paise(11_230));
        assert_eq!(t.grand_total, Paise(11_200));
        assert_eq!(t.round_off, Paise(-30));
        let t = summarize(&[a, b], false).unwrap();
        assert_eq!(t.round_off, Paise::ZERO);
    }

    #[test]
    fn state_table_is_consistent() {
        let mut codes: Vec<_> = STATES.iter().map(|s| s.code).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), STATES.len(), "duplicate state code");
        assert!(STATES.iter().all(|s| s.code.len() == 2));
    }
}
