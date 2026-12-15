//! Launch counts for ranking, fuzzel-style: one `id|count` line per item in
//! `$XDG_CACHE_HOME/dart/launches`. Apps are keyed by their desktop file id
//! (`zen.desktop`); other items by their full id.
//!
//! The file is the truth: edits made to it while the daemon runs are picked up, and a
//! launch adds one to what the file holds rather than writing the daemon's copy over it.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Debug, Default)]
pub struct History {
    counts: HashMap<String, u32>,
    path: Option<PathBuf>,
    /// Modification time of the file when last read or written.
    stamp: Option<SystemTime>,
}

/// At most this many items are remembered; the least launched go first.
const MAX_ITEMS: usize = 1000;

/// `app:zen.desktop` → `zen.desktop`, as fuzzel writes it.
fn key(id: &str) -> &str {
    id.strip_prefix("app:").unwrap_or(id)
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl History {
    /// `$XDG_CACHE_HOME/hikari/launches`. Its first time it takes over the counts dart
    /// kept in `dart/launches`, so habits carry over.
    pub fn open() -> Self {
        let cache = std::env::var_os("XDG_CACHE_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_default()
                    .join(".cache")
            });
        let path = cache.join("hikari/launches");
        let old = cache.join("dart/launches");
        if !path.exists() && old.is_file() {
            let _ = std::fs::create_dir_all(cache.join("hikari"));
            let _ = std::fs::copy(&old, &path);
        }
        Self::load(path)
    }

    pub fn load(path: PathBuf) -> Self {
        let mut h = Self {
            counts: HashMap::new(),
            path: Some(path),
            stamp: None,
        };
        h.reread();
        h
    }

    /// In memory only, for tests.
    pub fn in_memory() -> Self {
        Self::default()
    }

    fn reread(&mut self) {
        let Some(path) = &self.path else { return };
        self.stamp = mtime(path);
        self.counts = read_lines(path);
    }

    /// Picks up edits made to the file since it was last read or written (or its removal).
    pub fn refresh(&mut self) {
        if let Some(path) = &self.path
            && mtime(path) != self.stamp
        {
            self.reread();
        }
    }

    pub fn record(&mut self, id: &str) {
        self.refresh();
        let c = self.counts.entry(key(id).to_owned()).or_default();
        *c = c.saturating_add(1);
        if self.counts.len() > MAX_ITEMS
            && let Some(least) = self
                .counts
                .iter()
                .min_by_key(|(_, n)| **n)
                .map(|(k, _)| k.clone())
        {
            self.counts.remove(&least);
        }
        self.save();
    }

    /// Самые запускаемые: (ключ, сколько раз), больше — выше, при равенстве — по имени.
    pub fn top(&self, n: usize) -> Vec<(String, u32)> {
        let mut v: Vec<(String, u32)> = self.counts.iter().map(|(k, c)| (k.clone(), *c)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }

    /// Сколько всего запусков и разных пунктов.
    pub fn totals(&self) -> (u32, usize) {
        (
            self.counts
                .values()
                .copied()
                .fold(0u32, u32::saturating_add),
            self.counts.len(),
        )
    }

    /// Забыть всё (и в файле).
    pub fn clear(&mut self) {
        self.counts.clear();
        self.save();
    }

    pub fn count(&self, id: &str) -> u32 {
        self.counts.get(key(id)).copied().unwrap_or(0)
    }

    fn save(&mut self) {
        let Some(path) = &self.path else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut lines: Vec<(&String, &u32)> = self.counts.iter().collect();
        lines.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let text: String = lines.iter().map(|(k, n)| format!("{k}|{n}\n")).collect();
        use std::io::Write;
        let result = (|| -> std::io::Result<()> {
            let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
            tmp.write_all(text.as_bytes())?;
            tmp.persist(path)?;
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("hikari: {e}");
        } else {
            self.stamp = mtime(path);
        }
    }
}

/// `id|count` lines; anything else is skipped.
fn read_lines(path: &Path) -> HashMap<String, u32> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    text.lines()
        .filter_map(|l| {
            let (k, n) = l.rsplit_once('|')?;
            Some((k.trim().to_owned(), n.trim().parse().ok()?))
                .filter(|(k, _): &(String, u32)| !k.is_empty())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dart-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn tick() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }

    #[test]
    fn counts_persist_in_fuzzel_format() {
        let d = tmp("persist");
        let p = d.join("launches");
        let mut h = History::load(p.clone());
        h.record("app:zen.desktop");
        h.record("app:zen.desktop");
        h.record("power:lock");
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "zen.desktop|2\npower:lock|1\n"
        );
        let h2 = History::load(p);
        assert_eq!(h2.count("app:zen.desktop"), 2);
        assert_eq!(h2.count("zen.desktop"), 2);
        assert_eq!(h2.count("app:zed.desktop"), 0);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn edits_to_the_file_win() {
        let d = tmp("edits");
        let p = d.join("launches");
        std::fs::write(&p, "zen.desktop|195\ndiscord.desktop|7\n").unwrap();
        let mut h = History::load(p.clone());
        assert_eq!(h.count("zen.desktop"), 195);

        tick();
        std::fs::write(&p, "zen.desktop|1\n").unwrap();
        h.refresh();
        assert_eq!(
            (h.count("zen.desktop"), h.count("discord.desktop")),
            (1, 0),
            "an edit is picked up"
        );

        tick();
        std::fs::write(&p, "").unwrap();
        h.record("app:foot.desktop");
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "foot.desktop|1\n",
            "a launch adds to the emptied file"
        );

        std::fs::remove_file(&p).unwrap();
        h.refresh();
        assert_eq!(h.count("foot.desktop"), 0, "a removed file starts over");
        h.record("app:zen.desktop");
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "zen.desktop|1\n",
            "and nothing else is copied in"
        );
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn bounded() {
        let mut h = History::in_memory();
        for i in 0..MAX_ITEMS + 10 {
            h.record(&format!("x{i}"));
        }
        assert!(h.counts.len() <= MAX_ITEMS);
    }
}
