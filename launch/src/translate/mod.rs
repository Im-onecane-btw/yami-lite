//! Translation from natural phrases ("рычаг на латышском", "привет in english"). The
//! request goes out after a pause in typing, through a chain of services; the answer is
//! cached and the window is woken to show it.

mod backends;
pub mod languages;
mod parse;

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use crate::base::{Action, Config, Icon, Item, Provider, Waker};
use backends::{Translation, Translator};
use languages::Lang;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct KeyConf {
    api_key: Option<String>,
    /// Command printing the key (`pass show deepl`), run on first use.
    api_key_cmd: Option<String>,
    url: Option<String>,
    folder_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    enabled: bool,
    /// Tried in order; the next one answers when one fails.
    backends: Vec<String>,
    default_target: String,
    /// For text that is not Cyrillic, or already in the default target.
    fallback_target: String,
    debounce_ms: u64,
    timeout_ms: u64,
    deepl: KeyConf,
    libretranslate: KeyConf,
    lingva: KeyConf,
    yandex: KeyConf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            backends: vec!["google".into()],
            default_target: "en".into(),
            fallback_target: "ru".into(),
            debounce_ms: 300,
            timeout_ms: 2000,
            deepl: KeyConf::default(),
            libretranslate: KeyConf::default(),
            lingva: KeyConf::default(),
            yandex: KeyConf::default(),
        }
    }
}

/// A key given in the config, or the output of a command run on first use.
struct Key {
    plain: Option<String>,
    cmd: Option<String>,
    resolved: OnceLock<Result<String, String>>,
}

impl Key {
    fn new(c: &KeyConf, table: &str) -> Result<Self, String> {
        if c.api_key.is_none() && c.api_key_cmd.is_none() {
            return Err(format!(
                "[translate.{table}]: api_key or api_key_cmd is needed"
            ));
        }
        Ok(Self {
            plain: c.api_key.clone(),
            cmd: c.api_key_cmd.clone(),
            resolved: OnceLock::new(),
        })
    }

    fn get(&self) -> Result<String, String> {
        self.resolved
            .get_or_init(|| {
                if let Some(k) = &self.plain {
                    return Ok(k.clone());
                }
                let cmd = self.cmd.as_deref().unwrap_or_default();
                let out = std::process::Command::new("sh")
                    .args(["-c", cmd])
                    .output()
                    .map_err(|e| format!("api_key_cmd: {e}"))?;
                let key = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_owned();
                if !out.status.success() || key.is_empty() {
                    return Err("api_key_cmd printed no key".into());
                }
                Ok(key)
            })
            .clone()
    }
}

/// Services whose key is read lazily.
struct Keyed<F: Fn(String) -> Box<dyn Translator>> {
    name: &'static str,
    key: Key,
    make: F,
}

impl<F: Fn(String) -> Box<dyn Translator> + Send + Sync> Translator for Keyed<F> {
    fn name(&self) -> &'static str {
        self.name
    }
    fn translate(
        &self,
        agent: &crate::http::Agent,
        text: &str,
        to: &str,
    ) -> Result<Translation, String> {
        (self.make)(self.key.get()?).translate(agent, text, to)
    }
    fn web_url(&self, text: &str, to: &str) -> Option<String> {
        self.key
            .get()
            .ok()
            .and_then(|k| (self.make)(k).web_url(text, to))
    }
}

