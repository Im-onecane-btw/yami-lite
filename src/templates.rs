// Шаблоны приложений сообщества: формат noctalia-dev/community-templates как есть —
// папка на программу: template.toml (манифест), входной файл с токенами палитры
// ({{ colors.primary.default.hex | lighten 10 }}), хуки. Включённый шаблон перерендерится
// при каждой смене палитры/акцента; выключенный — undo_hook и удаление записанных файлов.
// Свои паки — ~/.config/hikari/templates/<id>/ (можно клонировать community-templates
// целиком); паки ниже вшиты в бинарник и при первом запуске материализуются в
// ~/.local/state/hikari/templates-src/. Цвета токенов — снимок темы hikari в тёмной и
// светлой версиях: Material-роли ложатся на палитру шелла, терминал — на те же ANSI,
// что у встроенной перекраски (recolor::Pal::ansi).

use crate::config::{config_dir, state_dir, write_atomic};
use crate::gfx::C;
use crate::recolor::Pal;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// встроенные паки (id, файл в паке, содержимое): списки — по файлам в templates/<id>/
const EMBEDDED: &[(&str, &str, &str)] = &[
    ("bat", "apply.sh", include_str!("../templates/bat/apply.sh")),
    ("bat", "bat.tmTheme", include_str!("../templates/bat/bat.tmTheme")),
    ("bat", "template.toml", include_str!("../templates/bat/template.toml")),
    ("discord", "discord-material.css", include_str!("../templates/discord/discord-material.css")),
    ("discord", "discord-midnight.css", include_str!("../templates/discord/discord-midnight.css")),
    ("discord", "discord-system24.css", include_str!("../templates/discord/discord-system24.css")),
    ("discord", "template.toml", include_str!("../templates/discord/template.toml")),
    ("dux-icons-color", "apply.sh", include_str!("../templates/dux-icons-color/apply.sh")),
    ("dux-icons-color", "dux-icons.json", include_str!("../templates/dux-icons-color/dux-icons.json")),
    ("dux-icons-color", "template.toml", include_str!("../templates/dux-icons-color/template.toml")),
    ("dux-icons-standard", "apply.sh", include_str!("../templates/dux-icons-standard/apply.sh")),
    ("dux-icons-standard", "dux-icons.json", include_str!("../templates/dux-icons-standard/dux-icons.json")),
    ("dux-icons-standard", "template.toml", include_str!("../templates/dux-icons-standard/template.toml")),
    ("fastfetch", "apply.sh", include_str!("../templates/fastfetch/apply.sh")),
    ("fastfetch", "fastfetch-colors.jsonc", include_str!("../templates/fastfetch/fastfetch-colors.jsonc")),
    ("fastfetch", "template.toml", include_str!("../templates/fastfetch/template.toml")),
    ("neovim", "apply.sh", include_str!("../templates/neovim/apply.sh")),
    ("neovim", "matugen-template.lua", include_str!("../templates/neovim/matugen-template.lua")),
    ("neovim", "template.toml", include_str!("../templates/neovim/template.toml")),
    ("obs", "matugen.obt", include_str!("../templates/obs/matugen.obt")),
    ("obs", "template.toml", include_str!("../templates/obs/template.toml")),
    ("prismlauncher", "prismlauncher.json", include_str!("../templates/prismlauncher/prismlauncher.json")),
    ("prismlauncher", "template.toml", include_str!("../templates/prismlauncher/template.toml")),
    ("qbittorrent", "config.json", include_str!("../templates/qbittorrent/config.json")),
    ("qbittorrent", "stylesheet.qss", include_str!("../templates/qbittorrent/stylesheet.qss")),
    ("qbittorrent", "template.toml", include_str!("../templates/qbittorrent/template.toml")),
    ("rofi", "rofi.rasi", include_str!("../templates/rofi/rofi.rasi")),
    ("rofi", "template.toml", include_str!("../templates/rofi/template.toml")),
    ("spicetify", "apply.sh", include_str!("../templates/spicetify/apply.sh")),
    ("spicetify", "spicetify.ini", include_str!("../templates/spicetify/spicetify.ini")),
    ("spicetify", "spicetify_colorful.ini", include_str!("../templates/spicetify/spicetify_colorful.ini")),
    ("spicetify", "template.toml", include_str!("../templates/spicetify/template.toml")),
    ("spotifast", "spotifast-dark.json", include_str!("../templates/spotifast/spotifast-dark.json")),
    ("spotifast", "spotifast-light.json", include_str!("../templates/spotifast/spotifast-light.json")),
    ("spotifast", "template.toml", include_str!("../templates/spotifast/template.toml")),
    ("starship", "apply.sh", include_str!("../templates/starship/apply.sh")),
    ("starship", "starship.toml", include_str!("../templates/starship/starship.toml")),
    ("starship", "template.toml", include_str!("../templates/starship/template.toml")),
    ("starship", "undo.sh", include_str!("../templates/starship/undo.sh")),
    ("steam", "steam.css", include_str!("../templates/steam/steam.css")),
    ("steam", "template.toml", include_str!("../templates/steam/template.toml")),
    ("telegram", "telegram.tdesktop-theme", include_str!("../templates/telegram/telegram.tdesktop-theme")),
    ("telegram", "template.toml", include_str!("../templates/telegram/template.toml")),
    ("thunar", "template.toml", include_str!("../templates/thunar/template.toml")),
    ("thunar", "thunar.css", include_str!("../templates/thunar/thunar.css")),
    ("tmux", "apply.sh", include_str!("../templates/tmux/apply.sh")),
    ("tmux", "template.toml", include_str!("../templates/tmux/template.toml")),
    ("tmux", "tmux.conf", include_str!("../templates/tmux/tmux.conf")),
    ("vscode", "template.toml", include_str!("../templates/vscode/template.toml")),
    ("vscode", "vscode.json", include_str!("../templates/vscode/vscode.json")),
    ("walker", "apply.sh", include_str!("../templates/walker/apply.sh")),
    ("walker", "template.toml", include_str!("../templates/walker/template.toml")),
    ("walker", "walker.css", include_str!("../templates/walker/walker.css")),
    ("yazi", "apply.sh", include_str!("../templates/yazi/apply.sh")),
    ("yazi", "template.toml", include_str!("../templates/yazi/template.toml")),
    ("yazi", "yazi.tmTheme", include_str!("../templates/yazi/yazi.tmTheme")),
    ("yazi", "yazi.toml", include_str!("../templates/yazi/yazi.toml")),
    ("zed", "template.toml", include_str!("../templates/zed/template.toml")),
    ("zed", "zed.json", include_str!("../templates/zed/zed.json")),
    ("zen-browser", "apply.sh", include_str!("../templates/zen-browser/apply.sh")),
    ("zen-browser", "template.toml", include_str!("../templates/zen-browser/template.toml")),
    ("zen-browser", "zen-userChrome.css", include_str!("../templates/zen-browser/zen-userChrome.css")),
    ("zen-browser", "zen-userContent.css", include_str!("../templates/zen-browser/zen-userContent.css")),
];

// ── манифест ─────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub input: Option<String>,
    /// { dark, light }: разные входные файлы по режиму
    pub input_modes: Option<(String, String)>,
    pub input_dynamic: Option<String>,
    pub outputs: Vec<String>,
    pub output_dynamic: Option<String>,
    pub requires: Option<String>,
    pub pre_hook: Option<String>,
    pub post_hook: Option<String>,
    pub undo_hook: Option<String>,
    pub hook_async: bool,
    /// gtk_extension ("gtk3"/"gtk4"): CSS приложения рендерится в hikari-extensions/ рядом
    /// с gtk.css и подключается импортом, пока встроенная тема GTK включена
    pub gtk_ext: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub category: String,
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
}

