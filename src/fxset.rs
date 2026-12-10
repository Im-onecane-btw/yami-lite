// Настройки каждой погоды отдельно (подвкладки «эффектов обоев»): снег, дождь, гроза, листья,
// сакура. У каждой — плотность, скорость, ветер, размер, цвет, прятаться ли за объектом, слой над
// значками или под ними, и что с землёй: у снега сугробы и шапки, у дождя брызги, стекание и лужи,
// у листьев — сколько лежат, у грозы — молнии.
//
// Ключи для ползунков, переключателей и списков — статические строки «вид.поле» (snow.density):
// таблица KEYS собирает их макросом, а set_f32 / toggle / set_str разбирают обратно.

use crate::app::State;
use crate::config::Settings;
use crate::gfx::R;
use crate::ui::{Act, Ui};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Precip {
    /// 0.1–1 от полной плотности
    pub density: f32,
    /// ×0.3–2
    pub speed: f32,
    /// сила ветра ×0–2
    pub wind: f32,
    /// размер частиц ×0.5–2
    pub size: f32,
    /// default (свой у вида) | accent | #rrggbb
    pub color: String,
    /// дальние прячутся за объектом обоев
    pub behind: bool,
    /// над значками стола и виджетами (под окнами); иначе — сразу над обоями
    pub over: bool,
    /// земля: снег — сугробы, дождь — лужи, листья — ложатся внизу и на бар
    pub ground: bool,
    /// на объекте и виджетах: снег — шапки, листья — цепляются
    pub caps: bool,
    /// снег — высота сугробов и шапок ×0.5–2; дождь — глубина луж
    pub height: f32,
    /// дождь: брызги о верх, капли по бокам объекта
    pub splash: bool,
    pub runs: bool,
    /// листья: сколько секунд лежат
    pub lie: f32,
    /// гроза: частота молний ×0.3–3 и яркость 0.2–1
    pub flash_rate: f32,
    pub flash_bright: f32,
}

impl Default for Precip {
    fn default() -> Self {
        Precip {
            density: 0.5,
            speed: 1.0,
            wind: 1.0,
            size: 1.0,
            color: "default".into(),
            behind: true,
            over: false,
            ground: true,
            caps: true,
            height: 1.0,
            splash: true,
            runs: true,
            lie: 30.0,
            flash_rate: 1.0,
            flash_bright: 0.8,
        }
    }
}

impl Precip {
    pub fn rain() -> Precip {
        Precip {
            density: 0.6,
            ..Default::default()
        }
    }
    pub fn storm() -> Precip {
        Precip {
            density: 0.8,
            speed: 1.2,
            wind: 1.4,
            ..Default::default()
        }
    }

    /// значения в допустимых пределах (руками правленый файл)
    pub fn clamp(&mut self) {
        self.density = self.density.clamp(0.1, 1.0);
        self.speed = self.speed.clamp(0.3, 2.0);
        self.wind = self.wind.clamp(0.0, 2.0);
        self.size = self.size.clamp(0.5, 2.0);
        self.height = self.height.clamp(0.5, 2.0);
        self.lie = self.lie.clamp(5.0, 120.0);
        self.flash_rate = self.flash_rate.clamp(0.3, 3.0);
        self.flash_bright = self.flash_bright.clamp(0.2, 1.0);
        let hex = self.color.starts_with('#') && crate::theme::parse_hex(&self.color).is_some();
        if !hex && self.color != "accent" {
            self.color = "default".into();
        }
    }
}

/// ключи одного вида
pub struct Keys {
    pub id: &'static str,
    pub density: &'static str,
    pub speed: &'static str,
    pub wind: &'static str,
    pub size: &'static str,
    pub color: &'static str,
    pub behind: &'static str,
    pub over: &'static str,
    pub ground: &'static str,
    pub caps: &'static str,
    pub height: &'static str,
    pub splash: &'static str,
    pub runs: &'static str,
    pub lie: &'static str,
    pub flash_rate: &'static str,
    pub flash_bright: &'static str,
}