/// `[translate]`: `enabled`, `backends`, `default_target`, `fallback_target`,
/// `debounce_ms`, `timeout_ms`, and `[translate.deepl|libretranslate|lingva|yandex]`.
pub fn from_config(config: &Config) -> Result<Option<Box<dyn Provider>>, String> {
    let s: Settings = config.provider("translate")?;
    if !s.enabled {
        return Ok(None);
    }
    let lang = |code: &str, key: &str| {
        languages::by_code(code)
            .ok_or_else(|| format!("[translate]: unknown language code {code:?} in {key}"))
    };
    let default_target = lang(&s.default_target, "default_target")?;
    let fallback_target = lang(&s.fallback_target, "fallback_target")?;
    let mut chain: Vec<Box<dyn Translator>> = Vec::new();
    for name in &s.backends {
        chain.push(match name.as_str() {
            "google" => Box::new(backends::Google),
            "deepl" => Box::new(Keyed { name: "DeepL", key: Key::new(&s.deepl, "deepl")?, make: |key| Box::new(backends::DeepL { key }) as Box<dyn Translator> }),
            "yandex" => {
                let folder_id = s.yandex.folder_id.clone().ok_or("[translate.yandex]: folder_id is needed")?;
                Box::new(Keyed { name: "Яндекс", key: Key::new(&s.yandex, "yandex")?, make: move |key| Box::new(backends::Yandex { key, folder_id: folder_id.clone() }) as Box<dyn Translator> })
            }
            "libretranslate" => Box::new(backends::LibreTranslate {
                url: s.libretranslate.url.clone().ok_or("[translate.libretranslate]: url is needed")?,
                key: s.libretranslate.api_key.clone(),
            }),
            "lingva" => Box::new(backends::Lingva { url: s.lingva.url.clone().unwrap_or_else(|| "https://lingva.ml".into()) }),
            other => return Err(format!("[translate]: unknown backend {other:?} (google, deepl, libretranslate, lingva, yandex)")),
        });
    }
    if chain.is_empty() {
        return Err("[translate]: backends is empty".into());
    }
    Ok(Some(Box::new(Translate {
        shared: Arc::new(Shared {
            chain,
            cache: Mutex::new(HashMap::new()),
            generation: AtomicU64::new(0),
        }),
        default_target,
        fallback_target,
        debounce: Duration::from_millis(s.debounce_ms.min(5000)),
        timeout: Duration::from_millis(s.timeout_ms.clamp(200, 30_000)),
        waker: None,
    })))
}

enum Entry {
    Done {
        t: Translation,
        to: &'static Lang,
        by: &'static str,
        url: Option<String>,
    },
    Failed {
        error: String,
        at: Instant,
    },
}

struct Shared {
    chain: Vec<Box<dyn Translator>>,
    /// (text, requested target or "" for automatic) → result.
    cache: Mutex<HashMap<(String, String), Entry>>,
    /// Bumped by every query; a worker whose number is stale gives up.
    generation: AtomicU64,
}

pub struct Translate {
    shared: Arc<Shared>,
    default_target: &'static Lang,
    fallback_target: &'static Lang,
    debounce: Duration,
    timeout: Duration,
    waker: Option<Waker>,
}

const CACHE_MAX: usize = 300;
const RETRY_AFTER: Duration = Duration::from_secs(30);

impl Translate {
    /// Cyrillic text goes to the default target, anything else to the fallback one.
    fn auto_target(&self, text: &str) -> &'static Lang {
        if text
            .chars()
            .any(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё'))
        {
            self.default_target
        } else {
            self.fallback_target
        }
    }