fn vstr(t: &toml::Table, k: &str) -> Option<String> {
    t.get(k).and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn parse_manifest(dir: &Path) -> Option<Template> {
    let text = std::fs::read_to_string(dir.join("template.toml")).ok()?;
    // toml::from_str<Value> читает документ целиком; Value::from_str — одно значение
    let v: toml::Value = toml::from_str(&text).ok()?;
    let id = dir.file_name()?.to_str()?.to_string();
    let catalog = v.get("catalog")?.as_table()?;
    let cat = catalog
        .get(&id)
        .or_else(|| catalog.values().next())?
        .as_table()?;
    let name = vstr(cat, "name").unwrap_or_else(|| id.clone());
    let category = vstr(cat, "category").unwrap_or_else(|| "misc".to_string());
    let mut entries = vec![];
    if let Some(tables) = v.get("templates").and_then(|t| t.as_table()) {
        let mut keys: Vec<&String> = tables.keys().collect();
        keys.sort();
        for k in keys {
            let Some(t) = tables.get(k).and_then(|x| x.as_table()) else {
                continue;
            };
            let outputs = match t.get("output_path") {
                Some(toml::Value::String(s)) => vec![s.clone()],
                Some(toml::Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(),
                _ => vec![],
            };
            let input_modes = t.get("input_path_modes").and_then(|m| m.as_table()).map(|m| {
                (
                    m.get("dark").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                    m.get("light").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                )
            });
            entries.push(Entry {
                input: vstr(t, "input_path"),
                input_modes,
                input_dynamic: vstr(t, "input_path_dynamic"),
                outputs,
                output_dynamic: vstr(t, "output_path_dynamic"),
                requires: vstr(t, "requires_path"),
                pre_hook: vstr(t, "pre_hook"),
                post_hook: vstr(t, "post_hook"),
                undo_hook: vstr(t, "undo_hook"),
                hook_async: t.get("hook_async").and_then(|x| x.as_bool()).unwrap_or(false),
                gtk_ext: vstr(t, "gtk_extension"),
            });
        }
    }
    if entries.is_empty() {
        return None;
    }
    Some(Template {
        id,
        name,
        category,
        dir: dir.to_path_buf(),
        entries,
    })
}

/// категория пака по-русски (бакеты community-templates)
pub fn category_ru(cat: &str) -> &'static str {
    match cat {
        "ai" => "ии",
        "audio" => "звук",
        "browser" => "браузер",
        "chat" => "общение",
        "compositor" => "компоновщик",
        "editor" => "редактор",
        "gaming" => "игры",
        "launcher" => "лаунчер",
        "system" => "система",
        "terminal" => "терминал",
        _ => "разное",
    }
}

fn scan_root(root: &Path, seen: &mut HashSet<String>, out: &mut Vec<Template>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for d in dirs {
        if let Some(t) = parse_manifest(&d) {
            if seen.insert(t.id.clone()) {
                out.push(t);
            }
        }
    }
}

/// все найденные шаблоны: свои паки из конфига в приоритете над встроенными; кэш — на сеанс
pub fn discover() -> &'static Vec<Template> {
    static CACHE: OnceLock<Vec<Template>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut out: Vec<Template> = vec![];
        let mut seen = HashSet::new();
        scan_root(&config_dir().join("hikari/templates"), &mut seen, &mut out);
        scan_root(&materialize_embedded(), &mut seen, &mut out);
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    })
}

fn materialize_embedded() -> PathBuf {
    let root = state_dir().join("templates-src");
    for (id, rel, content) in EMBEDDED {
        let p = root.join(id).join(rel);
        if !p.exists() {
            let _ = write_atomic(&p, content);
        }
    }
    root
}

// ── палитра: токены Noctalia на цветах hikari ────────────────────────────────

/// снимок темы в обеих версиях: токен .dark/.light берётся из своей половины,
/// .default — из текущей (def_light)
#[derive(Clone)]
pub struct Scheme {
    dark: Pal,
    light: Pal,
    def_light: bool,
    accent: C,
    /// config.shell.font_family у Noctalia — у hikari это шрифт шелла (fontShell)
    font_family: String,
}

impl Scheme {
    pub fn new(dark: Pal, light: Pal, def_light: bool, accent: C, font_family: String) -> Scheme {
        Scheme {
            dark,
            light,
            def_light,
            accent,
            font_family,
        }
    }

    fn pal(&self, mode: &str) -> &Pal {
        match mode {
            "dark" => &self.dark,
            "light" => &self.light,
            _ => {
                if self.def_light {
                    &self.light
                } else {
                    &self.dark
                }
            }
        }
    }

    fn token(&self, name: &str, mode: &str) -> Option<C> {
        if name == "source_color" {
            return Some(self.accent);
        }
        token_of(self.pal(mode), name)
    }
}

/// все имена токенов colors.* (для <* for x in colors *>)
pub const TOKEN_NAMES: &[&str] = &[
    "primary", "on_primary", "primary_container", "on_primary_container", "primary_fixed",
    "primary_fixed_dim", "on_primary_fixed", "on_primary_fixed_variant", "secondary",
    "on_secondary", "secondary_container", "on_secondary_container", "secondary_fixed",
    "secondary_fixed_dim", "on_secondary_fixed", "on_secondary_fixed_variant", "tertiary",
    "on_tertiary", "tertiary_container", "on_tertiary_container", "tertiary_fixed",
    "tertiary_fixed_dim", "on_tertiary_fixed", "on_tertiary_fixed_variant", "error", "on_error",
    "error_container", "on_error_container", "background", "on_background", "surface",
    "on_surface", "surface_variant", "on_surface_variant", "surface_dim", "surface_bright",
    "surface_container_lowest", "surface_container_low", "surface_container",
    "surface_container_high", "surface_container_highest", "outline", "outline_variant",
    "shadow", "scrim", "inverse_surface", "inverse_on_surface", "inverse_primary", "hover",
    "on_hover", "source_color", "terminal_foreground", "terminal_background",
    "terminal_cursor", "terminal_cursor_text", "terminal_selection_fg",
    "terminal_selection_bg", "terminal_normal_black", "terminal_normal_red",
    "terminal_normal_green", "terminal_normal_yellow", "terminal_normal_blue",
    "terminal_normal_magenta", "terminal_normal_cyan", "terminal_normal_white",
    "terminal_bright_black", "terminal_bright_red", "terminal_bright_green",
    "terminal_bright_yellow", "terminal_bright_blue", "terminal_bright_magenta",
    "terminal_bright_cyan", "terminal_bright_white",
];

