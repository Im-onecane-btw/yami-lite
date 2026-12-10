//! Currency names and exchange rates. Rates are units per 1 EUR, from the ECB (via
//! frankfurter), the Bank of Russia (RUB and what the ECB lacks) and CoinGecko (crypto),
//! cached on disk and refreshed in the background.

use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

pub struct Currency {
    pub code: &'static str,
    pub symbols: &'static [&'static str],
    pub exact: &'static [&'static str],
    /// Word stems in any case form: "рубл" → рубль, рублей, рублях.
    pub stems: &'static [&'static str],
}

macro_rules! c {
    ($code:literal, [$($sym:literal),*], [$($e:literal),*], [$($s:literal),*]) => {
        Currency { code: $code, symbols: &[$($sym),*], exact: &[$($e),*], stems: &[$($s),*] }
    };
}

pub static CURRENCIES: &[Currency] = &[
    c!(
        "RUB",
        ["₽"],
        ["р", "руб", "rur", "ruble", "rubles", "rouble", "roubles"],
        ["рубл"]
    ),
    c!(
        "USD",
        ["$"],
        ["dollar", "dollars", "buck", "bucks"],
        ["доллар", "долл", "бакс"]
    ),
    c!("EUR", ["€"], ["евро", "euro", "euros"], []),
    c!("GBP", ["£"], ["pound", "pounds", "quid"], ["фунт"]),
    c!("JPY", ["¥"], ["yen"], ["йен", "иен"]),
    c!("CNY", [], ["yuan", "rmb", "renminbi"], ["юан"]),
    c!("UAH", ["₴"], ["hryvnia", "hryvnias"], ["гривн", "гривен"]),
    c!("KZT", ["₸"], ["тенге", "tenge"], []),
    c!("BYN", [], [], []),
    c!("PLN", [], ["zloty", "zlotys"], ["злот"]),
    c!("TRY", ["₺"], ["lira", "lire"], ["лир"]),
    c!("KRW", ["₩"], ["won"], ["вон"]),
    c!("INR", ["₹"], ["rupee", "rupees"], ["рупи"]),
    c!("CHF", [], ["franc", "francs"], ["франк"]),
    c!("GEL", ["₾"], ["лари", "lari"], []),
    c!("AMD", ["֏"], ["dram", "drams"], ["драм"]),
    c!("AED", [], ["dirham", "dirhams"], ["дирхам"]),
    c!("THB", ["฿"], ["baht"], []),
    c!("ILS", ["₪"], ["shekel", "shekels"], ["шекел"]),
    c!("CAD", [], [], []),
    c!("AUD", [], [], []),
    c!("HKD", [], [], []),
    c!("SGD", [], [], []),
    c!("NZD", [], [], []),
    c!(
        "BTC",
        ["₿"],
        ["btc", "bitcoin", "bitcoins"],
        ["биткоин", "биток"]
    ),
    c!("ETH", ["Ξ"], ["eth", "ether", "ethereum"], ["эфир"]),
];

/// Adjectives that turn a dollar (or ruble) into another country's.
static ADJECTIVES: &[(&str, &str, &str)] = &[
    ("канадск", "USD", "CAD"),
    ("canadian", "USD", "CAD"),
    ("австралийск", "USD", "AUD"),
    ("australian", "USD", "AUD"),
    ("гонконгск", "USD", "HKD"),
    ("сингапурск", "USD", "SGD"),
    ("новозеландск", "USD", "NZD"),
    ("американск", "USD", "USD"),
    ("белорусск", "RUB", "BYN"),
    ("швейцарск", "CHF", "CHF"),
];

/// CoinGecko ids of the crypto codes.
pub static CRYPTO: &[(&str, &str)] = &[("BTC", "bitcoin"), ("ETH", "ethereum")];

/// The currency a word names: a symbol, an ISO code, an alias or a stem.
pub fn lookup(word: &str, known_codes: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    if let Some(c) = CURRENCIES
        .iter()
        .find(|c| c.symbols.contains(&word) || c.exact.contains(&word))
    {
        return Some(c.code);
    }
    if word.len() == 3 && word.chars().all(|c| c.is_ascii_alphabetic()) {
        let up = word.to_ascii_uppercase();
        if let Some(c) = CURRENCIES.iter().find(|c| c.code == up) {
            return Some(c.code);
        }
        if known_codes(&up) {
            // A code only the rate sources know (SEK, NOK, …): leak one static string per code.
            return Some(Box::leak(up.into_boxed_str()));
        }
    }
    CURRENCIES
        .iter()
        .flat_map(|c| c.stems.iter().map(move |s| (s, c)))
        .filter(|(s, _)| word.starts_with(**s))
        .max_by_key(|(s, _)| s.chars().count())
        .map(|(_, c)| c.code)
}

