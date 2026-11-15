//! GST Unit Quantity Codes (UQC) used on invoices and in GSTR-1, plus HSN/SAC format checks.

pub const UNITS: &[(&str, &str)] = &[
    ("NOS", "Numbers"),
    ("PCS", "Pieces"),
    ("KGS", "Kilograms"),
    ("GMS", "Grams"),
    ("LTR", "Litres"),
    ("MLT", "Millilitres"),
    ("MTR", "Metres"),
    ("CMS", "Centimetres"),
    ("BOX", "Box"),
    ("PAC", "Packs"),
    ("DOZ", "Dozens"),
    ("BTL", "Bottles"),
    ("BAG", "Bags"),
    ("CTN", "Cartons"),
    ("SET", "Sets"),
    ("PRS", "Pairs"),
    ("UNT", "Units"),
    ("BDL", "Bundles"),
    ("ROL", "Rolls"),
    ("TON", "Tonnes"),
    ("QTL", "Quintals"),
    ("SQF", "Square feet"),
    ("SQM", "Square metres"),
    ("OTH", "Others"),
];

pub fn is_valid_unit(code: &str) -> bool {
    UNITS.iter().any(|(c, _)| *c == code)
}

/// HSN (goods) or SAC (services): 4, 6 or 8 digits.
pub fn is_valid_hsn_sac(code: &str) -> bool {
    matches!(code.len(), 4 | 6 | 8) && code.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_and_hsn() {
        assert!(is_valid_unit("KGS"));
        assert!(!is_valid_unit("kg"));
        assert!(is_valid_hsn_sac("1006"));
        assert!(is_valid_hsn_sac("998314"));
        assert!(!is_valid_hsn_sac("10063"));
        assert!(!is_valid_hsn_sac("10A6"));
    }
}
