// Переезд со старого имени yami-lite на hikari. Делается сам при первом запуске нового
// бинарника: папки yami-lite в config/data/cache/state становятся hikari (без ссылок на
// старом месте), пути внутри settings.json правятся, старые бинарник, ярлык и значок
// удаляются. Чужие конфиги шелл не трогает: строки с yami-lite в них показывает в терминале,
// заменять их — руками пользователя.

use std::path::{Path, PathBuf};
use yami_px::paths;

const OLD: &str = "yami-lite";
const NEW: &str = "hikari";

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
    if exe.file_name().is_none_or(|n| n != OLD) || exe.components().any(|c| c.as_os_str() == "target") {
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
        } else if m.is_dir() && std::fs::symlink_metadata(&new).is_err() && std::fs::rename(&old, &new).is_ok() {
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
            if depth < 2 && p.file_name().is_some_and(|n| n != NEW) {
                scan(&p, depth + 1, out);
            }
            continue;
        }
        if !ft.is_file() {
            continue;
        }
        let named = p.file_name().is_some_and(|n| n.to_string_lossy().contains(OLD));
        let lines: Vec<(usize, String)> = paths::read_capped_nofollow(&p, 512 << 10)
            .filter(|b| !b.contains(&0))
            .map(|b| {
                String::from_utf8_lossy(&b)
                    .lines()
                    .enumerate()
                    .filter(|(_, l)| l.contains(OLD))
                    .map(|(i, l)| (i + 1, l.trim().to_string()))
                    .collect()
            })
            .unwrap_or_default();
        if named || !lines.is_empty() {
            out.push((p, lines));
        }
    }
}

/// текст отчёта для терминала
fn report_text(found: &[(PathBuf, Vec<(usize, String)>)]) -> String {
    let (b, d, y, n) = ("\x1b[1m", "\x1b[2m", "\x1b[33m", "\x1b[0m");
    let mut s = format!("{b}光 HIKARI{n}\n\n");
    s += &crate::i18n::select(
        "Шелл теперь называется hikari: настройки перенесены, старые бинарник и ярлык убраны.\nВ ваших конфигах ещё осталось yami-lite — замените на hikari руками:\n",
        "The shell is now called hikari: settings moved, the old binary and shortcut removed.\nYour configs still mention yami-lite — replace it with hikari by hand:\n",
    );
    for (p, lines) in found {
        s += &format!("\n{b}{}{n}\n", paths::pretty(p));
        if p.file_name().is_some_and(|f| f.to_string_lossy().contains(OLD)) {
            s += &format!(
                "  {y}{}{n}\n",
                crate::i18n::select("старый файл шелла — удалите его, когда уберёте строку подключения", "old shell file — delete it once its include line is gone")
            );
        }
        for (i, l) in lines {
            s += &format!("  {d}{i:>4}{n}  {}\n", l.replace(OLD, &format!("{y}{OLD}{n}")));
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
}
