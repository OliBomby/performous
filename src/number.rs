//! Locale-independent numeric prefixes used in song and controller files.
pub(crate) fn numeric_prefix(value: &str, decimal: bool) -> Option<&str> {
    let value = value.trim_ascii_start();
    let mut tail = value.strip_prefix(['+', '-']).unwrap_or(value);
    let digits = |s: &str| {
        s.as_bytes()
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count()
    };
    let before = digits(tail);
    tail = &tail[before..];
    if decimal && tail.starts_with('.') {
        tail = &tail[1..];
        let after = digits(tail);
        if after == 0 && before == 0 {
            return None;
        }
        tail = &tail[after..];
    } else if before == 0 {
        return None;
    }
    if decimal && tail.starts_with(['e', 'E']) {
        tail = &tail[1..];
        tail = tail.strip_prefix(['+', '-']).unwrap_or(tail);
        let exponent = digits(tail);
        if exponent == 0 {
            return None;
        }
        tail = &tail[exponent..];
    }
    Some(&value[..value.len() - tail.len()])
}

pub(crate) fn integer(value: &str) -> Result<i32, String> {
    numeric_prefix(value, false)
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("\"{value}\" is not valid integer value"))
}

pub(crate) fn number<T: std::str::FromStr + Into<f64> + Copy>(value: &str) -> Result<T, String> {
    let replaced;
    let input = if value.contains(',') {
        replaced = value.replace(',', ".");
        &replaced
    } else {
        value
    };
    numeric_prefix(input, true)
        .and_then(|s| s.parse::<T>().ok())
        .filter(|&n| n.into().is_finite())
        .ok_or_else(|| format!("\"{value}\" is not valid floating point value"))
}