fn token_of(p: &Pal, name: &str) -> Option<C> {
    let ansi = p.ansi();
    let term = |prefix: &str, base: usize, n: &str, p: &Pal| -> Option<C> {
        let hues = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
        let i = hues.iter().position(|h| *h == n.strip_prefix(prefix).unwrap_or(""))?;
        Some(if base + i < 16 { ansi[base + i] } else { p.text })
    };
    if name.starts_with("terminal_normal_") {
        return term("terminal_normal_", 0, name, p);
    }
    if name.starts_with("terminal_bright_") {
        return term("terminal_bright_", 8, name, p);
    }
    let cont = |c: C, k: f32| c.lerp(p.bg, k);
    let fixed = |c: C, dl: f32, ll: f32| set_l(c, if p.light { ll } else { dl });
    let on_err = if p.light {
        C::hex(0xffffff)
    } else {
        C::hex(0x2b0d0d)
    };
    Some(match name {
        "primary" => p.accent,
        "on_primary" => p.on_accent,
        "primary_container" => cont(p.accent, 0.62),
        "on_primary_container" => p.text,
        "primary_fixed" => fixed(p.accent, 0.82, 0.28),
        "primary_fixed_dim" => fixed(p.accent, 0.7, 0.38),
        "on_primary_fixed" => fixed(p.accent, 0.12, 0.9),
        "on_primary_fixed_variant" => fixed(p.accent, 0.3, 0.75),
        "secondary" => p.accent2,
        "on_secondary" => p.on_accent,
        "secondary_container" => cont(p.accent2, 0.62),
        "on_secondary_container" => p.text,
        "secondary_fixed" => fixed(p.accent2, 0.82, 0.28),
        "secondary_fixed_dim" => fixed(p.accent2, 0.7, 0.38),
        "on_secondary_fixed" => fixed(p.accent2, 0.12, 0.9),
        "on_secondary_fixed_variant" => fixed(p.accent2, 0.3, 0.75),
        "tertiary" => p.bright,
        "on_tertiary" => p.on_accent,
        "tertiary_container" => cont(p.bright, 0.62),
        "on_tertiary_container" => p.text,
        "tertiary_fixed" => fixed(p.bright, 0.82, 0.28),
        "tertiary_fixed_dim" => fixed(p.bright, 0.7, 0.38),
        "on_tertiary_fixed" => fixed(p.bright, 0.12, 0.9),
        "on_tertiary_fixed_variant" => fixed(p.bright, 0.3, 0.75),
        "error" => ansi[9],
        "on_error" => on_err,
        "error_container" => cont(ansi[1], 0.55),
        "on_error_container" => p.text,
        "background" => p.bg,
        "on_background" => p.text,
        "surface" => p.surface,
        "on_surface" => p.text,
        "surface_variant" => p.surface.lerp(p.border, 0.35),
        "on_surface_variant" => p.text_dim,
        "surface_dim" => p.bg.lerp(p.surface, 0.4),
        "surface_bright" => p.surface_hi.lerp(p.text_dim, 0.25),
        "surface_container_lowest" => p.code_bg,
        "surface_container_low" => p.bg.lerp(p.surface, 0.5),
        "surface_container" => p.surface,
        "surface_container_high" => p.surface_hi,
        "surface_container_highest" => p.surface_hi.lerp(p.text_dim, 0.22),
        "outline" => p.border,
        "outline_variant" => p.border.lerp(p.bg, 0.45),
        "shadow" | "scrim" => C::hex(0x000000).alpha(0.6),
        "inverse_surface" => p.text,
        "inverse_on_surface" => p.bg,
        "inverse_primary" => p.bright,
        "hover" => p.selection,
        "on_hover" => p.text_hi,
        "terminal_foreground" => p.text,
        "terminal_background" => p.bg,
        "terminal_cursor" => p.accent,
        "terminal_cursor_text" => p.on_accent,
        "terminal_selection_bg" => p.selection,
        "terminal_selection_fg" => p.text_hi,
        "source_color" => p.accent,
        _ => return None,
    })
}

// ── HSL ──────────────────────────────────────────────────────────────────────

fn rgb2hsl(c: C) -> (f32, f32, f32) {
    let (r, g, b) = c.rgbf();
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if max == g {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h, s, l)
}

fn hsl2c(h: f32, s: f32, l: f32, a: u32) -> C {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as i32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let q = |v: f32| (((v + m).clamp(0.0, 1.0)) * 255.0).round() as u32;
    C(a << 24 | q(r) << 16 | q(g) << 8 | q(b))
}

fn set_l(c: C, l: f32) -> C {
    let (h, s, _) = rgb2hsl(c);
    hsl2c(h, s, l, c.a())
}

fn parse_hex_str(s: &str) -> Option<C> {
    let s = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(match s.len() {
        6 => C::hex(v),
        3 => {
            let (r, g, b) = ((v >> 8) & 15, (v >> 4) & 15, v & 15);
            C::hex((r * 17) << 16 | (g * 17) << 8 | b * 17)
        }
        8 => C((v & 255) << 24 | v >> 8),
        _ => return None,
    })
}

/// тон палитры семьи: тон M3 — это HSL-светлота на доле тона, оттенок/насыщенность — от базы
fn tonal(scheme: &Scheme, fam: &str, tone: f64) -> Option<C> {
    let p = scheme.pal("default");
    let base = match fam {
        "primary" => p.accent,
        "secondary" => p.accent2,
        "tertiary" => p.bright,
        "error" => p.ansi()[9],
        "neutral" => p.text.lerp(p.bg, 0.5),
        "neutral_variant" => p.text_dim,
        _ => return None,
    };
    Some(set_l(base, (tone / 100.0) as f32))
}

// ── значения и фильтры ───────────────────────────────────────────────────────

#[derive(Clone, Debug)]
enum Val {
    Color(C),
    Str(String),
    Num(f64),
    Bool(bool),
    /// colors.<name> в цикле: .default.hex и т.п. разрешаются при обращении
    Scheme(String),
    /// palettes.<fam>.<tone> в цикле
    Tone(String, f64),
}

const FORMATS: &[&str] = &[
    "hex", "hex_stripped", "rgb", "rgb_csv", "rgba", "hsl", "hsla", "red", "green", "blue",
    "alpha", "hue", "saturation", "lightness",
];

