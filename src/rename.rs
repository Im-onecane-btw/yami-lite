// Переезд со старого имени yami-lite на hikari. Делается сам при первом запуске нового
// бинарника: папки yami-lite в config/data/cache/state становятся hikari (без ссылок на
// старом месте), пути внутри settings.json правятся, старые бинарник, ярлык и значок
// удаляются. Чужие конфиги шелл не трогает: строки с yami-lite в них показывает в терминале,
// заменять их — руками пользователя.

use std::path::{Path, PathBuf};
use hikari_px::paths;

const OLD: &str = "yami-lite";
const NEW: &str = "hikari";
/// старое имя в любом виде: yami-lite, yami-icons, namespace yami-dock…
const MARK: &str = "yami";

fn state_base() -> PathBuf {
    std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| paths::home().join(".local/state"))
}

/// запущены под старым именем (поставила обновлялка 1.1.2 на место yami-lite): положить себя
/// рядом как hikari, поставить ярлык и значок и перезапуститься уже им — тот уберёт yami-lite
pub fn adopt() {
    use std::os::unix::process::CommandExt;
    let exe = paths::self_exe();
    // сборка разработчика (target/debug, target/release) — не трогаем
    let dev = exe.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "debug" || n == "release");
    if exe.file_name().is_none_or(|n| n != OLD) || dev {
        return;
    }
    let new = exe.with_file_name(NEW);
    let tmp = exe.with_file_name(format!("{NEW}.new"));
    if std::fs::copy(&exe, &tmp).is_err() || std::fs::rename(&tmp, &new).is_err() {
        return;
    }
    let data = paths::data_dir();
    let icons = data.join("icons/hicolor/scalable/apps");
    let apps = data.join("applications");
    let _ = std::fs::create_dir_all(&icons);
    let _ = std::fs::create_dir_all(&apps);
    let _ = std::fs::write(icons.join("hikari.svg"), include_str!("../assets/hikari.svg"));
    let _ = std::fs::write(apps.join("hikari.desktop"), include_str!("../assets/hikari.desktop"));
    // exec на месте: тот же pid, тот же родитель (компоновщик); вернулся — значит, не вышло
    let _ = std::process::Command::new(&new).args(std::env::args_os().skip(1)).exec();
}

/// перенести старые папки; true — что-то перенесено (значит, это первый запуск после смены имени)
pub fn migrate() -> bool {
    let mut moved = false;
    for base in [paths::config_dir(), paths::data_dir(), paths::cache_dir(), state_base()] {
        let old = base.join(OLD);
        let new = base.join(NEW);
        let Ok(m) = std::fs::symlink_metadata(&old) else { continue };
        if m.file_type().is_symlink() {
            // ссылка от пробной сборки — больше не нужна
            let _ = std::fs::remove_file(&old);
        } else if m.is_dir() && crate::fileops::rename_new(&old, &new).is_ok() {
            moved = true;
        }
    }
    if moved {
        fix_settings();
    }
    remove_old_install();
    moved
}

/// пути вида ~/.config/yami-lite/… внутри своих настроек
fn fix_settings() {
    let p = paths::shell_settings();
    if let Ok(t) = std::fs::read_to_string(&p) {
        let n = t.replace(&format!("/{OLD}/"), &format!("/{NEW}/")).replace(&format!("/{OLD}\""), &format!("/{NEW}\""));
        if n != t {
            let _ = paths::write_atomic(&p, &n);
        }
    }
}

