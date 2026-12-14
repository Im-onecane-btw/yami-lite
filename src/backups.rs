// Резервные копии настроек (вкладка «копии», по мотивам yami 3.1): снимок всей папки
// ~/.config/yami-lite одной кнопкой и сам раз в сутки (backupDaily), список копий с датой и размером,
// вернуть любую — текущее перед этим тоже сохраняется («до возврата»), так что возврат отменяем.
// Копии — папки ~/.local/share/yami-lite/backups/<дата_время>-<вид> (0700); вид: manual, daily, before.
// Свои (manual) живут, пока их не удалишь; daily и before — последние backupKeep штук каждого вида.

use crate::app::{App, State};
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::ui::{Act, Tone, Ui};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const KEEP: &[u32] = &[3, 7, 14, 30];

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub kind: String,
    /// «2026-12-14 15:30»
    pub when: String,
    pub size: u64,
}

pub fn dir() -> PathBuf {
    crate::config::data_dir().join("yami-lite/backups")
}

fn src() -> PathBuf {
    crate::config::config_dir().join("yami-lite")
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// папку целиком (обычные файлы и вложенные папки; ссылки — мимо)
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let ft = e.file_type()?;
        let dst = to.join(e.file_name());
        if ft.is_dir() {
            copy_tree(&e.path(), &dst)?;
        } else if ft.is_file() {
            std::fs::copy(e.path(), dst)?;
        }
    }
    Ok(())
}

fn size_of(p: &Path) -> u64 {
    std::fs::read_dir(p).map_or(0, |rd| {
        rd.flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => size_of(&e.path()),
                Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
                _ => 0,
            })
            .sum()
    })
}

/// копии, новые первыми
pub fn list() -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir())
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| {
                    let name = e.file_name().to_str()?.to_string();
                    let (stamp, kind) = name.rsplit_once('-')?;
                    let (d, t) = stamp.split_once('_')?;
                    let when = format!("{d} {}", t.get(..5)?.replace('-', ":"));
                    Some(Entry {
                        size: size_of(&e.path()),
                        kind: kind.to_string(),
                        when,
                        name,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

/// снять копию сейчас; daily и before сверх keep — удалить старые
pub fn make(kind: &str, keep: u32) -> Result<String, String> {
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
    let mut name = format!("{}-{kind}", crate::snap::strftime("%Y-%m-%d_%H-%M-%S"));
    // две за одну секунду (возврат сразу после ручной) — вторая с суффиксом
    let mut n = 2;
    while d.join(&name).exists() {
        name = format!("{}.{n}-{kind}", crate::snap::strftime("%Y-%m-%d_%H-%M-%S"));
        n += 1;
    }
    copy_tree(&src(), &d.join(&name)).map_err(|e| e.to_string())?;
    if kind != "manual" {
        for old in list()
            .into_iter()
            .filter(|e| e.kind == kind)
            .skip(keep.max(1) as usize)
        {
            let _ = std::fs::remove_dir_all(d.join(&old.name));
        }
    }
    Ok(name)
}

/// имя копии из списка (а не путь со стороны): без «/» и «..»
fn valid(name: &str) -> bool {
    !name.is_empty() && !name.contains('/') && name != "." && name != ".."
}

pub fn remove(name: &str) {
    if valid(name) {
        let _ = std::fs::remove_dir_all(dir().join(name));
    }
}

/// вернуть копию: текущее — в «до возврата», папка настроек — как в копии
pub fn restore(name: &str, keep: u32) -> Result<(), String> {
    let from = dir().join(name);
    if !valid(name) || !from.is_dir() {
        return Err("нет такой копии".into());
    }
    make("before", keep)?;
    let to = src();
    // старые файлы — прочь, иначе то, чего в копии не было, осталось бы
    if let Ok(rd) = std::fs::read_dir(&to) {
        for e in rd.flatten() {
            let p = e.path();
            let _ = if e.file_type().is_ok_and(|t| t.is_dir()) {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };
        }
    }
    copy_tree(&from, &to).map_err(|e| e.to_string())
}

/// пора ли суточной: последней daily нет или ей сутки
fn daily_due() -> bool {
    let newest = list().into_iter().find(|e| e.kind == "daily");
    newest.is_none_or(|e| {
        std::fs::metadata(dir().join(e.name))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_none_or(|age| age.as_secs() >= 86_400)
    })
}

static CHECKED: AtomicI64 = AtomicI64::new(0);

fn human(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.0} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / 1048576.0)
    }
}

