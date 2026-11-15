//! Calendar dates and Indian financial years (April–March by default).

use crate::error::CoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Date {
    pub fn new(year: i32, month: u8, day: u8) -> Result<Self, CoreError> {
        if !(1900..=9999).contains(&year) || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
            return Err(CoreError::InvalidDate);
        }
        Ok(Date { year, month, day })
    }

    /// Parses ISO `YYYY-MM-DD`.
    pub fn parse_iso(s: &str) -> Result<Self, CoreError> {
        let p: Vec<&str> = s.split('-').collect();
        if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
            return Err(CoreError::InvalidDate);
        }
        let y = p[0].parse().map_err(|_| CoreError::InvalidDate)?;
        let m = p[1].parse().map_err(|_| CoreError::InvalidDate)?;
        let d = p[2].parse().map_err(|_| CoreError::InvalidDate)?;
        Date::new(y, m, d)
    }

    pub fn next_day(&self) -> Date {
        if self.day < days_in_month(self.year, self.month) {
            Date { day: self.day + 1, ..*self }
        } else if self.month < 12 {
            Date { year: self.year, month: self.month + 1, day: 1 }
        } else {
            Date { year: self.year + 1, month: 1, day: 1 }
        }
    }

    /// First day of the month `n` months after this date's month.
    pub fn month_start_plus(&self, n: u32) -> Date {
        let total = (self.month as u32 - 1) + n;
        Date { year: self.year + (total / 12) as i32, month: (total % 12) as u8 + 1, day: 1 }
    }

    pub fn iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinancialYear {
    pub start: Date,
    pub end: Date,
}

impl FinancialYear {
    /// e.g. "2026-27"
    pub fn label(&self) -> String {
        if self.start.year == self.end.year {
            format!("{}", self.start.year)
        } else {
            format!("{}-{:02}", self.start.year, self.end.year % 100)
        }
    }

    pub fn contains(&self, d: Date) -> bool {
        self.start <= d && d <= self.end
    }
}

/// Financial year containing `d`, where the year starts on day 1 of `start_month`.
pub fn financial_year_for(d: Date, start_month: u8) -> Result<FinancialYear, CoreError> {
    if !(1..=12).contains(&start_month) {
        return Err(CoreError::InvalidDate);
    }
    let start_year = if d.month >= start_month { d.year } else { d.year - 1 };
    let start = Date::new(start_year, start_month, 1)?;
    let (end_year, end_month) = if start_month == 1 { (start_year, 12) } else { (start_year + 1, start_month - 1) };
    let end = Date::new(end_year, end_month, days_in_month(end_year, end_month))?;
    Ok(FinancialYear { start, end })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indian_fy() {
        let fy = financial_year_for(Date::new(2026, 11, 14).unwrap(), 4).unwrap();
        assert_eq!(fy.start.iso(), "2026-04-01");
        assert_eq!(fy.end.iso(), "2027-03-31");
        assert_eq!(fy.label(), "2026-27");
        let fy = financial_year_for(Date::new(2027, 3, 31).unwrap(), 4).unwrap();
        assert_eq!(fy.label(), "2026-27");
        let fy = financial_year_for(Date::new(2027, 4, 1).unwrap(), 4).unwrap();
        assert_eq!(fy.label(), "2027-28");
    }

    #[test]
    fn calendar_year_fy() {
        let fy = financial_year_for(Date::new(2028, 2, 29).unwrap(), 1).unwrap();
        assert_eq!(fy.label(), "2028");
        assert_eq!(fy.end.iso(), "2028-12-31");
    }

    #[test]
    fn date_stepping() {
        assert_eq!(Date::new(2026, 2, 28).unwrap().next_day().iso(), "2026-03-01");
        assert_eq!(Date::new(2028, 2, 28).unwrap().next_day().iso(), "2028-02-29");
        assert_eq!(Date::new(2026, 12, 31).unwrap().next_day().iso(), "2027-01-01");
        assert_eq!(Date::new(2026, 11, 14).unwrap().month_start_plus(3).iso(), "2027-02-01");
    }

    #[test]
    fn dates() {
        assert!(Date::new(2027, 2, 29).is_err());
        assert!(Date::new(2028, 2, 29).is_ok());
        assert_eq!(Date::parse_iso("2026-04-01").unwrap(), Date::new(2026, 4, 1).unwrap());
        assert!(Date::parse_iso("2026-4-1").is_err());
        assert!(Date::parse_iso("2026-13-01").is_err());
    }
}