/// остатки старого имени внутри своих папок (yami-ring-tiles.json, pam/yami-lock…), тема значков
/// yami-icons, значки старых программ yami и их закрепы в доке. Каждый запуск, пока есть что
/// убирать; true — что-то убрано
pub fn cleanup() -> bool {
    let mut did = false;
    let dirs = [paths::config_dir(), paths::data_dir(), paths::cache_dir(), state_base()];
    for base in &dirs {
        did |= rename_entries(&base.join(NEW), 0);
    }
    // значки программ старого yami (yami-files, yami-play, yami-view…)
    let hicolor = paths::data_dir().join("icons/hicolor");
    if let Ok(rd) = std::fs::read_dir(&hicolor) {
        for size in rd.flatten() {
            let apps = size.path().join("apps");
            for e in std::fs::read_dir(&apps).into_iter().flatten().flatten() {
                if e.file_name().to_string_lossy().starts_with("yami-") && std::fs::remove_file(e.path()).is_ok() {
                    did = true;
                }
            }
        }
    }
    // Переносим только активную тему. При конфликте обе папки остаются на месте.
    let icons = paths::data_dir().join("icons");
    let (old, new) = (icons.join("yami-icons"), icons.join(crate::icontheme::THEME));
    if old.is_dir() && crate::icons::system_theme() == "yami-icons" {
        match crate::fileops::rename_new(&old, &new) {
            Ok(()) => {
                let idx = new.join("index.theme");
                if let Ok(t) = std::fs::read_to_string(&idx) {
                    let _ = paths::write_atomic(
                        &idx,
                        &t.replace("Name=yami icons", "Name=hikari icons"),
                    );
                }
                crate::icontheme::set_system_theme(crate::icontheme::THEME);
                did = true;
            }
            Err(e) => eprintln!("hikari: {} → {}: {e}", old.display(), new.display()),
        }
    }
    did |= clean_settings();
    did
}

/// yami-* внутри папки (на два уровня) → hikari-*; при конфликте оставляем оба
fn rename_entries(dir: &Path, depth: u32) -> bool {
    let mut did = false;
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(rest) = name.strip_prefix("yami-") {
            let to = dir.join(format!("{NEW}-{rest}"));
            match crate::fileops::rename_new(&p, &to) {
                Ok(()) => did = true,
                Err(e) => eprintln!("hikari: {} → {}: {e}", p.display(), to.display()),
            }
        } else if depth < 2 && e.file_type().is_ok_and(|t| t.is_dir()) && !p.join(".git").exists() {
            // копию репозитория для обновления (cache/hikari/src) не трогаем: это git
            did |= rename_entries(&p, depth + 1);
        }
    }
    did
}

/// в настройках: тема значков yami-icons и закрепы старых программ yami в доке
fn clean_settings() -> bool {
    let p = paths::shell_settings();
    let Ok(t) = std::fs::read_to_string(&p) else { return false };
    let Ok(mut v) = serde_json::from_str::<serde_json::Value>(&t.replace("\"yami-icons\"", "\"hikari-icons\"")) else {
        return false;
    };
    if let Some(pins) = v.get_mut("dockPins").and_then(|x| x.as_array_mut()) {
        pins.retain(|x| !x.as_str().is_some_and(|s| s.starts_with("yami-")));
    }
    let Ok(n) = serde_json::to_string_pretty(&v) else { return false };
    if serde_json::from_str::<serde_json::Value>(&t).ok() == Some(v) {
        return false;
    }
    paths::write_atomic(&p, &n).is_ok()
}

