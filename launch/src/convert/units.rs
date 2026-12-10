//! Physical units: length, mass, volume, temperature. Names are matched by exact alias
//! or by word stem, so any Russian case form works ("милях", "километров").

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cat {
    Length,
    Mass,
    Volume,
    Temperature,
}

#[derive(Debug, PartialEq)]
pub struct Unit {
    pub id: &'static str,
    /// Short name for display in English and Russian locales.
    pub en: &'static str,
    pub ru: &'static str,
    pub cat: Cat,
    /// Size in the category's base unit (m, kg, l); temperatures convert by formula.
    pub factor: f64,
    /// Exact aliases (lowercase).
    pub exact: &'static [&'static str],
    /// Word stems: a word starting with one of these is this unit.
    pub stems: &'static [&'static str],
    /// The usual counterpart when no target is given (metric ↔ imperial).
    pub auto: &'static str,
}

macro_rules! u {
    ($id:literal, $en:literal, $ru:literal, $cat:ident, $f:expr, [$($e:literal),*], [$($s:literal),*], $auto:literal) => {
        Unit { id: $id, en: $en, ru: $ru, cat: Cat::$cat, factor: $f, exact: &[$($e),*], stems: &[$($s),*], auto: $auto }
    };
}

pub static UNITS: &[Unit] = &[
    u!(
        "mm",
        "mm",
        "мм",
        Length,
        0.001,
        [
            "mm",
            "мм",
            "millimeter",
            "millimeters",
            "millimetre",
            "millimetres"
        ],
        ["миллиметр"],
        "in"
    ),
    u!(
        "cm",
        "cm",
        "см",
        Length,
        0.01,
        [
            "cm",
            "см",
            "centimeter",
            "centimeters",
            "centimetre",
            "centimetres"
        ],
        ["сантиметр"],
        "in"
    ),
    u!(
        "m",
        "m",
        "м",
        Length,
        1.0,
        ["m", "м", "meter", "meters", "metre", "metres"],
        ["метр"],
        "ft"
    ),
    u!(
        "km",
        "km",
        "км",
        Length,
        1000.0,
        [
            "km",
            "км",
            "kilometer",
            "kilometers",
            "kilometre",
            "kilometres"
        ],
        ["километр"],
        "mi"
    ),
    u!(
        "in",
        "in",
        "дюйм",
        Length,
        0.0254,
        ["in", "inch", "inches", "″", "\"", "''"],
        ["дюйм"],
        "cm"
    ),
    u!(
        "ft",
        "ft",
        "фт",
        Length,
        0.3048,
        ["ft", "foot", "feet", "′", "'", "’"],
        ["фут"],
        "m"
    ),
    u!(
        "yd",
        "yd",
        "ярд",
        Length,
        0.9144,
        ["yd", "yard", "yards"],
        ["ярд"],
        "m"
    ),
    u!(
        "mi",
        "mi",
        "миль",
        Length,
        1609.344,
        ["mi", "mile", "miles"],
        ["мил"],
        "km"
    ),
    u!(
        "mg",
        "mg",
        "мг",
        Mass,
        1e-6,
        ["mg", "мг", "milligram", "milligrams"],
        ["миллиграм"],
        "g"
    ),
    u!(
        "g",
        "g",
        "г",
        Mass,
        0.001,
        ["g", "г", "гр", "gram", "grams", "gramme", "grammes"],
        ["грам"],
        "oz"
    ),
    u!(
        "kg",
        "kg",
        "кг",
        Mass,
        1.0,
        ["kg", "кг", "kilo", "kilos", "kilogram", "kilograms"],
        ["килограм", "кило"],
        "lb"
    ),
    u!(
        "t",
        "t",
        "т",
        Mass,
        1000.0,
        ["t", "т", "tonne", "tonnes"],
        ["тонн"],
        "lb"
    ),
    u!(
        "lb",
        "lb",
        "фунт",
        Mass,
        0.453_592_37,
        ["lb", "lbs", "pound", "pounds"],
        ["фунт"],
        "kg"
    ),
    u!(
        "oz",
        "oz",
        "унц",
        Mass,
        0.028_349_523_125,
        ["oz", "ounce", "ounces"],
        ["унци"],
        "g"
    ),
    u!(
        "st",
        "st",
        "стоун",
        Mass,
        6.350_293_18,
        ["st", "stone", "stones"],
        ["стоун"],
        "kg"
    ),
    u!(
        "ml",
        "ml",
        "мл",
        Volume,
        0.001,
        [
            "ml",
            "мл",
            "milliliter",
            "milliliters",
            "millilitre",
            "millilitres"
        ],
        ["миллилитр"],
        "floz"
    ),
    u!(
        "l",
        "l",
        "л",
        Volume,
        1.0,
        ["l", "л", "liter", "liters", "litre", "litres"],
        ["литр"],
        "gal"
    ),
    u!(
        "gal",
        "gal",
        "гал",
        Volume,
        3.785_411_784,
        ["gal", "gallon", "gallons"],
        ["галлон"],
        "l"
    ),
    u!(
        "qt",
        "qt",
        "кварт",
        Volume,
        0.946_352_946,
        ["qt", "quart", "quarts"],
        ["кварт"],
        "l"
    ),
    u!(
        "pt",
        "pt",
        "пинт",
        Volume,
        0.473_176_473,
        ["pt", "pint", "pints"],
        ["пинт"],
        "l"
    ),
    u!(
        "floz",
        "fl oz",
        "жидк. унц",
        Volume,
        0.029_573_529_562_5,
        ["floz", "fl.oz"],
        [],
        "ml"
    ),
    u!(
        "c",
        "°C",
        "°C",
        Temperature,
        1.0,
        ["c", "°c", "℃", "celsius", "°"],
        ["цельси", "градус"],
        "f"
    ),
    u!(
        "f",
        "°F",
        "°F",
        Temperature,
        1.0,
        ["f", "°f", "℉", "fahrenheit"],
        ["фаренгейт"],
        "c"
    ),
    u!(
        "k",
        "K",
        "K",
        Temperature,
        1.0,
        ["k", "kelvin", "kelvins"],
        ["кельвин"],
        "c"
    ),
];