/// `канадских` + USD → CAD.
pub fn adjective(word: &str, base: &str) -> Option<&'static str> {
    ADJECTIVES
        .iter()
        .find(|(a, b, _)| word.starts_with(a) && *b == base)
        .map(|(_, _, c)| *c)
}

/// The symbol to show after an amount, else the code.
pub fn sign(code: &str) -> String {
    CURRENCIES
        .iter()
        .find(|c| c.code == code)
        .and_then(|c| c.symbols.first())
        .map_or_else(|| code.to_owned(), |s| (*s).to_owned())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Ecb,
    Cbr,
    CoinGecko,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Ecb => "ЕЦБ",
            Source::Cbr => "ЦБ РФ",
            Source::CoinGecko => "CoinGecko",
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Rates {
    /// Units of the currency per 1 EUR, and where that number came from.
    pub per_eur: HashMap<String, (f64, Source)>,
    /// Unix seconds of the last successful fetch.
    pub fetched: u64,
}

impl Rates {
    pub fn convert(&self, amount: f64, from: &str, to: &str) -> Option<f64> {
        let (a, _) = self.per_eur.get(from)?;
        let (b, _) = self.per_eur.get(to)?;
        Some(amount / a * b)
    }

    /// The least official source involved: CoinGecko over the Bank of Russia over the ECB.
    pub fn source(&self, from: &str, to: &str) -> Option<Source> {
        let s = |c: &str| self.per_eur.get(c).map(|(_, s)| *s);
        let rank = |s: Source| match s {
            Source::Ecb => 0,
            Source::Cbr => 1,
            Source::CoinGecko => 2,
        };
        [s(from)?, s(to)?].into_iter().max_by_key(|s| rank(*s))
    }

    pub fn age(&self) -> Duration {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        Duration::from_secs(now.saturating_sub(self.fetched))
    }
}

/// `$XDG_CACHE_HOME/yami-lite/rates.json`.
pub fn cache_path() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join(".cache")
        });
    base.join("yami-lite/rates.json")
}

pub fn load_cache() -> Option<Rates> {
    serde_json::from_str(&std::fs::read_to_string(cache_path()).ok()?).ok()
}

pub fn save_cache(r: &Rates) {
    let p = cache_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(r) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}

/// Fetches all sources; a failing one is skipped, keeping `old` values for its currencies.
pub fn fetch(old: &Rates) -> Result<Rates, String> {
    let agent = crate::http::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .new_agent();
    let mut per_eur: HashMap<String, (f64, Source)> = old.per_eur.clone();
    let mut errors = Vec::new();
    let mut any = false;

    #[derive(Deserialize)]
    struct Ecb {
        rates: HashMap<String, f64>,
    }
    match agent
        .get("https://api.frankfurter.dev/v1/latest?base=EUR")
        .call()
        .and_then(|mut r| r.body_mut().read_json::<Ecb>())
    {
        Ok(ecb) => {
            any = true;
            per_eur.insert("EUR".into(), (1.0, Source::Ecb));
            for (code, v) in ecb.rates {
                per_eur.insert(code, (v, Source::Ecb));
            }
        }
        Err(e) => errors.push(format!("ECB: {e}")),
    }

    #[derive(Deserialize)]
    struct CbrValute {
        #[serde(rename = "Nominal")]
        nominal: f64,
        #[serde(rename = "Value")]
        value: f64,
    }
    #[derive(Deserialize)]
    struct Cbr {
        #[serde(rename = "Valute")]
        valute: HashMap<String, CbrValute>,
    }
    match agent
        .get("https://www.cbr-xml-daily.ru/daily_json.js")
        .call()
        .and_then(|mut r| r.body_mut().read_json::<Cbr>())
    {
        Ok(cbr) => {
            // RUB per unit of each currency; through EUR that gives RUB per EUR and the
            // currencies the ECB does not publish (KZT, UAH, BYN, GEL, AMD, …).
            let rub_per = |code: &str| cbr.valute.get(code).map(|v| v.value / v.nominal);
            if let Some(rub_per_eur) = rub_per("EUR") {
                any = true;
                per_eur.insert("RUB".into(), (rub_per_eur, Source::Cbr));
                for code in cbr.valute.keys() {
                    // The ECB's own numbers win; the Bank of Russia fills the gaps.
                    if matches!(per_eur.get(code.as_str()), Some((_, Source::Ecb))) {
                        continue;
                    }
                    if let Some(r) = rub_per(code) {
                        per_eur.insert(code.clone(), (rub_per_eur / r, Source::Cbr));
                    }
                }
            }
        }
        Err(e) => errors.push(format!("CBR: {e}")),
    }

    let ids: Vec<&str> = CRYPTO.iter().map(|(_, id)| *id).collect();
    let url = format!(
        "https://api.coingecko.com/api/v3/simple/price?ids={}&vs_currencies=eur",
        ids.join(",")
    );
    match agent.get(&url).call().and_then(|mut r| {
        r.body_mut()
            .read_json::<HashMap<String, HashMap<String, f64>>>()
    }) {
        Ok(prices) => {
            for (code, id) in CRYPTO {
                if let Some(eur) = prices
                    .get(*id)
                    .and_then(|p| p.get("eur"))
                    .filter(|v| **v > 0.0)
                {
                    any = true;
                    per_eur.insert((*code).into(), (1.0 / eur, Source::CoinGecko));
                }
            }
        }
        Err(e) => errors.push(format!("CoinGecko: {e}")),
    }

    if !any {
        return Err(errors.join("; "));
    }
    if !errors.is_empty() {
        log::warn!("some rate sources failed: {}", errors.join("; "));
    }
    let fetched = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    Ok(Rates { per_eur, fetched })
}

