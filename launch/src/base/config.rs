//! Настройки лаунчера: объект `launcher` в settings.json шелла. Секции — те же, что были
//! в config.toml dart (`apps`, `shell`, `power`, `calc`, `convert`, `translate`, `launch`),
//! только в JSON. Секцию провайдера разбирает он сам (`Config::provider`).

use serde::Deserialize;
use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Launch {
    /// Terminal command line for terminal apps, e.g. `["foot", "-e"]`.
    pub terminal: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub launch: Launch,
    /// Provider tables by provider id.
    pub providers: Map<String, Value>,
}

impl Config {
    /// Из объекта `launcher` настроек; не объект — всё по умолчанию.
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let mut providers = v.as_object().cloned().unwrap_or_default();
        let launch = match providers.remove("launch") {
            Some(l) => Launch::deserialize(l).map_err(|e| format!("[launch]: {e}"))?,
            None => Launch::default(),
        };
        Ok(Self { launch, providers })
    }

    /// The table of provider `id`, empty when the settings have none.
    pub fn provider<T: for<'de> Deserialize<'de> + Default>(&self, id: &str) -> Result<T, String> {
        match self.providers.get(id) {
            Some(v) => T::deserialize(v.clone()).map_err(|e| format!("[{id}]: {e}")),
            None => Ok(T::default()),
        }
    }

    /// Секция провайдера, если в ней `enabled = false`.
    pub fn disabled(&self, id: &str) -> bool {
        self.providers
            .get(id)
            .and_then(|v| v.get("enabled"))
            .and_then(Value::as_bool)
            == Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections() {
        let c = Config::from_json(&serde_json::json!({"launch": {"terminal": ["foot", "-e"]}, "power": {"confirm": false}})).unwrap();
        assert_eq!(
            c.launch.terminal.as_deref(),
            Some(&["foot".to_string(), "-e".to_string()][..])
        );
        assert!(c.providers.contains_key("power"));
        assert!(Config::from_json(&serde_json::json!({"launch": {"nope": 1}})).is_err());
        assert!(
            Config::from_json(&Value::Null)
                .unwrap()
                .providers
                .is_empty()
        );
    }
}
