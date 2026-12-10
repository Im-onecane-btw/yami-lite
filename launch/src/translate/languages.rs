//! Languages by ISO code, English name and Russian word stem ("латыш" matches латышский,
//! латышском, по-латышски), with the Russian display name.

#[derive(Debug, PartialEq)]
pub struct Lang {
    pub code: &'static str,
    pub en: &'static str,
    /// Display name, nominative: "Латышский".
    pub ru: &'static str,
    pub stems: &'static [&'static str],
}

macro_rules! l {
    ($code:literal, $en:literal, $ru:literal, [$($s:literal),*]) => {
        Lang { code: $code, en: $en, ru: $ru, stems: &[$($s),*] }
    };
}

pub static LANGS: &[Lang] = &[
    l!("en", "english", "Английский", ["англ"]),
    l!("ru", "russian", "Русский", ["русск"]),
    l!("lv", "latvian", "Латышский", ["латыш"]),
    l!("lt", "lithuanian", "Литовский", ["литов"]),
    l!("et", "estonian", "Эстонский", ["эстон"]),
    l!("de", "german", "Немецкий", ["немец", "немецк"]),
    l!("fr", "french", "Французский", ["француз"]),
    l!("es", "spanish", "Испанский", ["испан"]),
    l!("it", "italian", "Итальянский", ["итальян"]),
    l!("pt", "portuguese", "Португальский", ["португал"]),
    l!("pl", "polish", "Польский", ["польск"]),
    l!("uk", "ukrainian", "Украинский", ["украин"]),
    l!("be", "belarusian", "Белорусский", ["белорус"]),
    l!("kk", "kazakh", "Казахский", ["казах"]),
    l!("tr", "turkish", "Турецкий", ["турец", "турецк"]),
    l!("ja", "japanese", "Японский", ["япон"]),
    l!("zh", "chinese", "Китайский", ["китай"]),
    l!("ko", "korean", "Корейский", ["корей"]),
    l!("ar", "arabic", "Арабский", ["араб"]),
    l!("he", "hebrew", "Иврит", ["иврит"]),
    l!("hi", "hindi", "Хинди", ["хинди"]),
    l!("cs", "czech", "Чешский", ["чешск"]),
    l!("sk", "slovak", "Словацкий", ["словац"]),
    l!("sv", "swedish", "Шведский", ["швед"]),
    l!("no", "norwegian", "Норвежский", ["норвеж"]),
    l!("da", "danish", "Датский", ["датск"]),
    l!("fi", "finnish", "Финский", ["финск"]),
    l!("nl", "dutch", "Нидерландский", ["нидерланд", "голланд"]),
    l!("el", "greek", "Греческий", ["греч"]),
    l!("hu", "hungarian", "Венгерский", ["венгер"]),
    l!("ro", "romanian", "Румынский", ["румын"]),
    l!("bg", "bulgarian", "Болгарский", ["болгар"]),
    l!("sr", "serbian", "Сербский", ["серб"]),
    l!("hr", "croatian", "Хорватский", ["хорват"]),
    l!("ka", "georgian", "Грузинский", ["грузин"]),
    l!("hy", "armenian", "Армянский", ["армян"]),
    l!("az", "azerbaijani", "Азербайджанский", ["азербайджан"]),
    l!("uz", "uzbek", "Узбекский", ["узбек"]),
    l!("vi", "vietnamese", "Вьетнамский", ["вьетнам"]),
    l!("th", "thai", "Тайский", ["тайск"]),
    l!("id", "indonesian", "Индонезийский", ["индонез"]),
    l!("fa", "persian", "Персидский", ["персид", "фарси"]),
    l!("la", "latin", "Латынь", ["латин", "латын"]),
];

pub fn by_code(code: &str) -> Option<&'static Lang> {
    let code = code.to_ascii_lowercase();
    // Services answer with regional codes too: "en-US", "zh-CN".
    let base = code.split(['-', '_']).next().unwrap_or("");
    LANGS.iter().find(|l| l.code == base)
}

/// A language *name*: English ("latvian", "english") or a Russian form ("латышском",
/// "англ", "немецки"). ISO codes are not names: "mi" must stay miles.
pub fn by_name(word: &str) -> Option<&'static Lang> {
    let w = word.to_lowercase();
    if let Some(l) = LANGS.iter().find(|l| l.en == w) {
        return Some(l);
    }
    LANGS
        .iter()
        .flat_map(|l| l.stems.iter().map(move |s| (s, l)))
        .filter(|(s, _)| w.starts_with(**s))
        .max_by_key(|(s, _)| s.chars().count())
        .map(|(_, l)| l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes() {
        for (w, c) in [
            ("латышском", "lv"),
            ("латышский", "lv"),
            ("латышски", "lv"),
            ("english", "en"),
            ("English", "en"),
            ("англ", "en"),
            ("немецки", "de"),
            ("французский", "fr"),
            ("японском", "ja"),
            ("латыни", "la"),
        ] {
            assert_eq!(by_name(w).map(|l| l.code), Some(c), "{w}");
        }
        assert!(by_name("mi").is_none());
        assert!(by_name("eur").is_none());
        assert!(by_name("zen").is_none());
        assert_eq!(by_code("en-US").map(|l| l.code), Some("en"));
        assert_eq!(by_code("LV").map(|l| l.code), Some("lv"));
    }
}
