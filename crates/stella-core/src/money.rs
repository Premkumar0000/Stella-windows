//! Money, quantity and rate types.
//!
//! Stella never uses floating point for money:
//! - [`Paise`]: amount in paise (1 rupee = 100 paise), `i64`.
//! - [`Qty`]: quantity in thousandths of a unit (1.5 kg = 1500), `i64`.
//! - [`Rate`]: a percentage in hundredths of a percent (18% = 1800, 0.25% = 25), `u32`.
//!
//! All multiplication goes through `i128` and rounds half away from zero.

use std::fmt;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

use crate::error::CoreError;

/// Hundredths of a percent in 100%.
pub const RATE_SCALE: i128 = 10_000;
/// Thousandths of a unit in one unit.
pub const QTY_SCALE: i128 = 1_000;

/// Integer division rounding half away from zero. `den` must be > 0.
pub(crate) fn div_round(num: i128, den: i128) -> i128 {
    debug_assert!(den > 0);
    let q = num / den;
    let r = num % den;
    if r.abs() * 2 >= den {
        q + num.signum()
    } else {
        q
    }
}

pub(crate) fn to_i64(v: i128) -> Result<i64, CoreError> {
    i64::try_from(v).map_err(|_| CoreError::Overflow)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Paise(pub i64);

impl Paise {
    pub const ZERO: Paise = Paise(0);

    pub fn from_rupees(rupees: i64) -> Self {
        Paise(rupees * 100)
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub fn checked_add(self, other: Paise) -> Result<Paise, CoreError> {
        self.0.checked_add(other.0).map(Paise).ok_or(CoreError::Overflow)
    }

    pub fn checked_sub(self, other: Paise) -> Result<Paise, CoreError> {
        self.0.checked_sub(other.0).map(Paise).ok_or(CoreError::Overflow)
    }

    /// `self × rate`, rounded to the nearest paisa.
    pub fn apply_rate(self, rate: Rate) -> Result<Paise, CoreError> {
        to_i64(div_round(self.0 as i128 * rate.0 as i128, RATE_SCALE)).map(Paise)
    }

    /// Round to the nearest whole rupee (half away from zero).
    pub fn round_to_rupee(self) -> Paise {
        Paise((div_round(self.0 as i128, 100) * 100) as i64)
    }

    /// Indian grouping: ₹12,34,567.89 (negative: -₹1,000.00).
    pub fn format_inr(self) -> String {
        let neg = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let rupees = abs / 100;
        let paise = abs % 100;
        let digits = rupees.to_string();
        let grouped = if digits.len() <= 3 {
            digits
        } else {
            let (head, last3) = digits.split_at(digits.len() - 3);
            let mut parts: Vec<&str> = Vec::new();
            let mut rest = head;
            while rest.len() > 2 {
                let (a, b) = rest.split_at(rest.len() - 2);
                parts.push(b);
                rest = a;
            }
            if !rest.is_empty() {
                parts.push(rest);
            }
            parts.reverse();
            format!("{},{}", parts.join(","), last3)
        };
        format!("{}₹{}.{:02}", if neg { "-" } else { "" }, grouped, paise)
    }
}

impl fmt::Display for Paise {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_inr())
    }
}

impl Add for Paise {
    type Output = Paise;
    fn add(self, rhs: Paise) -> Paise {
        Paise(self.0 + rhs.0)
    }
}
impl AddAssign for Paise {
    fn add_assign(&mut self, rhs: Paise) {
        self.0 += rhs.0;
    }
}
impl Sub for Paise {
    type Output = Paise;
    fn sub(self, rhs: Paise) -> Paise {
        Paise(self.0 - rhs.0)
    }
}
impl SubAssign for Paise {
    fn sub_assign(&mut self, rhs: Paise) {
        self.0 -= rhs.0;
    }
}
impl Neg for Paise {
    type Output = Paise;
    fn neg(self) -> Paise {
        Paise(-self.0)
    }
}
impl std::iter::Sum for Paise {
    fn sum<I: Iterator<Item = Paise>>(iter: I) -> Paise {
        iter.fold(Paise::ZERO, |a, b| a + b)
    }
}

/// Quantity in thousandths of a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Qty(pub i64);

impl Qty {
    pub fn units(n: i64) -> Self {
        Qty(n * 1000)
    }