macro_rules! keys {
    ($k:literal) => {
        Keys {
            id: $k,
            density: concat!($k, ".density"),
            speed: concat!($k, ".speed"),
            wind: concat!($k, ".wind"),
            size: concat!($k, ".size"),
            color: concat!($k, ".color"),
            behind: concat!($k, ".behind"),
            over: concat!($k, ".over"),
            ground: concat!($k, ".ground"),
            caps: concat!($k, ".caps"),
            height: concat!($k, ".height"),
            splash: concat!($k, ".splash"),
            runs: concat!($k, ".runs"),
            lie: concat!($k, ".lie"),
            flash_rate: concat!($k, ".flashRate"),
            flash_bright: concat!($k, ".flashBright"),
        }
    };
}

pub const KEYS: [Keys; 5] = [
    keys!("snow"),
    keys!("rain"),
    keys!("storm"),
    keys!("leaves"),
    keys!("sakura"),
];

pub fn keys(id: &str) -> &'static Keys {
    KEYS.iter().find(|k| k.id == id).unwrap_or(&KEYS[0])
}

/// настройки вида по имени (snow | rain | storm | leaves | sakura)
pub fn get<'a>(s: &'a Settings, id: &str) -> &'a Precip {
    match id {
        "rain" => &s.fx_rain,
        "storm" => &s.fx_storm,
        "leaves" => &s.fx_leaves,
        "sakura" => &s.fx_sakura,
        _ => &s.fx_snow,
    }
}

fn get_mut<'a>(s: &'a mut Settings, id: &str) -> Option<&'a mut Precip> {
    Some(match id {
        "snow" => &mut s.fx_snow,
        "rain" => &mut s.fx_rain,
        "storm" => &mut s.fx_storm,
        "leaves" => &mut s.fx_leaves,
        "sakura" => &mut s.fx_sakura,
        _ => return None,
    })
}

/// ползунок: true — ключ наш
pub fn set_f32(s: &mut Settings, key: &str, v: f32) -> bool {
    if crate::atmo::set_f32(s, key, v) {
        return true;
    }
    let Some((id, f)) = key.split_once('.') else {
        return false;
    };
    let Some(p) = get_mut(s, id) else {
        return false;
    };
    let r = |v: f32, k: f32| (v * k).round() / k;
    match f {
        "density" => p.density = r(v, 100.0),
        "speed" => p.speed = r(v, 10.0),
        "wind" => p.wind = r(v, 10.0),
        "size" => p.size = r(v, 10.0),
        "height" => p.height = r(v, 10.0),
        "lie" => p.lie = v.round(),
        "flashRate" => p.flash_rate = r(v, 10.0),
        "flashBright" => p.flash_bright = r(v, 20.0),
        _ => return false,
    }
    true
}

pub fn get_f32(s: &Settings, key: &str) -> Option<f32> {
    if let Some(v) = crate::atmo::get_f32(s, key) {
        return Some(v);
    }
    let (id, f) = key.split_once('.')?;
    let p = get(s, id);
    Some(match f {
        "density" => p.density,
        "speed" => p.speed,
        "wind" => p.wind,
        "size" => p.size,
        "height" => p.height,
        "lie" => p.lie,
        "flashRate" => p.flash_rate,
        "flashBright" => p.flash_bright,
        _ => return None,
    })
}

/// переключатель: true — ключ наш
pub fn toggle(s: &mut Settings, key: &str) -> bool {
    if crate::atmo::toggle(s, key) {
        return true;
    }
    let Some((id, f)) = key.split_once('.') else {
        return false;
    };
    let Some(p) = get_mut(s, id) else {
        return false;
    };
    let b = match f {
        "behind" => &mut p.behind,
        "over" => &mut p.over,
        "ground" => &mut p.ground,
        "caps" => &mut p.caps,
        "splash" => &mut p.splash,
        "runs" => &mut p.runs,
        _ => return false,
    };
    *b = !*b;
    true
}

/// цвета на выбор: свой у вида, акцент, свой hex
pub fn color_opts(id: &str) -> Vec<(String, String)> {
    let own = match id {
        "rain" | "storm" => "свой — серо-голубой",
        "leaves" => "свой — осенние",
        "sakura" => "свой — розовые",
        "fog" => "свой — белёсый",
        _ => "свой — белый",
    };
    vec![
        ("default".into(), crate::i18n::tr(own).into()),
        ("accent".into(), crate::i18n::tr("цвет акцента").into()),
        ("custom".into(), crate::i18n::tr("свой hex…").into()),
    ]
}