    fn schedule(&self, text: String, explicit: Option<&'static Lang>) {
        let generation = self.shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let shared = self.shared.clone();
        let waker = self.waker.clone();
        let (debounce, timeout) = (self.debounce, self.timeout);
        let first = explicit.unwrap_or_else(|| self.auto_target(&text));
        let other = if first.code == self.default_target.code {
            self.fallback_target
        } else {
            self.default_target
        };
        std::thread::spawn(move || {
            std::thread::sleep(debounce);
            if shared.generation.load(Ordering::SeqCst) != generation {
                return;
            }
            let agent = backends::agent(timeout);
            let key = (
                text.clone(),
                explicit.map_or(String::new(), |l| l.code.to_owned()),
            );
            let mut errors = Vec::new();
            let mut entry = None;
            for b in &shared.chain {
                let t0 = Instant::now();
                match b.translate(&agent, &text, first.code) {
                    Ok(mut t) => {
                        let mut to = first;
                        // No language asked for and the text already was in it: the other one.
                        if explicit.is_none()
                            && t.source
                                .as_deref()
                                .and_then(languages::by_code)
                                .is_some_and(|s| s.code == first.code)
                        {
                            if let Ok(t2) = b.translate(&agent, &text, other.code) {
                                t = t2;
                                to = other;
                            }
                        }
                        log::info!(
                            "{} translated {:?} to {} in {:?}",
                            b.name(),
                            text,
                            to.code,
                            t0.elapsed()
                        );
                        entry = Some(Entry::Done {
                            url: b.web_url(&text, to.code),
                            t,
                            to,
                            by: b.name(),
                        });
                        break;
                    }
                    Err(e) => {
                        log::warn!("{}: {e}", b.name());
                        errors.push(format!("{}: {e}", b.name()));
                    }
                }
            }
            let entry = entry.unwrap_or(Entry::Failed {
                error: errors.join("; "),
                at: Instant::now(),
            });
            {
                let mut cache = shared.cache.lock().unwrap();
                if cache.len() >= CACHE_MAX {
                    cache.clear();
                }
                cache.insert(key, entry);
            }
            if shared.generation.load(Ordering::SeqCst) == generation
                && let Some(w) = waker
            {
                w();
            }
        });
    }
}

impl Provider for Translate {
    fn id(&self) -> &'static str {
        "translate"
    }

    fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    fn answer(&mut self, query: &str) -> Vec<Item> {
        let Some(req) = parse::parse(query) else {
            // Typing on past a translation cancels the pending one.
            self.shared.generation.fetch_add(1, Ordering::SeqCst);
            return Vec::new();
        };
        let key = (
            req.text.clone(),
            req.to.map_or(String::new(), |l| l.code.to_owned()),
        );
        let icon = || Icon::Glyph("Aa".into());
        {
            let cache = self.shared.cache.lock().unwrap();
            match cache.get(&key) {
                Some(Entry::Done { t, to, by, url }) => {
                    let from = t
                        .source
                        .as_deref()
                        .and_then(languages::by_code)
                        .map_or("Автоопределение", |l| l.ru);
                    let hint = if url.is_some() {
                        "Enter — скопировать, Alt+Enter — на сайте"
                    } else {
                        "Enter — скопировать"
                    };
                    let mut main = Item::new(
                        format!("translate:{}", to.code),
                        t.text.clone(),
                        format!("{from} → {} · {by} · {hint}", to.ru),
                        icon(),
                        Action::Copy(t.text.clone()),
                    );
                    main.secondary = url.clone().map(Action::Open);
                    main.wrap = true;
                    let mut rows = vec![main];
                    for (i, alt) in t
                        .alternatives
                        .iter()
                        .filter(|a| **a != t.text)
                        .take(3)
                        .enumerate()
                    {
                        let mut alt = Item::new(
                            format!("translate:{}:{i}", to.code),
                            alt.clone(),
                            format!("Ещё вариант · {by}"),
                            icon(),
                            Action::Copy(alt.clone()),
                        );
                        alt.wrap = true;
                        rows.push(alt);
                    }
                    return rows;
                }
                Some(Entry::Failed { error, at }) if at.elapsed() < RETRY_AFTER => {
                    return vec![Item::new(
                        "translate:error",
                        format!("Не удалось перевести «{}»", req.text),
                        error.clone(),
                        icon(),
                        Action::None,
                    )];
                }
                _ => {}
            }
        }
        let target = req.to.unwrap_or_else(|| self.auto_target(&req.text));
        let title = format!("Перевожу «{}»…", req.text);
        self.schedule(req.text, req.to);
        let mut pending = Item::new(
            format!("translate:{}", target.code),
            title,
            format!("→ {}", target.ru),
            icon(),
            Action::None,
        );
        pending.busy = true;
        pending.wrap = true;
        vec![pending]
    }
}
