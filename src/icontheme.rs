// Стиль значков на всю систему. Шелл рисует значки программ своими стилями (hikari-px istyle) и
// сам собирает из них тему значков hikari-icons в ~/.local/share/icons: PNG всех установленных
// программ в нескольких размерах, а всё прочее (папки, файлы, символьные) — от прежней темы
// (Inherits). Тема ставится системной (GTK, gsettings, KDE, qt5ct/qt6ct) — стиль видят все
// программы. «Как в теме» — вернуть тему, что стояла до неё.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use hikari_px::istyle::{stylize, Style};

pub const THEME: &str = "hikari-icons";

/// наша ли системная тема: hikari-icons или yami-icons/dux-icons, которые ставили прошлые версии шелла
pub fn ours(theme: &str) -> bool {
    theme == THEME || theme == "yami-icons" || theme == "dux-icons"
}

/// размеры PNG в теме: от строки меню до крупной плитки
const SIZES: [i32; 6] = [16, 24, 32, 48, 64, 128];

/// что собирать: стиль, акцент, светлая ли тема. Меняется что-то из этого — пересборка
#[derive(Clone, PartialEq, Debug)]
pub struct Want {
    pub style: String,
    pub accent: u32,
    pub light: bool,
}

/// тема значков, из которой шелл берёт исходники: системная, а если системная — наша, то та,
/// что стояла до неё (иначе стиль лёг бы поверх уже стилизованных значков)
pub fn source_theme(prev: &str) -> String {
    let cur = crate::icons::system_theme();
    if ours(&cur) && !prev.is_empty() && !ours(prev) {
        prev.to_string()
    } else {
        cur
    }
}

fn icons_dir() -> PathBuf {
    hikari_px::paths::data_dir().join("icons")
}

/// собрать тему в фоне: по готовности в канал — удалось ли и текст ошибки
pub fn build(w: Want, src_theme: String, names: Vec<String>) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run(&w, &src_theme, &names));
    });
    rx
}

/// предумноженный ARGB → PNG
fn save_png(img: &hikari_px::gfx::Img, path: &Path) -> std::io::Result<()> {
    let mut buf = image::RgbaImage::new(img.w as u32, img.h as u32);
    for (i, p) in img.px.iter().enumerate() {
        let a = p >> 24;
        let un = |v: u32| {
            (v * 255 + a / 2)
                .checked_div(a)
                .map_or(0, |q| q.min(255) as u8)
        };
        buf.as_mut()[i * 4..i * 4 + 4].copy_from_slice(&[
            un((p >> 16) & 255),
            un((p >> 8) & 255),
            un(p & 255),
            a as u8,
        ]);
    }
    buf.save(path).map_err(std::io::Error::other)
}

fn run(w: &Want, src_theme: &str, names: &[String]) -> Result<(), String> {
    let style = Style::from_id(&w.style);
    let mut ic = hikari_px::icons::Icons::new(src_theme);
    let root = icons_dir();
    let tmp = root.join(format!(".{THEME}.new"));
    let _ = std::fs::remove_dir_all(&tmp);
    for s in SIZES {
        std::fs::create_dir_all(tmp.join(format!("{s}x{s}/apps"))).map_err(|e| e.to_string())?;
    }
    let mut done = 0;
    for name in names {
        // путь вместо имени (.desktop с Icon=/opt/…) тема не подменит
        if name.is_empty() || name.contains('/') {
            continue;
        }
        let Some(p) = ic.find(name, 256) else {
            continue;
        };
        let Some(raw) = hikari_px::icons::load_file(&p, 256) else {
            continue;
        };
        let sym = if style.glyph() {
            ic.find(&format!("{name}-symbolic"), 256)
                .and_then(|p| hikari_px::icons::symbolic(&p, 256))
        } else {
            None
        };
        for s in SIZES {
            let img = stylize(&raw, sym.as_ref(), s, style, w.accent, w.light);
            let _ = save_png(&img, &tmp.join(format!("{s}x{s}/apps/{name}.png")));
        }
        done += 1;
    }
    if done == 0 {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("ни одного значка программы не нашлось".into());
    }
    let dirs: Vec<String> = SIZES.iter().map(|s| format!("{s}x{s}/apps")).collect();
    let mut index = format!(
        "[Icon Theme]\nName=hikari icons\nComment=Значки программ в стиле hikari\nInherits={src_theme},hicolor\nDirectories={}\n",
        dirs.join(",")
    );
    for s in SIZES {
        index += &format!("\n[{s}x{s}/apps]\nSize={s}\nContext=Applications\nType=Fixed\n");
    }
    std::fs::write(tmp.join("index.theme"), index).map_err(|e| e.to_string())?;
    // подмена целиком: программы не видят наполовину собранную тему
    let out = root.join(THEME);
    let _ = std::fs::remove_dir_all(&out);
    std::fs::rename(&tmp, &out).map_err(|e| e.to_string())?;
    set_system_theme(THEME);
    Ok(())
}

