//! Applications from `.desktop` files in the XDG data dirs (flatpak exports included when
//! they are in `$XDG_DATA_DIRS`).

mod desktop;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::base::{Action, Config, Icon, Item, Provider, Spawn};
use desktop::Entry;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    enabled: Option<bool>,
}

/// `[apps]`: `enabled = false` turns the provider off.
pub fn from_config(config: &Config) -> Result<Option<Box<dyn Provider>>, String> {
    let s: Settings = config.provider("apps")?;
    Ok((s.enabled != Some(false)).then(|| Box::new(Apps::new()) as Box<dyn Provider>))
}

/// Launchers whose name says nothing about the app they start.
const WRAPPERS: &[&str] = &[
    "flatpak",
    "env",
    "sh",
    "bash",
    "dbus-launch",
    "gtk-launch",
    "gio",
    "snap",
    "steam",
    "wine",
    "java",
    "python3",
    "python",
];

pub struct Apps {
    dirs: Vec<PathBuf>,
    locales: Vec<String>,
    desktops: Vec<String>,
    /// Modification times of every scanned directory, to notice installs and removals.
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
}

impl Apps {
    pub fn new() -> Self {
        Self {
            dirs: application_dirs(),
            locales: desktop::locales(),
            desktops: std::env::var("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .split(':')
                .filter(|s| !s.is_empty())
                .map(str::to_lowercase)
                .collect(),
            stamps: Vec::new(),
        }
    }

    fn item(&self, id: &str, path: &Path) -> Option<Item> {
        let text = std::fs::read_to_string(path).ok()?;
        let e = Entry::parse(&text);
        if e.get("Type") != Some("Application") || e.bool("NoDisplay") || e.bool("Hidden") {
            return None;
        }
        let shown_in = |key| {
            e.list(e.get(key))
                .iter()
                .any(|d| self.desktops.contains(&d.to_lowercase()))
        };
        if e.get("OnlyShowIn").is_some() && !shown_in("OnlyShowIn") || shown_in("NotShowIn") {
            return None;
        }
        if let Some(t) = e.get("TryExec")
            && !executable_exists(t)
        {
            return None;
        }
        let name = e.localized("Name", &self.locales)?.to_owned();
        let icon = e.get("Icon").filter(|i| !i.is_empty());
        let argv = desktop::exec_argv(e.get("Exec")?, icon, &name, &path.to_string_lossy())?;
        let generic = e.localized("GenericName", &self.locales).unwrap_or("");
        let comment = e.localized("Comment", &self.locales).unwrap_or("");
        let keywords = e.list(e.localized("Keywords", &self.locales)).join(" ");
        let exe = Path::new(&argv[0])
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let dedup = (!exe.is_empty() && !WRAPPERS.contains(&exe.as_str())).then(|| exe.clone());
        Some(Item {
            id: format!("app:{id}"),
            subtitle: [generic, comment]
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap_or("Приложение")
                .to_owned(),
            icon: match icon {
                Some(i) if i.starts_with('/') => Icon::Path(i.into()),
                Some(i) => Icon::Name(i.to_owned()),
                None => Icon::None,
            },
            keywords: [
                generic,
                keywords.as_str(),
                exe.as_str(),
                id.trim_end_matches(".desktop"),
            ]
            .join(" "),
            action: Action::Spawn(Spawn {
                argv,
                cwd: e.get("Path").filter(|p| !p.is_empty()).map(PathBuf::from),
                terminal: e.bool("Terminal"),
                confirm: false,
            }),
            dedup,
            secondary: None,
            emphasis: None,
            busy: false,
            wrap: false,
            title: name,
        })
    }

    fn stamps(&self) -> Vec<(PathBuf, Option<SystemTime>)> {
        let mut out = Vec::new();
        for d in &self.dirs {
            walk_dirs(d, &mut out);
        }
        out
    }
}

impl Default for Apps {
    fn default() -> Self {
        Self::new()
    }
}

impl Provider for Apps {
    fn id(&self) -> &'static str {
        "apps"
    }

    fn items(&mut self) -> Vec<Item> {
        let t = std::time::Instant::now();
        self.stamps = self.stamps();
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for dir in &self.dirs {
            let mut files = Vec::new();
            walk_files(dir, dir, &mut files);
            files.sort();
            for (id, path) in files {
                // The same desktop file id in a later dir is shadowed, even if hidden here.
                if seen.insert(id.clone())
                    && let Some(item) = self.item(&id, &path)
                {
                    items.push(item);
                }
            }
        }
        log::debug!(
            "{} apps from {} dirs in {:?}",
            items.len(),
            self.dirs.len(),
            t.elapsed()
        );
        items
    }

    fn changed(&mut self) -> bool {
        self.stamps() != self.stamps
    }
}

/// The .desktop file behind a launcher id ("app:foo.desktop" or "foo.desktop"), as the menu sees it.
pub fn desktop_file(id: &str) -> Option<PathBuf> {
    let id = id.strip_prefix("app:").unwrap_or(id);
    for dir in application_dirs() {
        let mut files = Vec::new();
        walk_files(&dir, &dir, &mut files);
        if let Some((_, p)) = files.into_iter().find(|(f, _)| f == id) {
            return Some(p);
        }
    }
    None
}

/// `$XDG_DATA_HOME/applications`, then `<dir>/applications` for each of `$XDG_DATA_DIRS`.
fn application_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map_or_else(|| home.join(".local/share"), PathBuf::from);
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let mut dirs = vec![data_home.join("applications")];
    for d in data_dirs.split(':').filter(|d| !d.is_empty()) {
        let p = Path::new(d).join("applications");
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    dirs
}

/// Desktop files under `dir` with their ids: the relative path with `/` turned into `-`.
fn walk_files(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        if path.is_dir() {
            walk_files(root, &path, out);
        } else if path.extension().is_some_and(|x| x == "desktop")
            && let Ok(rel) = path.strip_prefix(root)
        {
            out.push((rel.to_string_lossy().replace('/', "-"), path));
        }
    }
}

fn walk_dirs(dir: &Path, out: &mut Vec<(PathBuf, Option<SystemTime>)>) {
    out.push((
        dir.to_owned(),
        std::fs::metadata(dir).and_then(|m| m.modified()).ok(),
    ));
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            walk_dirs(&e.path(), out);
        }
    }
}

fn executable_exists(prog: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let ok = |p: &Path| {
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if prog.contains('/') {
        return ok(Path::new(prog));
    }
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| ok(&d.join(prog))))
}