/// выбор из списка цвета: «свой hex» оставляет прежний hex (или белый) — дальше его правят в поле
pub fn set_color(s: &mut Settings, key: &str, v: &str) -> bool {
    let Some(id) = key.strip_suffix(".color") else {
        return false;
    };
    let Some(c) = color_mut(s, id) else {
        return false;
    };
    *c = match v {
        "custom" if c.starts_with('#') => c.clone(),
        "custom" => "#ffffff".into(),
        v => v.into(),
    };
    true
}

/// hex из поля — в цвет вида; false — не цвет
pub fn apply_hex(s: &mut Settings, id: &str, text: &str) -> bool {
    let mut h = text.trim().to_string();
    if !h.starts_with('#') {
        h.insert(0, '#');
    }
    let Some(c) = color_mut(s, id) else {
        return false;
    };
    if crate::theme::parse_hex(&h).is_none() {
        return false;
    }
    *c = h.to_lowercase();
    true
}

/// цвет вида: погоды или тумана
pub fn color<'a>(s: &'a Settings, id: &str) -> &'a String {
    crate::atmo::color(s, id).unwrap_or_else(|| &get(s, id).color)
}

fn color_mut<'a>(s: &'a mut Settings, id: &str) -> Option<&'a mut String> {
    if id == "fog" {
        return crate::atmo::color_mut(s, id);
    }
    get_mut(s, id).map(|p| &mut p.color)
}

/// ключ списка цвета вида
fn color_key(id: &str) -> &'static str {
    match id {
        "fog" => "fog.color",
        _ => keys(id).color,
    }
}

/// строка цвета: список и, для своего hex, поле с образцом; возвращает низ
pub fn color_row(ui: &mut Ui, st: &State, b: R, id: &str) -> i32 {
    use crate::settings::opt_btn;
    let half = (b.w - 20) / 2;
    let c = color(&st.set, id);
    let opts = color_opts(id);
    let cur = if c.starts_with('#') {
        "custom"
    } else {
        c.as_str()
    };
    let cname = opts
        .iter()
        .find(|o| o.0 == cur)
        .map(|o| o.1.clone())
        .unwrap_or_default();
    opt_btn(
        ui,
        R::new(b.x, b.y, half, 26),
        "цвет",
        &cname,
        Act::Drop(color_key(id)),
    );
    let mut y = b.y + 34;
    if c.starts_with('#') {
        let focused = st.field_focus == Some("fx_hex");
        if let Some(v) = crate::theme::parse_hex(c) {
            ui.cv
                .fill(R::new(b.x, y + 2, 24, 24), crate::gfx::C(0xff00_0000 | v));
        }
        ui.field(
            R::new(b.x + 34, y, half - 34, 28),
            &st.fx_hex,
            c,
            focused,
            false,
            Act::SField("fx_hex"),
        );
        ui.button(
            R::new(b.x + half + 20, y + 1, 120, 26),
            "применить",
            "check",
            crate::ui::Tone::Plain,
            false,
            true,
            Act::SCycle("fx_hex_apply"),
        );
        y += 38;
    }
    y
}

/// старые общие настройки снега (до подвкладок) — в настройки снега, один раз
pub fn migrate(s: &mut Settings) {
    if s.fx_v >= 1 {
        return;
    }
    let p = &mut s.fx_snow;
    p.density = s.snow_density;
    p.speed = s.snow_speed;
    p.color = if s.snow_color == "accent" {
        "accent".into()
    } else {
        "default".into()
    };
    p.over = s.snow_over;
    p.ground = s.snow_pile;
    p.behind = s.snow_behind;
    p.caps = s.snow_caps_obj;
    for p in [
        &mut s.fx_rain,
        &mut s.fx_storm,
        &mut s.fx_leaves,
        &mut s.fx_sakura,
    ] {
        p.behind = s.snow_behind;
        p.over = s.snow_over;
    }
    s.fx_v = 1;
}