pub fn by_id(id: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.id == id)
}

/// The unit a word names: exact aliases first, then the longest matching stem (so
/// "миллиметр" is not taken for miles).
pub fn lookup(word: &str) -> Option<&'static Unit> {
    if let Some(u) = UNITS.iter().find(|u| u.exact.contains(&word)) {
        return Some(u);
    }
    UNITS
        .iter()
        .flat_map(|u| u.stems.iter().map(move |s| (s, u)))
        .filter(|(s, _)| word.starts_with(**s))
        .max_by_key(|(s, _)| s.chars().count())
        .map(|(_, u)| u)
}

pub fn convert(v: f64, from: &Unit, to: &Unit) -> Option<f64> {
    if from.cat != to.cat {
        return None;
    }
    if from.cat != Cat::Temperature {
        return Some(v * from.factor / to.factor);
    }
    let c = match from.id {
        "c" => v,
        "f" => (v - 32.0) * 5.0 / 9.0,
        _ => v - 273.15,
    };
    Some(match to.id {
        "c" => c,
        "f" => c * 9.0 / 5.0 + 32.0,
        _ => c + 273.15,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_and_cases() {
        for (w, id) in [
            ("милях", "mi"),
            ("миль", "mi"),
            ("миллиметров", "mm"),
            ("километрах", "km"),
            ("метра", "m"),
            ("футов", "ft"),
            ("фунтов", "lb"),
            ("градусов", "c"),
            ("литра", "l"),
            ("галлонах", "gal"),
            ("килограммов", "kg"),
            ("кило", "kg"),
            ("°c", "c"),
        ] {
            assert_eq!(lookup(w).map(|u| u.id), Some(id), "{w}");
        }
        assert_eq!(lookup("zen"), None);
        assert_eq!(lookup("мир"), None);
    }

    #[test]
    fn conversions() {
        let c = |v, a, b| convert(v, by_id(a).unwrap(), by_id(b).unwrap()).unwrap();
        assert!((c(5.0, "km", "mi") - 3.106_855_96).abs() < 1e-6);
        assert!((c(30.0, "c", "f") - 86.0).abs() < 1e-9);
        assert!((c(98.6, "f", "c") - 37.0).abs() < 1e-9);
        assert!((c(0.0, "k", "c") + 273.15).abs() < 1e-9);
        assert!((c(2.0, "l", "gal") - 0.528_344).abs() < 1e-6);
        assert!((c(180.0, "cm", "ft") - 5.905_511_8).abs() < 1e-6);
        assert!(convert(1.0, by_id("kg").unwrap(), by_id("km").unwrap()).is_none());
        for u in UNITS {
            assert!(
                by_id(u.auto).is_some_and(|a| a.cat == u.cat),
                "{} auto",
                u.id
            );
        }
    }
}
