//! Calculator: answers a query that is a math expression with one row above the list.
//! Enter copies the result.

mod eval;

use crate::base::{
    Action, Config, Icon, Item, Provider,
    number::{format_number, locale_uses_comma},
};
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    enabled: Option<bool>,
    /// Significant digits shown (copying keeps the same rounding).
    precision: Option<usize>,
    /// Decimal separator for display: "," or "."; from the locale when unset.
    decimal: Option<String>,
}

/// `[calc]`: `enabled`, `precision`, `decimal`.
pub fn from_config(config: &Config) -> Result<Option<Box<dyn Provider>>, String> {
    let s: Settings = config.provider("calc")?;
    if s.enabled == Some(false) {
        return Ok(None);
    }
    let comma = match s.decimal.as_deref() {
        Some(",") => true,
        Some(".") => false,
        Some(other) => {
            return Err(format!(
                "[calc]: decimal must be \",\" or \".\", not {other:?}"
            ));
        }
        None => locale_uses_comma(),
    };
    Ok(Some(Box::new(Calc {
        precision: s.precision.unwrap_or(10).clamp(1, 17),
        comma,
    })))
}

pub struct Calc {
    precision: usize,
    comma: bool,
}

impl Provider for Calc {
    fn id(&self) -> &'static str {
        "calc"
    }

    fn answer(&mut self, query: &str) -> Vec<Item> {
        let q = query
            .trim()
            .trim_start_matches('=')
            .trim_end_matches('=')
            .trim();
        let Some(value) = compute(q) else {
            return Vec::new();
        };
        let plain = format_number(value, self.precision, false, false);
        // `-5` or `(3)` is not a calculation worth a row.
        if plain == q {
            return Vec::new();
        }
        let shown = format_number(value, self.precision, self.comma, true);
        vec![Item::new(
            "calc:result",
            format!("= {shown}"),
            "Калькулятор · Enter — скопировать",
            Icon::Glyph("=".into()),
            Action::Copy(plain),
        )]
    }
}

/// The value of `q` if it is math: it parses fully, is finite, and uses a function, or
/// digits with an operator (so neither "e" nor "42" alone counts).
pub fn compute(q: &str) -> Option<f64> {
    if q.is_empty() {
        return None;
    }
    let (v, used) = eval::eval(q).ok()?;
    let is_math = used.functions || (used.digits && used.operators);
    (is_math && v.is_finite()).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(q: &str) -> Option<(String, String)> {
        let mut c = Calc {
            precision: 10,
            comma: true,
        };
        c.answer(q).pop().map(|i| {
            let Action::Copy(s) = i.action else { panic!() };
            (i.title, s)
        })
    }

    #[test]
    fn what_counts_as_math() {
        assert!(answer("2+2").is_some());
        assert!(answer("sqrt 2").is_some());
        assert!(answer("42").is_none(), "a bare number");
        assert!(answer("-5").is_none(), "result equals the input");
        assert!(answer("e").is_none(), "a bare constant is a search for e");
        assert!(answer("pi").is_none());
        assert!(answer("zen").is_none());
        assert!(answer("firefox 2").is_none());
        assert!(answer("1/0").is_none());
        assert!(answer("2+").is_none());
        assert!(answer("=2*3=").is_some());
    }

    #[test]
    fn display_and_copy() {
        assert_eq!(
            answer("sqrt(2)*(3+sin(pi/4))").unwrap(),
            ("= 5,242640687".into(), "5.242640687".into())
        );
        assert_eq!(
            answer("2^40").unwrap(),
            (
                "= 1\u{202f}099\u{202f}511\u{202f}627\u{202f}776".into(),
                "1099511627776".into()
            )
        );
        assert_eq!(answer("0,1+0,2").unwrap().1, "0.3");
        assert_eq!(answer("10/4").unwrap().0, "= 2,5");
        assert_eq!(answer("1000+1").unwrap().0, "= 1001");
        assert_eq!(answer("2^64").unwrap().1, "1.844674407e19");
        assert_eq!(answer("1/3e12").unwrap().1, "3.333333333e-13");
        assert_eq!(answer("-0*1").unwrap().1, "0");
    }
}