// ── подвкладка погоды ───────────────────────────────────────────────────────

/// названия подвкладок погод
pub fn title(id: &str) -> &'static str {
    match id {
        "rain" => "дождь",
        "storm" => "гроза",
        "leaves" => "листья",
        "sakura" => "сакура",
        _ => "снег",
    }
}

/// подвкладка вида id; возвращает низ
pub fn tab(ui: &mut Ui, st: &State, b: R, id: &'static str) -> i32 {
    use crate::settings::opt_btn;
    let s = &st.set;
    let p = get(s, id);
    let k = keys(id);
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, title(id));
    // идёт ли сейчас (по режиму «что идёт» на «общем»)
    let now = crate::snow::kind(st).map(|(kd, storm)| crate::snow::kind_id(kd, storm)) == Some(id);
    let msg = if now {
        crate::i18n::tr("идёт сейчас").to_string()
    } else {
        crate::tf!(
            "сейчас не идёт — режим выбирается на «общем»",
            "not falling now; the mode is picked on «general»"
        )
    };
    ui.text_in(
        crate::font::PX,
        R::new(b.x, y, b.w, 18),
        &msg,
        if now { t.text } else { t.text_faint },
    );
    y += 26;
    ui.slider(
        R::new(lx, y, half, 40),
        "плотность",
        (p.density - 0.1) / 0.9,
        &format!("{}%", (p.density * 100.0).round()),
        18,
        Act::SSlider(k.density, 0.1, 1.0, 18),
    );
    ui.slider(
        R::new(rx, y, half, 40),
        "скорость",
        (p.speed - 0.3) / 1.7,
        &format!("×{:.1}", p.speed),
        17,
        Act::SSlider(k.speed, 0.3, 2.0, 17),
    );
    y += 50;
    ui.slider(
        R::new(lx, y, half, 40),
        "ветер",
        p.wind / 2.0,
        &format!("×{:.1}", p.wind),
        20,
        Act::SSlider(k.wind, 0.0, 2.0, 20),
    );
    ui.slider(
        R::new(rx, y, half, 40),
        "размер",
        (p.size - 0.5) / 1.5,
        &format!("×{:.1}", p.size),
        15,
        Act::SSlider(k.size, 0.5, 2.0, 15),
    );
    y += 50;
    if id == "snow" {
        let name = crate::snow::SKINS
            .iter()
            .find(|x| x.0 == s.snow_skin)
            .map(|x| x.1)
            .unwrap_or(crate::snow::SKINS[0].1);
        opt_btn(
            ui,
            R::new(rx, y, half, 26),
            "вид снега",
            crate::i18n::tr(name),
            Act::Drop("snow_skin"),
        );
    }
    y = color_row(ui, st, R::new(b.x, y, b.w, b.h), id);
    y += 8;
    let sub = match id {
        "snow" => "дальний снег — за всем ближе горизонта, средний — за найденным объектом",
        _ => "дальние — за всем ближе горизонта, средние — за найденным объектом",
    };
    let sub = if st.cut.data.is_some() {
        sub
    } else {
        "нужны найденные объекты (на «общем»)"
    };
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "за объектами обоев",
        sub,
        p.behind,
        Act::SBool(k.behind),
    );
    y += 50;
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "над значками стола",
        "поверх значков и виджетов, но под окнами",
        p.over,
        Act::SBool(k.over),
    );
    y += 50;
    y = crate::settings::title(ui, b.x, y + 6, b.w, "земля");
    match id {
        "snow" => {
            ui.toggle(
                R::new(b.x, y, b.w, 40),
                "сугробы",
                "снег копится внизу и на баре; выкл — проходит насквозь",
                p.ground,
                Act::SBool(k.ground),
            );
            y += 50;
            ui.toggle(
                R::new(b.x, y, b.w, 40),
                "шапки",
                "на виджетах и на верхнем контуре объекта обоев",
                p.caps,
                Act::SBool(k.caps),
            );
            y += 50;
            ui.slider(
                R::new(lx, y, half, 40),
                "высота сугробов и шапок",
                (p.height - 0.5) / 1.5,
                &format!("×{:.1}", p.height),
                15,
                Act::SSlider(k.height, 0.5, 2.0, 15),
            );
            y += 40;
        }
        "rain" | "storm" => {
            ui.toggle(
                R::new(lx, y, half, 40),
                "брызги",
                "о верх объекта, виджетов и бара",
                p.splash,
                Act::SBool(k.splash),
            );
            ui.toggle(
                R::new(rx, y, half, 40),
                "капли по бокам",
                "стекают по краю объекта",
                p.runs,
                Act::SBool(k.runs),
            );
            y += 50;
            ui.toggle(
                R::new(b.x, y, b.w, 40),
                "лужи",
                "вода копится внизу и на баре, рябит и высыхает",
                p.ground,
                Act::SBool(k.ground),
            );
            y += 50;
            ui.slider(
                R::new(lx, y, half, 40),
                "глубина луж",
                (p.height - 0.5) / 1.5,
                &format!("×{:.1}", p.height),
                15,
                Act::SSlider(k.height, 0.5, 2.0, 15),
            );
            y += 40;
            if id == "storm" {
                y = crate::settings::title(ui, b.x, y + 16, b.w, "молнии");
                ui.slider(
                    R::new(lx, y, half, 40),
                    "как часто",
                    (p.flash_rate - 0.3) / 2.7,
                    &format!("×{:.1}", p.flash_rate),
                    27,
                    Act::SSlider(k.flash_rate, 0.3, 3.0, 27),
                );
                ui.slider(
                    R::new(rx, y, half, 40),
                    "яркость",
                    (p.flash_bright - 0.2) / 0.8,
                    &format!("{}%", (p.flash_bright * 100.0).round()),
                    16,
                    Act::SSlider(k.flash_bright, 0.2, 1.0, 16),
                );
                y += 40;
            }
        }
        _ => {
            ui.toggle(
                R::new(lx, y, half, 40),
                "ложатся вниз",
                "на низ экрана и бар",
                p.ground,
                Act::SBool(k.ground),
            );
            ui.toggle(
                R::new(rx, y, half, 40),
                "цепляются",
                "за объект обоев и виджеты",
                p.caps,
                Act::SBool(k.caps),
            );
            y += 50;
            ui.slider(
                R::new(lx, y, half, 40),
                "сколько лежат",
                (p.lie - 5.0) / 115.0,
                &crate::tf!("{} с", "{} s", p.lie as i32),
                23,
                Act::SSlider(k.lie, 5.0, 120.0, 23),
            );
            y += 40;
        }
    }
    y
}

