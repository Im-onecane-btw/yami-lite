//! Session and power actions. Reboot, power off and log out need a second Enter.

use crate::base::{Action, Config, Icon, Item, Provider, Spawn};
use serde::Deserialize;

/// Commands as argv; unset ones use the defaults below.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    enabled: Option<bool>,
    lock: Option<Vec<String>>,
    suspend: Option<Vec<String>>,
    reboot: Option<Vec<String>>,
    poweroff: Option<Vec<String>>,
    logout: Option<Vec<String>>,
    /// Ask for a second Enter before reboot, power off and log out.
    confirm: Option<bool>,
}

/// `[power]`: `enabled`, `confirm`, and `lock`/`suspend`/`reboot`/`poweroff`/`logout` argv.
pub fn from_config(config: &Config) -> Result<Option<Box<dyn Provider>>, String> {
    let s: Settings = config.provider("power")?;
    if s.enabled == Some(false) {
        return Ok(None);
    }
    let argv = |v: Option<Vec<String>>, d: &[&str]| {
        v.filter(|v| !v.is_empty())
            .unwrap_or_else(|| d.iter().map(|s| s.to_string()).collect())
    };
    let confirm = s.confirm != Some(false);
    let actions = vec![
        Entry {
            id: "lock",
            title: "Заблокировать экран",
            keywords: "lock screen блокировка",
            icon: "lock",
            argv: argv(s.lock, &["loginctl", "lock-session"]),
            confirm: false,
        },
        Entry {
            id: "suspend",
            title: "Сон",
            keywords: "suspend sleep спящий режим",
            icon: "sleep",
            argv: argv(s.suspend, &["systemctl", "suspend"]),
            confirm: false,
        },
        Entry {
            id: "reboot",
            title: "Перезагрузка",
            keywords: "reboot restart перезагрузить",
            icon: "reboot",
            argv: argv(s.reboot, &["systemctl", "reboot"]),
            confirm,
        },
        Entry {
            id: "poweroff",
            title: "Выключение",
            keywords: "shutdown power off выключить",
            icon: "power",
            argv: argv(s.poweroff, &["systemctl", "poweroff"]),
            confirm,
        },
        Entry {
            id: "logout",
            title: "Выйти из сеанса",
            keywords: "log out logout exit выход",
            icon: "logout",
            argv: argv(
                s.logout,
                &["niri", "msg", "action", "quit", "--skip-confirmation"],
            ),
            confirm,
        },
    ];
    Ok(Some(Box::new(Power { actions })))
}

struct Entry {
    id: &'static str,
    title: &'static str,
    keywords: &'static str,
    icon: &'static str,
    argv: Vec<String>,
    confirm: bool,
}

pub struct Power {
    actions: Vec<Entry>,
}

impl Provider for Power {
    fn id(&self) -> &'static str {
        "power"
    }

    fn items(&mut self) -> Vec<Item> {
        self.actions
            .iter()
            .map(|a| {
                let mut spawn = Spawn::new(a.argv.clone());
                spawn.confirm = a.confirm;
                let mut item = Item::new(
                    format!("power:{}", a.id),
                    a.title,
                    "Система",
                    Icon::Builtin(a.icon),
                    Action::Spawn(spawn),
                );
                item.keywords = a.keywords.into();
                item
            })
            .collect()
    }

    fn weight(&self) -> u32 {
        90
    }
}
