//! fzf-style "run what I typed": when nothing matches, a row that runs the query through
//! the shell; Shift+Enter runs it whatever the list shows, Ctrl+Enter in a terminal.

use crate::base::{Action, Config, Icon, Item, Provider, Spawn, exec};
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    enabled: Option<bool>,
    /// Shell for the command; `$SHELL`, else `sh`.
    shell: Option<String>,
}

/// `[shell]`: `enabled`, `shell`.
pub fn from_config(config: &Config) -> Result<Option<Box<dyn Provider>>, String> {
    let s: Settings = config.provider("shell")?;
    if s.enabled == Some(false) {
        return Ok(None);
    }
    let shell = s
        .shell
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var("SHELL").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "sh".into());
    Ok(Some(Box::new(Shell { shell })))
}

pub struct Shell {
    shell: String,
}

impl Provider for Shell {
    fn id(&self) -> &'static str {
        "shell"
    }

    fn fallback(&mut self, query: &str) -> Vec<Item> {
        let cmd = query.trim();
        let mut spawn = Spawn::new(vec![self.shell.clone(), "-c".into(), cmd.into()]);
        spawn.confirm = exec::is_power_action(&spawn.argv);
        // "fish", not "/usr/bin/fish".
        let name = std::path::Path::new(&self.shell)
            .file_name()
            .map_or(self.shell.clone(), |n| n.to_string_lossy().into_owned());
        let run = format!("Выполнить в {name}");
        let mut item = Item::new(
            "shell:run",
            cmd,
            format!("{run} · Ctrl+Enter — в терминале"),
            Icon::Builtin("run"),
            Action::Spawn(spawn),
        );
        item.emphasis = Some(run);
        item.keywords = cmd.into();
        vec![item]
    }
}