/// старый бинарник рядом с нашим, ярлык и значок
fn remove_old_install() {
    let exe = paths::self_exe();
    if let Some(dir) = exe.parent() {
        for f in ["", ".old", ".new", ".swap"] {
            let p = dir.join(format!("{OLD}{f}"));
            if p != exe {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    let data = paths::data_dir();
    for p in [
        "applications/yami-lite.desktop",
        "applications/yami-lite-settings.desktop",
        "icons/hicolor/scalable/apps/yami-lite.svg",
    ] {
        let _ = std::fs::remove_file(data.join(p));
    }
}

/// где в чужих конфигах осталось старое имя: (файл, [(номер строки, строка)]);
/// у файла с yami-lite в имени строк может не быть — его самого надо убрать
pub fn leftovers() -> Vec<(PathBuf, Vec<(usize, String)>)> {
    let mut out = vec![];
    scan(&paths::config_dir(), 0, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn scan(dir: &Path, depth: u32, out: &mut Vec<(PathBuf, Vec<(usize, String)>)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            // старая папка (yami-lite, yami-icons…) — одной строкой, без содержимого
            if p.file_name().is_some_and(|n| n.to_string_lossy().contains(MARK)) {
                out.push((p, vec![]));
            } else if depth < 2 && p.file_name().is_some_and(|n| n != NEW) {
                scan(&p, depth + 1, out);
            }
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let named = p.file_name().is_some_and(|n| n.to_string_lossy().contains(MARK));
        let lines: Vec<(usize, String)> = paths::read_capped_nofollow(&p, 512 << 10)
            .filter(|b| !b.contains(&0))
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| stale(l))
                    .map(|(i, l)| (i + 1, l.trim().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if named || !lines.is_empty() {
            out.push((p, lines));
        }
    }
}

/// в строке есть старое имя, кроме путей к существующим папкам пользователя: проект может
/// лежать в ~/Projects/yami-lite, и это не след шелла
fn stale(line: &str) -> bool {
    let stop = |c: char| c.is_whitespace() || "\"'=,;()[]{}<>".contains(c);
    let mut from = 0;
    while let Some(i) = line[from..].find(MARK).map(|i| i + from) {
        let start = line[..i].rfind(stop).map_or(0, |k| k + 1);
        let end = line[i..].find(|c: char| c == '/' || stop(c)).map_or(line.len(), |k| i + k);
        let tok = &line[start..end];
        let real_dir = (tok.starts_with('/') || tok.starts_with('~')) && paths::expand(tok).is_dir();
        if !real_dir {
            return true;
        }
        from = end;
    }
    false
}

/// текст отчёта для терминала
fn report_text(found: &[(PathBuf, Vec<(usize, String)>)]) -> String {
    let (b, d, y, n) = ("\x1b[1m", "\x1b[2m", "\x1b[33m", "\x1b[0m");
    let mut s = format!("{b}光 HIKARI{n}\n\n");
    s += &crate::i18n::select(
        "Шелл теперь называется hikari: настройки перенесены, старые бинарник и ярлык убраны.\nВ ваших конфигах ещё осталось старое имя yami — замените на hikari руками:\n",
        "The shell is now called hikari: settings moved, the old binary and shortcut removed.\nYour configs still use the old name yami — replace it with hikari by hand:\n",
    );
    for (p, lines) in found {
        s += &format!("\n{b}{}{n}\n", paths::pretty(p));
        if p.file_name().is_some_and(|f| f.to_string_lossy().contains(MARK)) {
            s += &format!(
                "  {y}{}{n}\n",
                crate::i18n::select("старый файл шелла — удалите его, когда уберёте строку подключения", "old shell file — delete it once its include line is gone")
            );
        }
        for (i, l) in lines {
            s += &format!("  {d}{i:>4}{n}  {}\n", l.replace(MARK, &format!("{y}{MARK}{n}")));
        }
    }
    s += &format!("\n{d}{}{n}\n", crate::i18n::select("Enter — закрыть", "Enter — close"));
    s
}

/// после переезда: если старое имя где-то осталось — открыть терминал со списком строк
pub fn report() {
    let found = leftovers();
    if found.is_empty() {
        return;
    }
    let file = paths::state_dir().join("rename-report.txt");
    if paths::write_atomic(&file, &report_text(&found)).is_err() {
        return;
    }
    let f = file.to_string_lossy().replace('\'', "'\\''");
    crate::app::App::spawn(&[
        crate::proc::term(),
        "-e".into(),
        "sh".into(),
        "-c".into(),
        format!("cat '{f}'; read _"),
    ]);
}

#[cfg(test)]
mod tests {
    #[test]
    fn conflict_keeps_both() {
        let dir = tempfile::tempdir().unwrap();
        for n in ["hikari-test", "yami-test"] {
            std::fs::write(dir.path().join(n), n).unwrap();
        }
        assert!(!super::rename_entries(dir.path(), 0));
        for n in ["hikari-test", "yami-test"] {
            assert_eq!(std::fs::read_to_string(dir.path().join(n)).unwrap(), n);
        }
    }

    #[test]
    fn report_lists_lines() {
        let f = vec![(
            std::path::PathBuf::from("/x/niri/yami-lite-hidden.kdl"),
            vec![(12, "spawn-at-startup \"yami-lite\"".to_string())],
        )];
        let t = super::report_text(&f);
        assert!(t.contains("yami-lite-hidden.kdl"));
        assert!(t.contains("  12"));
        assert!(t.contains("spawn-at-startup"));
    }

    #[test]
    fn user_folders_are_not_stale() {
        let here = env!("CARGO_MANIFEST_DIR");
        assert!(!super::stale(&format!("bind = \"{here}/target/x\"")) || !here.contains("yami"));
        assert!(super::stale("spawn-at-startup \"yami-lite\""));
        assert!(super::stale("match namespace=\"^yami-dock$\""));
        assert!(super::stale("icon_theme=yami-icons"));
    }
}
