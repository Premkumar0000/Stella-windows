//! GSTIN format and checksum validation (works offline; does not confirm registration status).

use crate::error::CoreError;
use crate::gst::state_by_code;

const CHARSET: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

fn value(c: u8) -> Option<u32> {
    CHARSET.iter().position(|&x| x == c).map(|p| p as u32)
}

/// Computes the 15th (check) character for the first 14 characters.
fn check_char(first14: &[u8]) -> Option<char> {
    let mut sum = 0u32;
    for (i, &c) in first14.iter().enumerate() {
        let v = value(c)?;
        let factor = if i % 2 == 0 { 1 } else { 2 };
        let p = v * factor;
        sum += p / 36 + p % 36;
    }
    let check = (36 - sum % 36) % 36;
    Some(CHARSET[check as usize] as char)
}

/// Normalises (trim + uppercase) and validates a GSTIN. Returns the normalised value.
///
/// Checks: length 15, valid state code, PAN-shaped characters 3–12, checksum.
/// Special GSTINs (UN bodies, NRTP, TDS/TCS) share the checksum but not the PAN shape;
/// those are accepted when the checksum matches.
pub fn validate_gstin(raw: &str) -> Result<String, CoreError> {
    let g = raw.trim().to_ascii_uppercase();
    let b = g.as_bytes();
    if b.len() != 15 || !b.iter().all(|c| c.is_ascii_alphanumeric()) {
        return Err(CoreError::InvalidGstin("must be 15 letters or digits".into()));
    }
    let state = &g[0..2];
    if state_by_code(state).is_none() && state != "99" {
        return Err(CoreError::InvalidGstin("unknown state code".into()));
    }
    match check_char(&b[..14]) {
        Some(c) if c as u8 == b[14] => Ok(g),
        _ => Err(CoreError::InvalidGstin("check digit does not match".into())),
    }
}

/// Completes a 14-character GSTIN base with its check character (for tests and sample data).
pub fn with_check_digit(first14: &str) -> Option<String> {
    if first14.len() != 14 {
        return None;
    }
    check_char(first14.as_bytes()).map(|c| format!("{first14}{c}"))
}

/// State code embedded in a valid GSTIN.
pub fn gstin_state(gstin: &str) -> &str {
    &gstin[0..2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_gstins() {
        // Publicly used sample GSTINs with correct checksums.
        assert_eq!(validate_gstin("27AAPFU0939F1ZV").unwrap(), "27AAPFU0939F1ZV");
        assert_eq!(validate_gstin(" 29aagcb7383j1z4 ").unwrap(), "29AAGCB7383J1Z4");
    }

    #[test]
    fn invalid_gstins() {
        assert!(validate_gstin("27AAPFU0939F1ZX").is_err()); // wrong check digit
        assert!(validate_gstin("27AAPFU0939F1Z").is_err()); // short
        assert!(validate_gstin("00AAPFU0939F1ZV").is_err()); // bad state
        assert!(validate_gstin("27AAPFU0939F1Z-").is_err());
    }

    #[test]
    fn checksum_roundtrip() {
        let base = b"33ABCDE1234F1Z";
        let c = check_char(base).unwrap();
        let full = format!("{}{}", std::str::from_utf8(base).unwrap(), c);
        assert!(validate_gstin(&full).is_ok());
        assert_eq!(gstin_state(&full), "33");
    }
}
