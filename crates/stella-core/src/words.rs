//! Amounts in words using the Indian numbering system (lakh, crore), as printed on invoices.

use crate::money::Paise;

const ONES: [&str; 20] = [
    "", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten", "Eleven", "Twelve", "Thirteen",
    "Fourteen", "Fifteen", "Sixteen", "Seventeen", "Eighteen", "Nineteen",
];
const TENS: [&str; 10] = ["", "", "Twenty", "Thirty", "Forty", "Fifty", "Sixty", "Seventy", "Eighty", "Ninety"];

fn below_100(n: u64) -> String {
    if n < 20 {
        ONES[n as usize].to_string()
    } else {
        let t = TENS[(n / 10) as usize];
        let o = ONES[(n % 10) as usize];
        if o.is_empty() { t.to_string() } else { format!("{t} {o}") }
    }
}

fn below_1000(n: u64) -> String {
    let h = n / 100;
    let r = n % 100;
    match (h, r) {
        (0, _) => below_100(r),
        (_, 0) => format!("{} Hundred", ONES[h as usize]),
        _ => format!("{} Hundred {}", ONES[h as usize], below_100(r)),
    }
}

/// 12345678 → "One Crore Twenty Three Lakh Forty Five Thousand Six Hundred Seventy Eight"
pub fn number_in_words(mut n: u64) -> String {
    if n == 0 {
        return "Zero".into();
    }
    let mut parts = vec![];
    let crore = n / 1_00_00_000;
    n %= 1_00_00_000;
    if crore > 0 {
        parts.push(format!("{} Crore", number_in_words(crore)));
    }
    let lakh = n / 1_00_000;
    n %= 1_00_000;
    if lakh > 0 {
        parts.push(format!("{} Lakh", below_100(lakh)));
    }
    let thousand = n / 1000;
    n %= 1000;
    if thousand > 0 {
        parts.push(format!("{} Thousand", below_100(thousand)));
    }
    if n > 0 {
        parts.push(below_1000(n));
    }
    parts.join(" ")
}

/// ₹1,234.50 → "Rupees One Thousand Two Hundred Thirty Four and Fifty Paise Only"
pub fn rupees_in_words(p: Paise) -> String {
    let neg = p.0 < 0;
    let abs = p.0.unsigned_abs();
    let rupees = abs / 100;
    let paise = abs % 100;
    let mut s = format!("{}Rupees {}", if neg { "Minus " } else { "" }, number_in_words(rupees));
    if paise > 0 {
        s.push_str(&format!(" and {} Paise", below_100(paise)));
    }
    s.push_str(" Only");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indian_words() {
        assert_eq!(number_in_words(0), "Zero");
        assert_eq!(number_in_words(15), "Fifteen");
        assert_eq!(number_in_words(100), "One Hundred");
        assert_eq!(number_in_words(1_000), "One Thousand");
        assert_eq!(number_in_words(1_00_000), "One Lakh");
        assert_eq!(number_in_words(12_345_678), "One Crore Twenty Three Lakh Forty Five Thousand Six Hundred Seventy Eight");
        assert_eq!(rupees_in_words(Paise(123_450)), "Rupees One Thousand Two Hundred Thirty Four and Fifty Paise Only");
        assert_eq!(rupees_in_words(Paise(37_800)), "Rupees Three Hundred Seventy Eight Only");
    }
}