#[cfg(test)]
mod tests {
    use crate::config::Settings;

    #[test]
    fn old_snow_settings_move_into_the_snow_tab_once() {
        let old = r#"{"snowDensity":0.8,"snowSpeed":1.5,"snowColor":"accent","snowOver":true,"snowPile":false,"snowBehind":false,"snowCapsObj":false}"#;
        let mut s: Settings = serde_json::from_str(old).unwrap();
        assert_eq!(s.fx_v, 0);
        s.sanitize();
        assert_eq!(s.fx_v, 2);
        let p = &s.fx_snow;
        assert_eq!(
            (
                p.density,
                p.speed,
                p.color.as_str(),
                p.over,
                p.ground,
                p.behind,
                p.caps
            ),
            (0.8, 1.5, "accent", true, false, false, false)
        );
        // и остальным погодам — прежние «за объектами» и слой
        assert!(s.fx_rain.over && !s.fx_rain.behind);
        // уже перенесённое не трогается, старые поля в файл не пишутся
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("snowDensity") && json.contains("\"fxV\":2"));
    }

    #[test]
    fn keys_round_trip() {
        let mut s = Settings::default();
        assert!(super::set_f32(&mut s, super::keys("rain").density, 0.73));
        assert_eq!(super::get_f32(&s, "rain.density"), Some(0.73));
        assert!(super::toggle(&mut s, super::keys("leaves").caps));
        assert!(!s.fx_leaves.caps);
        assert!(super::apply_hex(&mut s, "sakura", "FFAA00"));
        assert_eq!(s.fx_sakura.color, "#ffaa00");
        assert!(!super::set_f32(&mut s, "snow_density", 0.5));
    }
}
