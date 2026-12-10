//! JavaScript number conversions, reproduced exactly: APT's results depend on their quirks
//! (`Number("")` is 0, `parseInt("+20% (augmented)")` is 20, `NaN` when nothing parses).

fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// `parseInt(text, 10)`.
#[must_use]
pub fn parse_int(text: &str) -> f64 {
    let s = text.trim_start_matches(is_js_space);
    let (sign, digits) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    let end = digits.bytes().take_while(u8::is_ascii_digit).count();
    if end == 0 {
        return f64::NAN;
    }
    sign * digits[..end].parse::<f64>().unwrap_or(f64::NAN)
}

/// Length of the longest prefix of `s` that is a decimal literal (`StrDecimalLiteral`).
fn decimal_prefix(s: &str) -> usize {
    let b = s.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    if s[i..].starts_with("Infinity") {
        return i + "Infinity".len();
    }
    let int_digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    i += int_digits;
    let mut frac_digits = 0;
    if b.get(i) == Some(&b'.') {
        frac_digits = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if int_digits + frac_digits > 0 {
            i += 1 + frac_digits;
        }
    }
    if int_digits + frac_digits == 0 {
        return 0;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let exp_digits = b[j..].iter().take_while(|c| c.is_ascii_digit()).count();
        if exp_digits > 0 {
            i = j + exp_digits;
        }
    }
    i
}

fn decimal_value(literal: &str) -> f64 {
    match literal.trim_start_matches(['+', '-']) {
        "Infinity" if literal.starts_with('-') => f64::NEG_INFINITY,
        "Infinity" => f64::INFINITY,
        _ => literal.parse().unwrap_or(f64::NAN),
    }
}

/// `parseFloat(text)`.
#[must_use]
pub fn parse_float(text: &str) -> f64 {
    let s = text.trim_start_matches(is_js_space);
    match decimal_prefix(s) {
        0 => f64::NAN,
        n => decimal_value(&s[..n]),
    }
}

/// `Number(text)`.
#[must_use]
pub fn number(text: &str) -> f64 {
    let s = text.trim_matches(is_js_space);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = s.strip_prefix(prefix) {
            return u32::from_str_radix(digits, radix).map_or(f64::NAN, f64::from);
        }
    }
    if decimal_prefix(s) == s.len() {
        decimal_value(s)
    } else {
        f64::NAN
    }
}

/// JavaScript truthiness of a number (`Number(x) || undefined`).
#[must_use]
pub fn truthy(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

/// `Math.max` (NaN propagates).
#[must_use]
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}

/// `Math.min` (NaN propagates).
#[must_use]
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// `Math.sign`.
#[must_use]
pub fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else {
        x.signum()
    }
}

/// `Math.round`: halves round towards +∞.
#[must_use]
pub fn round(x: f64) -> f64 {
    let floor = x.floor();
    if x - floor >= 0.5 { floor + 1.0 } else { floor }
}

/// `String.prototype.slice(start, end)` with character indices (negative from the end).
#[must_use]
pub fn slice(s: &str, start: isize, end: isize) -> String {
    let n = isize::try_from(s.chars().count()).unwrap_or(isize::MAX);
    let clamp = |i: isize| if i < 0 { (n + i).max(0) } else { i.min(n) };
    let (a, b) = (clamp(start), clamp(end));
    if a >= b {
        return String::new();
    }
    s.chars()
        .skip(a.unsigned_abs())
        .take((b - a).unsigned_abs())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_int_like_js() {
        assert!((parse_int("+20% (augmented)") - 20.0).abs() < f64::EPSILON);
        assert!((parse_int(" -12abc") + 12.0).abs() < f64::EPSILON);
        assert!(parse_int("abc").is_nan());
        assert!(parse_int("").is_nan());
    }

    #[test]
    fn parse_float_like_js() {
        assert!((parse_float("1.55 (augmented)") - 1.55).abs() < f64::EPSILON);
        assert!((parse_float("5.00%") - 5.0).abs() < f64::EPSILON);
        assert!((parse_float(".5") - 0.5).abs() < f64::EPSILON);
        assert!(parse_float("x").is_nan());
    }

    #[test]
    fn number_like_js() {
        assert!(number("").abs() < f64::EPSILON);
        assert!((number(" 83 ") - 83.0).abs() < f64::EPSILON);
        assert!(number("83 (unmet)").is_nan());
        assert!(number("1e3") > 999.0);
        assert!(number("inf").is_nan());
    }
}