/// ключ = значение в ini-файле (секция section): заменить или дописать; файла нет — создать,
/// только если create
fn ini_set(path: &Path, section: &str, key: &str, val: &str, create: bool) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) if create => String::new(),
        Err(_) => return,
    };
    let mut out: Vec<String> = vec![];
    let (mut in_sec, mut done, mut seen_sec) = (false, false, false);
    for l in text.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            if in_sec && !done {
                out.push(format!("{key}={val}"));
                done = true;
            }
            in_sec = t == format!("[{section}]");
            seen_sec |= in_sec;
        } else if in_sec && t.split('=').next().map(str::trim) == Some(key) {
            out.push(format!("{key}={val}"));
            done = true;
            continue;
        }
        out.push(l.to_string());
    }
    if !done {
        if !seen_sec {
            out.push(format!("[{section}]"));
        }
        out.push(format!("{key}={val}"));
    }
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(path, out.join("\n") + "\n");
}

/// сделать тему значков системной: GTK 3/4 (settings.ini), gsettings (GNOME-программы и
/// перечитывание у запущенных), KDE и qt5ct/qt6ct — где уже настроены
pub fn set_system_theme(theme: &str) {
    let cfg = hikari_px::paths::config_dir();
    for v in ["gtk-3.0", "gtk-4.0"] {
        ini_set(
            &cfg.join(v).join("settings.ini"),
            "Settings",
            "gtk-icon-theme-name",
            theme,
            true,
        );
    }
    ini_set(&cfg.join("kdeglobals"), "Icons", "Theme", theme, false);
    for q in ["qt5ct/qt5ct.conf", "qt6ct/qt6ct.conf"] {
        ini_set(&cfg.join(q), "Appearance", "icon_theme", theme, false);
    }
    if crate::proc::which("gsettings") {
        // программы перечитывают тему, только когда имя сменилось: туда и обратно
        for t in ["hicolor", theme] {
            let _ = std::process::Command::new("gsettings")
                .args(["set", "org.gnome.desktop.interface", "icon-theme", t])
                .output();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_set_replaces_or_appends() {
        let d = std::env::temp_dir().join(format!("hikari-ini-{}", std::process::id()));
        let f = d.join("settings.ini");
        ini_set(&f, "Settings", "gtk-icon-theme-name", "a", true);
        ini_set(&f, "Settings", "gtk-theme-name", "x", true);
        ini_set(&f, "Settings", "gtk-icon-theme-name", "b", true);
        let t = std::fs::read_to_string(&f).unwrap();
        assert_eq!(t.matches("[Settings]").count(), 1);
        assert!(t.contains("gtk-icon-theme-name=b") && !t.contains("=a"));
        assert!(t.contains("gtk-theme-name=x"));
        ini_set(&d.join("kdeglobals"), "Icons", "Theme", "b", false);
        assert!(!d.join("kdeglobals").exists());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn png_round_trip_keeps_alpha() {
        let img = hikari_px::gfx::Img {
            w: 2,
            h: 1,
            px: vec![0x80400000, 0],
        };
        let f = std::env::temp_dir().join(format!("hikari-png-{}.png", std::process::id()));
        save_png(&img, &f).unwrap();
        let back = image::open(&f).unwrap().to_rgba8();
        assert_eq!(back.get_pixel(0, 0).0, [128, 0, 0, 128]);
        assert_eq!(back.get_pixel(1, 0).0[3], 0);
        let _ = std::fs::remove_file(f);
    }
}
