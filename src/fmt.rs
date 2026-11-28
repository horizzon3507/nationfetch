//! Value formatting for the country info block.

/// Placeholder shown when the API has no value for a field.
pub const MISSING: &str = "unknown";

/// Thousands-separate a non-negative integer: 1234567 -> "1,234,567".
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// "lat/lng" with two decimals, or the placeholder when coordinates
/// are missing.
pub fn latlng(coords: &[f64]) -> String {
    match coords {
        [lat, lng, ..] => format!("{lat:.2}/{lng:.2}"),
        _ => MISSING.into(),
    }
}

/// Join displayable items with `sep`, or the placeholder when empty.
pub fn join_or_missing<I, T>(items: I, sep: &str) -> String
where
    I: IntoIterator<Item = T>,
    T: std::fmt::Display,
{
    let mut parts = items.into_iter().peekable();
    if parts.peek().is_none() {
        return MISSING.into();
    }
    parts.map(|p| p.to_string()).collect::<Vec<_>>().join(sep)
}

/// An optional-ish string field, or the placeholder when empty.
pub fn or_missing(value: &str) -> String {
    if value.is_empty() {
        MISSING.into()
    } else {
        value.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thousands_separates_every_three_digits() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(12), "12");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(thousands(1_000_000_000), "1,000,000,000");
    }

    #[test]
    fn latlng_formats_pairs_and_flags_missing() {
        assert_eq!(latlng(&[]), MISSING);
        assert_eq!(latlng(&[1.0]), MISSING);
        assert_eq!(latlng(&[48.8566, 2.3522]), "48.86/2.35");
        assert_eq!(latlng(&[48.8566, 2.3522, 0.0]), "48.86/2.35");
    }

    #[test]
    fn join_or_missing_separates_or_falls_back() {
        assert_eq!(join_or_missing(Vec::<&str>::new(), " | "), MISSING);
        assert_eq!(join_or_missing(["a"], " | "), "a");
        assert_eq!(join_or_missing(["a", "b", "c"], " | "), "a | b | c");
    }

    #[test]
    fn or_missing_falls_back_on_empty() {
        assert_eq!(or_missing(""), MISSING);
        assert_eq!(or_missing("x"), "x");
    }
}