/// "21.11 12:00" in local time.
pub fn local_time(unix: u64) -> String {
    let t = unix as libc::time_t;
    // SAFETY: localtime_r only writes into the tm we own.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return String::new();
    }
    format!(
        "{:02}.{:02} {:02}:{:02}",
        tm.tm_mday,
        tm.tm_mon + 1,
        tm.tm_hour,
        tm.tm_min
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let none = |_: &str| false;
        for (w, c) in [
            ("рублей", "RUB"),
            ("рублях", "RUB"),
            ("р", "RUB"),
            ("₽", "RUB"),
            ("долларов", "USD"),
            ("баксов", "USD"),
            ("$", "USD"),
            ("евро", "EUR"),
            ("€", "EUR"),
            ("йен", "JPY"),
            ("иены", "JPY"),
            ("юаней", "CNY"),
            ("usd", "USD"),
            ("eur", "EUR"),
            ("гривен", "UAH"),
            ("биткоинов", "BTC"),
            ("фунтов", "GBP"),
        ] {
            assert_eq!(lookup(w, &none), Some(c), "{w}");
        }
        assert_eq!(lookup("sek", &|c| c == "SEK"), Some("SEK"));
        assert_eq!(lookup("abc", &none), None);
        assert_eq!(lookup("мир", &none), None);
        assert_eq!(adjective("канадских", "USD"), Some("CAD"));
        assert_eq!(adjective("белорусских", "RUB"), Some("BYN"));
        assert_eq!(adjective("канадских", "RUB"), None);
    }

    /// Hits the real APIs: `cargo test -p dart-convert -- --ignored live_fetch --nocapture`.
    #[test]
    #[ignore]
    fn live_fetch() {
        let r = fetch(&Rates::default()).unwrap();
        for code in ["EUR", "USD", "RUB", "JPY", "KZT", "UAH", "BTC", "ETH"] {
            let (v, s) = r.per_eur[code];
            println!("1 EUR = {v} {code} ({s:?})");
        }
        let usd_rub = r.convert(1.0, "USD", "RUB").unwrap();
        println!("1 USD = {usd_rub} RUB, source {:?}", r.source("USD", "RUB"));
        assert!(usd_rub > 30.0 && usd_rub < 300.0);
    }

    #[test]
    fn cross_rates() {
        let mut r = Rates::default();
        r.per_eur.insert("EUR".into(), (1.0, Source::Ecb));
        r.per_eur.insert("USD".into(), (1.1, Source::Ecb));
        r.per_eur.insert("RUB".into(), (99.0, Source::Cbr));
        assert!((r.convert(110.0, "USD", "EUR").unwrap() - 100.0).abs() < 1e-9);
        assert!((r.convert(1.0, "USD", "RUB").unwrap() - 90.0).abs() < 1e-9);
        assert_eq!(r.source("USD", "EUR"), Some(Source::Ecb));
        assert_eq!(r.source("USD", "RUB"), Some(Source::Cbr));
        assert!(r.convert(1.0, "USD", "XXX").is_none());
    }
}