fn kind_label(k: &str) -> &'static str {
    match k {
        "daily" => "сама, раз в сутки",
        "before" => "до возврата",
        _ => "своя",
    }
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let x2 = b.x + half + 20;
    let mut y = title(ui, b.x, b.y, b.w, "копии настроек");
    ui.toggle(
        R::new(b.x, y, half, 40),
        "копия раз в сутки",
        "сама, в фоне",
        s.backup_daily,
        Act::SBool("backup_daily"),
    );
    ui.button(
        R::new(x2, y + 6, 160, 28),
        &crate::tf!("хранить {}", "keep {}", s.backup_keep),
        "",
        Tone::Plain,
        false,
        true,
        Act::SCycle("bak_keep"),
    );
    y += 48;
    ui.button(
        R::new(b.x, y, 220, 28),
        "сохранить сейчас",
        "save",
        Tone::Plain,
        false,
        true,
        Act::SCycle("bak_make"),
    );
    if !st.bak_msg.is_empty() {
        ui.text_in(PX, R::new(b.x + 232, y, b.w - 232, 28), &st.bak_msg, t.text_dim);
    }
    y += 40;
    ui.wrap(
        PX,
        R::new(b.x, y, b.w, 40),
        "копия — вся папка ~/.config/yami-lite. «вернуть» сперва сохраняет то, что сейчас, так что возврат можно отменить",
        t.text_faint,
        2,
    );
    y += 44;
    y = title(ui, b.x, y, b.w, "сохранённые");
    let list = list();
    if list.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "пока ни одной", t.text_faint);
        return;
    }
    for e in list.iter().take(40) {
        let r = R::new(b.x, y, b.w, 36);
        ui.cv.fill(r, t.surface);
        ui.text_in(PX, R::new(r.x + 10, r.y, 150, r.h), &e.when, t.text);
        ui.text_in(PX, R::new(r.x + 160, r.y, 200, r.h), kind_label(&e.kind), t.text_dim);
        ui.text_in(PX, R::new(r.x + 360, r.y, 80, r.h), &human(e.size), t.text_faint);
        ui.button(
            R::new(r.right() - 160, r.y + 4, 116, r.h - 8),
            "вернуть",
            "",
            Tone::Plain,
            false,
            true,
            Act::BakRestore(e.name.clone()),
        );
        ui.button(
            R::new(r.right() - 38, r.y + 4, 34, r.h - 8),
            "",
            "trash",
            Tone::Ghost,
            false,
            true,
            Act::BakDel(e.name.clone()),
        );
        y += 40;
    }
}

impl App {
    pub fn bak_make(&mut self) {
        self.save_now();
        self.st.bak_msg = match make("manual", self.st.set.backup_keep) {
            Ok(_) => crate::tf!("сохранено", "saved").to_string(),
            Err(e) => crate::tf!("не вышло: {}", "failed: {}", e),
        };
        self.dirty_panels();
    }

    pub fn bak_restore(&mut self, name: &str) {
        self.save_now();
        match restore(name, self.st.set.backup_keep) {
            Ok(()) => {
                self.st.bak_msg = crate::tf!("возвращено", "restored").to_string();
                self.ipc("reload");
            }
            Err(e) => self.st.bak_msg = crate::tf!("не вышло: {}", "failed: {}", e),
        }
        self.dirty_panels();
    }

    pub fn bak_del(&mut self, name: &str) {
        remove(name);
        self.dirty_panels();
    }

    /// раз в 10 минут: включено и пора — суточная копия в фоне
    pub fn bak_tick(&mut self) {
        let n = now();
        if !self.st.set.backup_daily || n - CHECKED.load(Ordering::Relaxed) < 600 {
            return;
        }
        CHECKED.store(n, Ordering::Relaxed);
        let keep = self.st.set.backup_keep;
        std::thread::spawn(move || {
            if daily_due() {
                if let Err(e) = make("daily", keep) {
                    eprintln!("backups: {e}");
                }
            }
        });
    }
}
