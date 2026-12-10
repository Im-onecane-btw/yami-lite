//! Numbers for display: significant digits, decimal comma by locale, grouped thousands.

/// Up to `precision` significant digits, trailing zeros dropped; scientific notation for
/// very large or tiny values. `group` separates thousands with a narrow space.
pub fn format_number(v: f64, precision: usize, comma: bool, group: bool) -> String {
    let v = if v == 0.0 { 0.0 } else { v }; // no "-0"
    let a = v.abs();
    if a != 0.0 && (a >= 1e15 || a < 1e-9) {
        let s = format!("{:.*e}", precision.saturating_sub(1).min(9), v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = trim_zeros(m);
        let m = if comma { m.replace('.', ",") } else { m };
        return format!("{m}e{e}");
    }
    let int_digits = if a < 1.0 {
        1
    } else {
        a.log10().floor() as usize + 1
    };
    let decimals = precision.saturating_sub(int_digits).min(15);
    let s = trim_zeros(&format!("{v:.decimals$}"));
    let (int, frac) = s
        .split_once('.')
        .map_or((s.as_str(), None), |(i, f)| (i, Some(f)));
    let int = if group {
        group_thousands(int)
    } else {
        int.to_owned()
    };
    match frac {
        Some(f) => format!("{int}{}{f}", if comma { ',' } else { '.' }),
        None => int,
    }
}

fn trim_zeros(s: &str) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s.to_owned()
    }
}

fn group_thousands(int: &str) -> String {
    let (sign, digits) = int.strip_prefix('-').map_or(("", int), |d| ("-", d));
    if digits.len() <= 4 {
        return int.to_owned();
    }
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    format!("{sign}{out}")
}

/// Whether the locale writes `2,5` rather than `2.5`.
pub fn locale_uses_comma() -> bool {
    let l = ["LC_ALL", "LC_NUMERIC", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    // Most European locales write 2,5; English and Chinese/Japanese/Korean write 2.5.
    let lang = l.split(['_', '.', '@']).next().unwrap_or("");
    !matches!(
        lang,
        "" | "C" | "POSIX" | "en" | "zh" | "ja" | "ko" | "he" | "th" | "hi"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_number(5.2426406871, 10, true, true), "5,242640687");
        assert_eq!(
            format_number(1099511627776.0, 10, false, true),
            "1\u{202f}099\u{202f}511\u{202f}627\u{202f}776"
        );
        assert_eq!(format_number(1234.0, 10, false, true), "1234");
        assert_eq!(format_number(-12345.5, 10, true, true), "-12\u{202f}345,5");
        assert_eq!(
            format_number(2f64.powi(64), 10, false, false),
            "1.844674407e19"
        );
        assert_eq!(format_number(-0.0, 10, false, false), "0");
    }
}