    /// `qty × unit_price`, rounded to the nearest paisa.
    pub fn times(self, unit_price: Paise) -> Result<Paise, CoreError> {
        to_i64(div_round(self.0 as i128 * unit_price.0 as i128, QTY_SCALE)).map(Paise)
    }
}

/// Percentage in hundredths of a percent. 18% = `Rate(1800)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Rate(pub u32);

impl Rate {
    pub const ZERO: Rate = Rate(0);

    pub fn percent(p: u32) -> Self {
        Rate(p * 100)
    }

    pub fn validate(self) -> Result<Self, CoreError> {
        if self.0 as i128 > RATE_SCALE {
            Err(CoreError::InvalidRate(self.0))
        } else {
            Ok(self)
        }
    }
}

/// Splits `total` across `weights` proportionally, rounding each share and giving the remainder to
/// the largest weight so the shares always add up exactly to `total`.
pub fn distribute(total: Paise, weights: &[Paise]) -> Vec<Paise> {
    let sum: i128 = weights.iter().map(|w| w.0 as i128).sum();
    if weights.is_empty() || sum == 0 {
        return vec![Paise::ZERO; weights.len()];
    }
    let mut out: Vec<Paise> = weights.iter().map(|w| Paise(div_round(total.0 as i128 * w.0 as i128, sum) as i64)).collect();
    let allocated: i64 = out.iter().map(|p| p.0).sum();
    if let Some((i, _)) = weights.iter().enumerate().max_by_key(|(_, w)| w.0) {
        out[i].0 += total.0 - allocated;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distribute_adds_up() {
        let s = distribute(Paise(100), &[Paise(1), Paise(1), Paise(1)]);
        assert_eq!(s.iter().map(|p| p.0).sum::<i64>(), 100);
        assert_eq!(distribute(Paise(1000), &[Paise(3000), Paise(1000)]), vec![Paise(750), Paise(250)]);
        assert_eq!(distribute(Paise(50), &[Paise(0), Paise(0)]), vec![Paise::ZERO, Paise::ZERO]);
    }

    #[test]
    fn rounding_is_half_away_from_zero() {
        assert_eq!(div_round(5, 10), 1);
        assert_eq!(div_round(4, 10), 0);
        assert_eq!(div_round(-5, 10), -1);
        assert_eq!(div_round(-4, 10), 0);
        assert_eq!(div_round(15, 10), 2);
    }

    #[test]
    fn apply_rate() {
        // 18% of ₹100.00
        assert_eq!(Paise(10_000).apply_rate(Rate::percent(18)).unwrap(), Paise(1_800));
        // 18% of ₹0.03 = 0.54 paise → 1 paisa
        assert_eq!(Paise(3).apply_rate(Rate::percent(18)).unwrap(), Paise(1));
        // 0.25% of ₹1,000
        assert_eq!(Paise(100_000).apply_rate(Rate(25)).unwrap(), Paise(250));
    }

    #[test]
    fn qty_times_price() {
        // 1.5 kg × ₹40.00 = ₹60.00
        assert_eq!(Qty(1_500).times(Paise(4_000)).unwrap(), Paise(6_000));
        // 0.333 × ₹10.00 = ₹3.33
        assert_eq!(Qty(333).times(Paise(1_000)).unwrap(), Paise(333));
    }

    #[test]
    fn round_to_rupee() {
        assert_eq!(Paise(10_049).round_to_rupee(), Paise(10_000));
        assert_eq!(Paise(10_050).round_to_rupee(), Paise(10_100));
        assert_eq!(Paise(-10_050).round_to_rupee(), Paise(-10_100));
    }

    #[test]
    fn indian_format() {
        assert_eq!(Paise(0).format_inr(), "₹0.00");
        assert_eq!(Paise(99_999).format_inr(), "₹999.99");
        assert_eq!(Paise(100_000).format_inr(), "₹1,000.00");
        assert_eq!(Paise(12_345_678_90).format_inr(), "₹1,23,45,678.90");
        assert_eq!(Paise(-1_000_00).format_inr(), "-₹1,000.00");
        assert_eq!(Paise(1_00_000_00).format_inr(), "₹1,00,000.00");
    }

    #[test]
    fn overflow_is_an_error() {
        assert!(Paise(i64::MAX).checked_add(Paise(1)).is_err());
        assert!(Rate(10_001).validate().is_err());
    }
}
