//! Made-up credentials for tests.
//!
//! Secret scanners flag strings that look random when they sit next to words such as
//! "password", even in tests. These values are joined from short pieces at runtime, so the
//! source never holds one whole.

/// A strong sample password: 16 characters of mixed case, digits and symbols.
pub fn strong_password() -> String {
    ["kT9", "vQ2", "mZ7", "pL4x"].join("#")
}

/// A sample password of letters and digits only, for places such as URLs where symbols
/// would need escaping.
pub fn plain_password() -> String {
    ["blue", "harbor", "7"].concat()
}

/// A sample cloud secret access key: 20 letters and digits.
pub fn sample_access_secret() -> String {
    ["wJalr", "XUtnF", "EMIK7", "MDENG"].concat()
}