fn fmt_num(v: f64) -> String {
    if v.fract().abs() < 1e-9 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn format_color(c: C, fmt: &str) -> String {
    let (rf, gf, bf) = c.rgbf();
    let (r, g, b) = (
        (rf * 255.0).round() as i32,
        (gf * 255.0).round() as i32,
        (bf * 255.0).round() as i32,
    );
    let a = c.a() as f64 / 255.0;
    let (h, s, l) = rgb2hsl(c);
    match fmt {
        "hex_stripped" => c.hex_str().trim_start_matches('#').to_string(),
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "rgb_csv" => format!("{r},{g},{b}"),
        "rgba" => format!("rgba({r}, {g}, {b}, {})", fmt_num(a)),
        "hsl" => format!("hsl({}, {}%, {}%)", h.round() as i32, (s * 100.0).round() as i32, (l * 100.0).round() as i32),
        "hsla" => format!("hsla({}, {}%, {}%, {})", h.round() as i32, (s * 100.0).round() as i32, (l * 100.0).round() as i32, fmt_num(a)),
        "red" => r.to_string(),
        "green" => g.to_string(),
        "blue" => b.to_string(),
        "alpha" => fmt_num(a),
        "hue" => (h.round() as i32).to_string(),
        "saturation" => (s * 100.0).round().to_string(),
        "lightness" => (l * 100.0).round().to_string(),
        _ => c.hex_str(),
    }
}

fn val_string(v: &Val, fmt: Option<&str>) -> String {
    match v {
        Val::Color(c) => format_color(*c, fmt.unwrap_or("hex")),
        Val::Str(s) => s.clone(),
        Val::Num(n) => fmt_num(*n),
        Val::Bool(b) => b.to_string(),
        Val::Scheme(_) | Val::Tone(_, _) => String::new(),
    }
}

fn truthy(v: &Val) -> bool {
    match v {
        Val::Bool(b) => *b,
        Val::Num(n) => *n != 0.0,
        Val::Str(s) => {
            let s = s.to_lowercase();
            !(s.is_empty() || s == "false" || s == "0" || s == "none")
        }
        _ => true,
    }
}

fn as_color(v: &Val) -> Result<C, String> {
    match v {
        Val::Color(c) => Ok(*c),
        Val::Str(s) => parse_hex_str(s).ok_or_else(|| format!("not a color: {s}")),
        _ => Err("not a color".to_string()),
    }
}

fn arg_num(args: &[Val], i: usize) -> f64 {
    match args.get(i) {
        Some(Val::Num(n)) => *n,
        Some(Val::Str(s)) => s.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn shift_l(c: C, dl: f32) -> C {
    let (h, s, l) = rgb2hsl(c);
    hsl2c(h, s, (l + dl).clamp(0.0, 1.0), c.a())
}

fn shift_s(c: C, ds: f32) -> C {
    let (h, s, l) = rgb2hsl(c);
    hsl2c(h, (s + ds).clamp(0.0, 1.0), l, c.a())
}

fn case_words(s: &str) -> Vec<String> {
    let mut words = vec![];
    let mut cur = String::new();
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            if ch.is_uppercase() && !cur.is_empty() && cur.chars().last().is_some_and(|c| c.is_lowercase()) {
                words.push(cur.to_lowercase());
                cur = String::new();
            }
            cur.push(ch);
        } else if !cur.is_empty() {
            words.push(cur.to_lowercase());
            cur = String::new();
        }
    }
    if !cur.is_empty() {
        words.push(cur.to_lowercase());
    }
    words
}

fn apply_filter(
    v: Val,
    fmt: &mut Option<String>,
    name: &str,
    args: &[Val],
) -> Result<Val, String> {
    let str_val = |v: Val, fmt: &mut Option<String>| -> String {
        let s = val_string(&v, fmt.as_deref());
        *fmt = None;
        s
    };
    Ok(match name {
        "lighten" => Val::Color(shift_l(as_color(&v)?, (arg_num(args, 0) / 100.0) as f32)),
        "darken" => Val::Color(shift_l(as_color(&v)?, -(arg_num(args, 0) / 100.0) as f32)),
        "saturate" => Val::Color(shift_s(as_color(&v)?, (arg_num(args, 0) / 100.0) as f32)),
        "desaturate" => Val::Color(shift_s(as_color(&v)?, -(arg_num(args, 0) / 100.0) as f32)),
        "set_alpha" => {
            let a = arg_num(args, 0);
            Val::Color(as_color(&v)?.alpha(if a > 1.0 { (a / 100.0) as f32 } else { a as f32 }))
        }
        "set_lightness" => {
            let x = arg_num(args, 0);
            Val::Color(set_l(as_color(&v)?, if x > 1.0 { (x / 100.0) as f32 } else { x as f32 }))
        }
        "set_saturation" => {
            let c = as_color(&v)?;
            let (h, _, l) = rgb2hsl(c);
            let x = arg_num(args, 0);
            Val::Color(hsl2c(h, if x > 1.0 { (x / 100.0) as f32 } else { x as f32 }, l, c.a()))
        }
        "set_hue" => {
            let c = as_color(&v)?;
            let (_, s, l) = rgb2hsl(c);
            Val::Color(hsl2c(arg_num(args, 0) as f32, s, l, c.a()))
        }
        "rotate_hue" => {
            let c = as_color(&v)?;
            let (h, s, l) = rgb2hsl(c);
            Val::Color(hsl2c(h + arg_num(args, 0) as f32, s, l, c.a()))
        }
        "set_red" | "set_green" | "set_blue" => {
            let c = as_color(&v)?;
            let x = arg_num(args, 0).clamp(0.0, 255.0) as u32;
            let (sh, other) = match name {
                "set_red" => (16, 0x00ffffu32),
                "set_green" => (8, 0xff00ff),
                _ => (0, 0xffff00),
            };
            Val::Color(C(c.0 & other | x << sh))
        }
        "grayscale" => {
            let c = as_color(&v)?;
            let (r, g, b) = c.rgbf();
            let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            Val::Color(C::from_f(y, y, y).alpha(c.a() as f32 / 255.0))
        }
        "invert" => {
            let c = as_color(&v)?;
            let (r, g, b) = c.rgbf();
            Val::Color(C::from_f(1.0 - r, 1.0 - g, 1.0 - b).alpha(c.a() as f32 / 255.0))
        }
        "auto_lightness" => {
            let c = as_color(&v)?;
            let d = (arg_num(args, 0) / 100.0) as f32;
            let (_, _, l) = rgb2hsl(c);
            Val::Color(shift_l(c, if l >= 0.5 { d } else { -d }))
        }
        "blend" | "harmonize" => {
            let c = as_color(&v)?;
            let other = as_color(&args[0])?;
            let amt = if name == "harmonize" { 1.0 } else { arg_num(args, 1) };
            let amt = if amt == 0.0 && args.len() < 2 { 1.0 } else { amt };
            let (h1, s1, l1) = rgb2hsl(c);
            let (mut h2, s2, l2) = rgb2hsl(other);
            let mut dh = h2 - h1;
            while dh > 180.0 {
                dh -= 360.0;
            }
            while dh < -180.0 {
                dh += 360.0;
            }
            if name == "harmonize" {
                dh = dh.clamp(-15.0, 15.0);
                h2 = h1 + dh;
                Val::Color(hsl2c(h2, s1, l1, c.a()))
            } else {
                let k = amt.clamp(0.0, 1.0) as f32;
                Val::Color(hsl2c(h1 + dh * k, s1 + (s2 - s1) * k, l1 + (l2 - l1) * k, c.a()))
            }
        }
        "to_color" => Val::Color(as_color(&v)?),
        "replace" => {
            let s = str_val(v, fmt);
            let a = args.first().map(|x| val_string(x, None)).unwrap_or_default();
            let b = args.get(1).map(|x| val_string(x, None)).unwrap_or_default();
            Val::Str(s.replace(&a, &b))
        }
        "lower_case" => Val::Str(str_val(v, fmt).to_lowercase()),
        "snake_case" => Val::Str(case_words(&str_val(v, fmt)).join("_")),
        "kebab_case" => Val::Str(case_words(&str_val(v, fmt)).join("-")),
        "camel_case" => {
            let w = case_words(&str_val(v, fmt));
            Val::Str(
                w.iter()
                    .enumerate()
                    .map(|(i, x)| {
                        if i == 0 {
                            x.clone()
                        } else {
                            cap(x)
                        }
                    })
                    .collect(),
            )
        }
        "pascal_case" => Val::Str(case_words(&str_val(v, fmt)).iter().map(|x| cap(x)).collect()),
        other => return Err(format!("unknown filter {other}")),
    })
}

fn cap(s: &str) -> String {
    let mut it = s.chars();
    match it.next() {
        Some(f) => f.to_uppercase().collect::<String>() + it.as_str(),
        None => String::new(),
    }
}

// ── выражения ────────────────────────────────────────────────────────────────

type Scope = HashMap<String, Val>;

fn split_pipeline(expr: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut depth = 0i32;
    for ch in expr.chars() {
        match q {
            Some(qc) => {
                cur.push(ch);
                if ch == qc {
                    q = None;
                }
            }
            None => match ch {
                '"' | '\'' => {
                    q = Some(ch);
                    cur.push(ch);
                }
                '(' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    depth -= 1;
                    cur.push(ch);
                }
                '|' if depth == 0 => {
                    out.push(cur.trim().to_string());
                    cur = String::new();
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn split_args(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut q: Option<char> = None;
    for ch in s.chars() {
        match q {
            Some(qc) => {
                if ch == qc {
                    q = None;
                } else {
                    cur.push(ch);
                }
            }
            None => match ch {
                '"' | '\'' => q = Some(ch),
                ',' => {
                    out.push(cur.trim().to_string());
                    cur = String::new();
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.trim().is_empty() || !out.is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

fn parse_arg(s: &str, scheme: &Scheme, scope: &Scope, dir: &Path) -> Val {
    let s = s.trim();
    if let Ok(n) = s.parse::<f64>() {
        return Val::Num(n);
    }
    resolve_base(s, scheme, scope, dir).map(|(v, _)| v).unwrap_or_else(|_| Val::Str(s.trim_matches('"').to_string()))
}

fn parse_filter<'a>(tok: &'a str, scheme: &Scheme, scope: &Scope, dir: &Path) -> Result<(&'a str, Vec<Val>), String> {
    let tok = tok.trim();
    let (name, argstr): (&str, String) = if let Some(i) = tok.find('(') {
        if tok.ends_with(')') {
            (&tok[..i], tok[i + 1..tok.len() - 1].to_string())
        } else {
            (tok, String::new())
        }
    } else if let Some(i) = tok.find(':') {
        (&tok[..i], tok[i + 1..].to_string())
    } else {
        match tok.split_once(char::is_whitespace) {
            Some((n, rest)) => (n, rest.trim().to_string()),
            None => (tok, String::new()),
        }
    };
    let args = if argstr.trim().is_empty() {
        vec![]
    } else if argstr.contains(',') {
        split_args(&argstr).iter().map(|a| parse_arg(a, scheme, scope, dir)).collect()
    } else {
        vec![parse_arg(&argstr, scheme, scope, dir)]
    };
    Ok((name.trim(), args))
}

fn resolve_base(
    path: &str,
    scheme: &Scheme,
    scope: &Scope,
    dir: &Path,
) -> Result<(Val, Option<String>), String> {
    let path = path.trim();
    if path.starts_with('"') && path.len() >= 2 && path.ends_with('"') {
        return Ok((Val::Str(path[1..path.len() - 1].to_string()), None));
    }
    if let Ok(n) = path.parse::<f64>() {
        return Ok((Val::Num(n), None));
    }
    if let Some(v) = scope.get(path) {
        return Ok((v.clone(), None));
    }
    let parts: Vec<&str> = path.split('.').collect();
    let fmt_of = |p: &[&str]| -> Option<String> {
        p.last().filter(|x| FORMATS.contains(x)).map(|x| x.to_string())
    };
    match parts[0] {
        "mode" => Ok((Val::Str(if scheme.def_light { "light" } else { "dark" }.to_string()), None)),
        "image" => Ok((Val::Str(String::new()), None)),
        "config_dir" => Ok((Val::Str(dir.to_string_lossy().to_string()), None)),
        "config" => {
            // config.shell.font_family — единственный конфиг-токен в комьюнити-паках
            if path == "config.shell.font_family" {
                let f = if scheme.font_family.is_empty() {
                    "monospace".to_string()
                } else {
                    scheme.font_family.clone()
                };
                Ok((Val::Str(f), None))
            } else {
                Err(format!("unknown token {path}"))
            }
        }
        "colors" => {
            if parts.len() < 2 {
                return Err("colors without a token".to_string());
            }
            let name = parts[1];
            let has_fmt = parts.len() >= 3 && FORMATS.contains(parts.last().unwrap());
            let mut mode = "default";
            if parts.len() >= 3 {
                let m = if has_fmt { parts[2] } else { parts[parts.len() - 1] };
                if ["dark", "light", "default"].contains(&m) {
                    mode = m;
                }
            }
            let c = scheme
                .token(name, mode)
                .ok_or_else(|| format!("unknown color token {name}"))?;
            Ok((Val::Color(c), if has_fmt { fmt_of(&parts) } else { None }))
        }
        "palettes" => {
            if parts.len() < 3 {
                return Err("palettes without family/tone".to_string());
            }
            let tone: f64 = parts[2].parse().map_err(|_| format!("bad tone in {path}"))?;
            let c = tonal(scheme, parts[1], tone).ok_or_else(|| format!("unknown palette {}", parts[1]))?;
            Ok((Val::Color(c), fmt_of(&parts)))
        }
        first => {
            let Some(base) = scope.get(first) else {
                return Err(format!("unknown token {path}"));
            };
            let rest = &parts[1..];
            match base {
                Val::Scheme(name) => {
                    let has_fmt = !rest.is_empty() && FORMATS.contains(rest.last().unwrap());
                    let mut mode = "default";
                    if !rest.is_empty() {
                        let m = if has_fmt && rest.len() > 1 { rest[0] } else if !has_fmt { rest[0] } else { "default" };
                        if ["dark", "light", "default"].contains(&m) {
                            mode = m;
                        }
                    }
                    let c = scheme
                        .token(name, mode)
                        .ok_or_else(|| format!("unknown color token {name}"))?;
                    Ok((Val::Color(c), if has_fmt { fmt_of(rest) } else { None }))
                }
                Val::Tone(fam, tone) => {
                    let c = tonal(scheme, fam, *tone).ok_or_else(|| format!("unknown palette {fam}"))?;
                    Ok((Val::Color(c), fmt_of(rest)))
                }
                Val::Color(c) => Ok((Val::Color(*c), fmt_of(rest))),
                _ => {
                    if rest.is_empty() {
                        Ok((base.clone(), None))
                    } else {
                        Err(format!("cannot index {path}"))
                    }
                }
            }
        }
    }
}

fn eval_expr(
    expr: &str,
    scheme: &Scheme,
    scope: &Scope,
    dir: &Path,
) -> Result<String, String> {
    let parts = split_pipeline(expr);
    if parts.is_empty() {
        return Ok(String::new());
    }
    let (mut v, mut fmt) = resolve_base(&parts[0], scheme, scope, dir)?;
    // Scheme/Tone без формата в конце — просто значение (hex для цвета мы зарезолвили выше
    // только когда был хвост пути; голый colors.цикл даёт Scheme — резолвим его в default)
    match &v {
        Val::Scheme(name) => {
            v = Val::Color(scheme.token(name, "default").ok_or_else(|| format!("unknown color token {name}"))?);
        }
        Val::Tone(fam, tone) => {
            v = Val::Color(tonal(scheme, fam, *tone).ok_or_else(|| format!("unknown palette {fam}"))?);
        }
        _ => {}
    }
    for tok in &parts[1..] {
        let (name, args) = parse_filter(tok, scheme, scope, dir)?;
        v = apply_filter(v, &mut fmt, name, &args)?;
    }
    Ok(val_string(&v, fmt.as_deref()))
}

// ── блоки <* ... *>: if/for ──────────────────────────────────────────────────

enum Tok {
    Text(String),
    Expr(String),
    Block(String),
}

enum Node {
    Text(String),
    Expr(String),
    If(String, Vec<Node>, Vec<Node>),
    For(Vec<String>, String, Vec<Node>),
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    // блок на отдельной строке (только пробелы вокруг) — строка уходит целиком
    let mut joined = String::new();
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if t.starts_with("<*") && t.ends_with("*>") && t.matches("<*").count() == 1 {
            joined.push_str(t);
        } else {
            joined.push_str(line);
        }
    }
    let b = joined.as_bytes();
    let mut out = vec![];
    let mut i = 0usize;
    while i < b.len() {
        // {{{ и }}} — экранированные одинарные скобки (секции yazi: Icons {{{ ... }}})
        let e = joined[i..].find("{{").map(|x| x + i);
        let c3 = joined[i..].find("}}}").map(|x| x + i);
        let bl = joined[i..].find("<*").map(|x| x + i);
        let next = [e, c3, bl].into_iter().flatten().min();
        let Some(next) = next else { break };
        if next > i {
            out.push(Tok::Text(joined[i..next].to_string()));
        }
        if joined[next..].starts_with("{{{") {
            out.push(Tok::Text("{".to_string()));
            i = next + 3;
            continue;
        }
        if joined[next..].starts_with("}}}") {
            out.push(Tok::Text("}".to_string()));
            i = next + 3;
            continue;
        }
        if joined[next..].starts_with("{{") {
            let Some(end) = joined[next..].find("}}") else {
                return Err("unclosed {{".to_string());
            };
            out.push(Tok::Expr(joined[next + 2..next + end].trim().to_string()));
            i = next + end + 2;
        } else {
            let Some(end) = joined[next..].find("*>") else {
                return Err("unclosed <*".to_string());
            };
            out.push(Tok::Block(joined[next + 2..next + end].trim().to_string()));
            i = next + end + 2;
        }
    }
    if i < b.len() {
        out.push(Tok::Text(joined[i..].to_string()));
    }
    Ok(out)
}

fn parse_nodes(toks: &[Tok], pos: &mut usize) -> Result<(Vec<Node>, Option<String>), String> {
    let mut nodes = vec![];
    while *pos < toks.len() {
        match &toks[*pos] {
            Tok::Text(s) => {
                nodes.push(Node::Text(s.clone()));
                *pos += 1;
            }
            Tok::Expr(s) => {
                nodes.push(Node::Expr(s.clone()));
                *pos += 1;
            }
            Tok::Block(s) => {
                let head = s.split_whitespace().next().unwrap_or("");
                match head {
                    "else" | "endif" | "endfor" => {
                        let h = head.to_string();
                        *pos += 1;
                        return Ok((nodes, Some(h)));
                    }
                    "if" => {
                        let cond = s[2..].trim().to_string();
                        *pos += 1;
                        let (then, stop) = parse_nodes(toks, pos)?;
                        let mut els = vec![];
                        if stop.as_deref() == Some("else") {
                            let (e, _) = parse_nodes(toks, pos)?;
                            els = e;
                        }
                        nodes.push(Node::If(cond, then, els));
                    }
                    "for" => {
                        let rest = s[3..].trim();
                        let Some((vars, iter)) = rest.split_once(" in ") else {
                            return Err(format!("bad for: {s}"));
                        };
                        let vars: Vec<String> = vars.split(',').map(|x| x.trim().to_string()).collect();
                        *pos += 1;
                        let (body, _) = parse_nodes(toks, pos)?;
                        nodes.push(Node::For(vars, iter.trim().to_string(), body));
                    }
                    other => return Err(format!("unknown block {other}")),
                }
            }
        }
    }
    Ok((nodes, None))
}

fn eval_cond(cond: &str, scheme: &Scheme, scope: &Scope, dir: &Path) -> Result<bool, String> {
    let c = cond.trim();
    let (neg, c) = match c.strip_prefix("not ") {
        Some(r) => (true, r.trim()),
        None => (false, c),
    };
    let inner = c.strip_prefix("{{").and_then(|x| x.strip_suffix("}}")).unwrap_or(c);
    let (v, _) = resolve_base(inner.trim(), scheme, scope, dir)?;
    Ok(truthy(&v) ^ neg)
}

fn render_nodes(
    nodes: &[Node],
    scheme: &Scheme,
    scope: &Scope,
    dir: &Path,
    out: &mut String,
) -> Result<(), String> {
    for n in nodes {
        match n {
            Node::Text(s) => out.push_str(s),
            Node::Expr(s) => {
                // голые else/endif в тексте выражением не являются (страховка от битых паков)
                out.push_str(&eval_expr(s, scheme, scope, dir)?);
            }
            Node::If(cond, then, els) => {
                let branch = if eval_cond(cond, scheme, scope, dir)? { then } else { els };
                render_nodes(branch, scheme, scope, dir, out)?;
            }
            Node::For(vars, iter, body) => {
                let items: Vec<Vec<Val>> = if iter == "colors" {
                    TOKEN_NAMES
                        .iter()
                        .map(|n| {
                            if vars.len() >= 2 {
                                vec![Val::Str(n.to_string()), Val::Scheme(n.to_string())]
                            } else {
                                vec![Val::Str(n.to_string())]
                            }
                        })
                        .collect()
                } else if let Some(fam) = iter.strip_prefix("palettes.") {
                    [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 95.0, 99.0, 100.0]
                        .iter()
                        .map(|t| {
                            if vars.len() >= 2 {
                                vec![Val::Num(*t), Val::Tone(fam.to_string(), *t)]
                            } else {
                                vec![Val::Num(*t)]
                            }
                        })
                        .collect()
                } else if let Some((a, b)) = iter.split_once("..") {
                    let (a, b): (i64, i64) = (
                        a.trim().parse().map_err(|_| format!("bad range {iter}"))?,
                        b.trim().parse().map_err(|_| format!("bad range {iter}"))?,
                    );
                    (a..b).map(|i| vec![Val::Num(i as f64)]).collect()
                } else {
                    return Err(format!("unsupported iterable {iter}"));
                };
                let n_items = items.len();
                for (idx, item) in items.into_iter().enumerate() {
                    let mut sc = scope.clone();
                    for (k, v) in vars.iter().zip(item) {
                        sc.insert(k.clone(), v);
                    }
                    sc.insert("loop.index".to_string(), Val::Num(idx as f64));
                    sc.insert("loop.first".to_string(), Val::Bool(idx == 0));
                    sc.insert("loop.last".to_string(), Val::Bool(idx + 1 == n_items));
                    render_nodes(body, scheme, &sc, dir, out)?;
                }
            }
        }
    }
    Ok(())
}

/// отрендерить тело шаблона; неизвестный токен/фильтр — ошибка записи (пакет пропускается)
pub fn render(text: &str, scheme: &Scheme, dir: &Path) -> Result<String, String> {
    let toks = tokenize(text)?;
    let mut pos = 0usize;
    // parse_nodes общий: стоп-теги на верхнем уровне = битый шаблон
    let (nodes, stop) = parse_nodes(&toks, &mut pos)?;
    if let Some(s) = stop {
        return Err(format!("stray block {s}"));
    }
    let mut out = String::new();
    render_nodes(&nodes, scheme, &Scope::new(), dir, &mut out)?;
    Ok(out)
}

// ── применение ───────────────────────────────────────────────────────────────

fn expand_path(p: &str) -> PathBuf {
    let home = crate::config::home();
    let xdg = |var: &str, def: PathBuf| std::env::var(var).map(PathBuf::from).unwrap_or(def);
    let conf = xdg("XDG_CONFIG_HOME", home.join(".config"));
    let data = xdg("XDG_DATA_HOME", home.join(".local/share"));
    let state = xdg("XDG_STATE_HOME", home.join(".local/state"));
    let cache = xdg("XDG_CACHE_HOME", home.join(".cache"));
    if let Some(r) = p.strip_prefix("$XDG_CONFIG_HOME") {
        return conf.join(r.trim_start_matches('/'));
    }
    if let Some(r) = p.strip_prefix("$XDG_DATA_HOME") {
        return data.join(r.trim_start_matches('/'));
    }
    if let Some(r) = p.strip_prefix("$XDG_STATE_HOME") {
        return state.join(r.trim_start_matches('/'));
    }
    if let Some(r) = p.strip_prefix("$XDG_CACHE_HOME") {
        return cache.join(r.trim_start_matches('/'));
    }
    if p == "~" {
        return home;
    }
    if let Some(r) = p.strip_prefix("~/") {
        return home.join(r);
    }
    PathBuf::from(p)
}

fn run_hook(cmd: &str, dir: &Path, async_: bool) -> bool {
    let cmd = cmd
        .replace("{{ config_dir }}", &dir.to_string_lossy())
        .replace("{{config_dir}}", &dir.to_string_lossy());
    let mut c = std::process::Command::new("sh");
    c.arg("-c").arg(&cmd).current_dir(dir);
    if async_ {
        match c.spawn() {
            Ok(mut ch) => {
                std::thread::spawn(move || {
                    let _ = ch.wait();
                });
                true
            }
            Err(e) => {
                eprintln!("hikari templates: hook spawn: {e}");
                false
            }
        }
    } else {
        match c.status() {
            Ok(s) => {
                if !s.success() {
                    eprintln!("hikari templates: hook failed: {cmd}");
                }
                s.success()
            }
            Err(e) => {
                eprintln!("hikari templates: hook spawn: {e}");
                false
            }
        }
    }
}

fn run_capture(cmd: &str, dir: &Path) -> Option<String> {
    let cmd = cmd.replace("{{ config_dir }}", &dir.to_string_lossy());
    let o = std::process::Command::new("sh")
        .arg("-c")
        .arg(&cmd)
        .current_dir(dir)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s.lines().last().unwrap_or(&s).trim().to_string())
    }
}

fn state_path() -> PathBuf {
    state_dir().join("app-templates.json")
}

fn load_state() -> HashMap<String, Vec<String>> {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_state(s: &HashMap<String, Vec<String>>) {
    if let Ok(t) = serde_json::to_string_pretty(s) {
        let _ = write_atomic(&state_path(), &t);
    }
}

/// убрать записанный файл шаблона; hikari-extensions заодно вынимает свой @import из gtk.css
fn cleanup_output(p: &str) {
    let path = Path::new(p);
    if p.contains("hikari-extensions") {
        if let Some(dir) = path.parent().and_then(|d| d.parent()) {
            let css = dir.join("gtk.css");
            if let Ok(t) = std::fs::read_to_string(&css) {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                let line = format!("@import url(\"hikari-extensions/{file}\");");
                let kept: Vec<&str> = t.lines().filter(|l| l.trim() != line).collect();
                let text = kept.join("\n") + "\n";
                if text.trim() != t.trim() {
                    let _ = write_atomic(&css, &text);
                }
            }
        }
    }
    let _ = std::fs::remove_file(path);
}

/// перерендерить включённые шаблоны и убрать выключенные (undo-хуки + записанные файлы);
/// зовётся из нити перекраски вместе с recolor::apply. gtk_on — встроенная тема GTK
/// (themeApps): без неё gtk_extension не рендерится, как и у Noctalia
pub fn apply(scheme: &Scheme, enabled: &[String], gtk_on: bool) {
    let known = discover();
    let on: HashSet<&str> = enabled.iter().map(|s| s.as_str()).collect();
    let mut state = load_state();

    // выключенные: undo до победного (неудачный хук повторится на следующей смене палитры)
    let off: Vec<String> = state.keys().filter(|id| !on.contains(id.as_str())).cloned().collect();
    for id in off {
        let mut ok = true;
        if let Some(tpl) = known.iter().find(|t| &t.id == &id) {
            for e in &tpl.entries {
                if let Some(u) = &e.undo_hook {
                    if !run_hook(u, &tpl.dir, e.hook_async) {
                        ok = false;
                    }
                }
            }
        }
        if ok {
            if let Some(outs) = state.remove(&id) {
                for o in &outs {
                    cleanup_output(o);
                }
            }
        }
    }

    for tpl in known.iter() {
        if !on.contains(tpl.id.as_str()) {
            continue;
        }
        let mut written: Vec<String> = vec![];
        let mut rendered_any = false;
        for e in &tpl.entries {
            // gtk_extension живёт только пока включена встроенная тема GTK
            if e.gtk_ext.is_some() && !gtk_on {
                rendered_any = true;
                continue;
            }
            if let Some(req) = &e.requires {
                if !expand_path(req).exists() {
                    continue;
                }
            }
            // вход
            let input_rel: Option<String> = if let Some(dynp) = &e.input_dynamic {
                run_capture(dynp, &tpl.dir).map(|p| {
                    if Path::new(&p).is_absolute() {
                        p
                    } else {
                        tpl.dir.join(&p).to_string_lossy().to_string()
                    }
                })
            } else if let Some((dark, light)) = &e.input_modes {
                Some(if scheme.def_light { light.clone() } else { dark.clone() })
            } else {
                e.input.clone()
            };
            let Some(input_rel) = input_rel else { continue };
            let input_path = if Path::new(&input_rel).is_absolute() {
                PathBuf::from(&input_rel)
            } else {
                tpl.dir.join(&input_rel)
            };
            let Ok(text) = std::fs::read_to_string(&input_path) else {
                continue;
            };
            let Ok(rendered) = render(&text, scheme, &tpl.dir) else {
                continue;
            };
            rendered_any = true;
            // gtk_extension: свой CSS рядом с gtk.css + импорт после hikari-colors.css
            if let Some(ver) = &e.gtk_ext {
                let dir = config_dir().join(if ver == "gtk4" { "gtk-4.0" } else { "gtk-3.0" });
                let out = dir.join("hikari-extensions").join(format!("{}.css", tpl.id));
                if write_atomic(&out, &rendered).is_ok() {
                    let line = format!("@import url(\"hikari-extensions/{}.css\");", tpl.id);
                    let main = dir.join("gtk.css");
                    let t = std::fs::read_to_string(&main).unwrap_or_default();
                    if !t.lines().any(|l| l.trim() == line) {
                        let anchor = "@import url(\"hikari-colors.css\");";
                        let text = if let Some(i) = t.find(anchor) {
                            let end = t[i..].find('\n').map(|x| i + x + 1).unwrap_or(t.len());
                            format!("{}{}\n{}", &t[..end], line, &t[end..])
                        } else {
                            format!("{line}\n{t}")
                        };
                        let _ = write_atomic(&main, &text);
                    }
                    written.push(out.to_string_lossy().to_string());
                }
                continue;
            }
            // выход
            let outputs: Vec<PathBuf> = if let Some(dynp) = &e.output_dynamic {
                run_capture(dynp, &tpl.dir).map(|p| vec![expand_path(&p)]).unwrap_or_default()
            } else {
                e.outputs.iter().map(|o| expand_path(o)).collect()
            };
            if outputs.is_empty() {
                continue;
            }
            if let Some(h) = &e.pre_hook {
                run_hook(h, &tpl.dir, e.hook_async);
            }
            for o in &outputs {
                if write_atomic(o, &rendered).is_ok() {
                    written.push(o.to_string_lossy().to_string());
                }
            }
            if let Some(h) = &e.post_hook {
                run_hook(h, &tpl.dir, e.hook_async);
            }
        }
        // что перерендер больше не пишет (выключили GTK, убрали запись) — убрать за собой;
        // ничего не отрендерилось (ошибка входа/токена) — прежние файлы и состояние не трогаем
        if rendered_any {
            if let Some(old) = state.remove(&tpl.id) {
                for o in &old {
                    if !written.contains(o) {
                        cleanup_output(o);
                    }
                }
            }
            if !written.is_empty() {
                state.insert(tpl.id.clone(), written);
            }
        }
    }
    save_state(&state);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    fn scheme() -> Scheme {
        let mk = |light: bool| {
            let t = Theme::new(0x5150b3, 1.0, 0.5, 0.0, 1.0, light);
            Pal::of(&t)
        };
        Scheme::new(mk(false), mk(true), false, C::hex(0x5150b3), String::new())
    }

    #[test]
    fn renders_colors_filters_and_blocks() {
        let s = scheme();
        let dir = Path::new("/tmp");
        let out = render(
            "a={{ colors.primary.default.hex }} b={{ colors.primary.default.hex_stripped }}\n\
             c={{ colors.primary.default.hex | lighten 10 }} d={{ colors.surface.default.rgba | set_alpha 0.5 }}\n\
             e={{ colors.terminal_normal_red.light.hex }}\n\
             <* if {{ mode }} *>\nmode-ok\n<* else *>\nbad\n<* endif *>\n\
             <* for i in 0..3 *>{{ i }},<* endfor *>\n\
             <* for n, v in colors *>{{ n }}={{ v.default.hex }};<* endfor *>",
            &s,
            dir,
        )
        .unwrap();
        assert!(out.starts_with("a=#5150b3 b=5150b3"), "{out}");
        assert!(out.contains("mode-ok"), "{out}");
        assert!(out.contains("0,1,2,"), "{out}");
        assert!(out.contains("primary=#5150b3;"), "{out}");
        // set_alpha на rgba даёт полупрозрачный цвет
        assert!(out.contains("rgba(") && out.contains("0.5"), "{out}");
    }

    #[test]
    fn string_filter_after_format() {
        let s = scheme();
        let out = render(
            "{{ colors.primary.default.hex | replace: \"#\", \"\" }} {{ \"05\" | replace: \"0\", \"0x\" }}",
            &s,
            Path::new("/tmp"),
        )
        .unwrap();
        assert_eq!(out, "5150b3 0x5");
    }

    #[test]
    fn unknown_token_is_an_error_not_a_silent_empty() {
        let s = scheme();
        assert!(render("{{ colors.nope.default.hex }}", &s, Path::new("/tmp")).is_err());
        assert!(render("{{ colors.primary.default.hex | nosuchfilter }}", &s, Path::new("/tmp")).is_err());
    }

    #[test]
    fn manifest_parses_noctalia_shape() {
        let d = std::env::temp_dir().join("hikari-tpl-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("mypack")).unwrap();
        std::fs::write(
            d.join("mypack/template.toml"),
            "[catalog.mypack]\nname = \"My Pack\"\ncategory = \"terminal\"\n\n\
             [templates.main]\ninput_path = \"in.conf\"\n\
             output_path = [\"$XDG_CONFIG_HOME/a/b.conf\", \"$XDG_CONFIG_HOME/a/c.conf\"]\n\
             post_hook = \"bash '{{ config_dir }}/apply.sh'\"\n",
        )
        .unwrap();
        let t = parse_manifest(&d.join("mypack")).unwrap();
        assert_eq!(t.id, "mypack");
        assert_eq!(t.name, "My Pack");
        assert_eq!(t.entries.len(), 1);
        assert_eq!(t.entries[0].outputs.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// каждый встроенный пак обязан рендерится целиком: иначе пак не вендорим, а чиним движок
    #[test]
    fn vendored_packs_render() {
        let s = scheme();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let mut fails: Vec<String> = vec![];
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&root)
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
            .unwrap_or_default();
        dirs.sort();
        for dir in &dirs {
            let pid = dir.file_name().unwrap().to_string_lossy().to_string();
            let Some(tpl) = parse_manifest(dir) else {
                fails.push(format!("{pid}: no manifest"));
                continue;
            };
            for e in &tpl.entries {
                if e.input_dynamic.is_some() {
                    continue;
                }
                let rel = if let Some((dark, _)) = &e.input_modes {
                    dark.clone()
                } else if let Some(i) = &e.input {
                    i.clone()
                } else {
                    continue;
                };
                let Ok(text) = std::fs::read_to_string(dir.join(&rel)) else {
                    fails.push(format!("{pid}: missing input {rel}"));
                    continue;
                };
                if let Err(err) = render(&text, &s, dir) {
                    fails.push(format!("{pid}/{rel}: {err}"));
                }
            }
        }
        assert!(fails.is_empty(), "vendored packs failed to render:\n{}", fails.join("\n"));
    }

    /// ручной smoke всего цикла: свой пак в конфиге → рендер+файл+хук → выключение → undo+удаление.
    /// Гонять ОДИН: `cargo test templates::tests::apply_smoke -- --ignored --nocapture`
    /// (discover() кэшируется на процесс и смотрит в настоящие XDG-каталоги)
    #[test]
    #[ignore = "manual smoke in temp XDG dirs, run alone"]
    fn apply_smoke() {
        let base = std::env::temp_dir().join("hikari-tpl-smoke");
        let _ = std::fs::remove_dir_all(&base);
        let conf = base.join("config");
        std::env::set_var("XDG_CONFIG_HOME", &conf);
        std::env::set_var("XDG_STATE_HOME", base.join("state"));
        std::env::set_var("HOME", &base);
        let pack = conf.join("hikari/templates/myapp");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(
            pack.join("template.toml"),
            "[catalog.myapp]\nname = \"MyApp\"\ncategory = \"misc\"\n\n\
             [templates.myapp]\ninput_path = \"in.conf\"\n\
             output_path = \"$XDG_CONFIG_HOME/myapp/out.conf\"\n\
             post_hook = \"bash '{{ config_dir }}/apply.sh'\"\n\
             undo_hook = \"bash '{{ config_dir }}/undo.sh'\"\n",
        )
        .unwrap();
        std::fs::write(pack.join("in.conf"), "color={{ colors.primary.default.hex }}\n").unwrap();
        std::fs::write(pack.join("apply.sh"), "echo applied > applied.txt\n").unwrap();
        std::fs::write(pack.join("undo.sh"), "echo undone > undone.txt\n").unwrap();
        let s = scheme();
        apply(&s, &["myapp".to_string()], false);
        let out = conf.join("myapp/out.conf");
        let text = std::fs::read_to_string(&out).expect("rendered output");
        assert_eq!(text, "color=#5150b3\n");
        assert!(pack.join("applied.txt").exists(), "post_hook ran");
        apply(&s, &[], false);
        assert!(!out.exists(), "output removed on disable");
        assert!(pack.join("undone.txt").exists(), "undo_hook ran");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn dark_and_light_tokens_differ() {
        let s = scheme();
        let d = render("{{ colors.background.dark.hex }}", &s, Path::new("/tmp")).unwrap();
        let l = render("{{ colors.background.light.hex }}", &s, Path::new("/tmp")).unwrap();
        assert_ne!(d, l);
        assert_eq!(render("{{ palettes.primary.50.hex }}", &s, Path::new("/tmp")).is_ok(), true);
    }
}
