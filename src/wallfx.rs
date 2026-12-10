// Вкладка «эффекты обоев»: всё, что оживляет картинку на столе. Сверху — подвкладки: «общее»
// (что идёт, объекты на обоях, часы, ореол) и по одной на каждую погоду (fxset.rs).

use crate::app::State;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};

/// подвкладки: ключ кнопки, имя, подпись
pub const TABS: &[(&str, &str, &str)] = &[
    ("fxtab_general", "general", "общее"),
    ("fxtab_snow", "snow", "снег"),
    ("fxtab_rain", "rain", "дождь"),
    ("fxtab_storm", "storm", "гроза"),
    ("fxtab_leaves", "leaves", "листья"),
    ("fxtab_sakura", "sakura", "сакура"),
    ("fxtab_fog", "fog", "туман"),
    ("fxtab_light", "light", "свет"),
];

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    // ряд подвкладок: поровну по ширине, открытая — акцентом
    let n = TABS.len() as i32;
    let gap = 6;
    let bw = (b.w - gap * (n - 1)) / n;
    for (i, (act, id, name)) in TABS.iter().enumerate() {
        let on = st.fx_tab == *id;
        let r = R::new(b.x + i as i32 * (bw + gap), b.y, bw, 26);
        ui.button(
            r,
            name,
            "",
            if on { Tone::Primary } else { Tone::Plain },
            false,
            true,
            Act::SCycle(act),
        );
    }
    let b = R::new(b.x, b.y + 46, b.w, b.h);
    match st.fx_tab {
        "general" => general(ui, st, b),
        "fog" => {
            crate::atmo::tab(ui, st, b, "fog");
        }
        "light" => {
            crate::atmo::tab(ui, st, b, "light");
        }
        id => {
            if let Some((_, id, _)) = TABS.iter().find(|t| t.1 == id) {
                crate::fxset::tab(ui, st, b, id);
            }
        }
    }
}

fn general(ui: &mut Ui, st: &State, b: R) {
    let y = mode(ui, st, b) + 46;
    let y = crate::cutout::tab(ui, st, R::new(b.x, y, b.w, b.h)) + 46;
    // часы за объектом — теперь виджет
    let msg = if crate::wallclock::on(st) {
        "часы за объектом — виджет: настройки во вкладке «виджеты»"
    } else {
        "часы за объектом — виджет: добавь во вкладке «виджеты»"
    };
    ui.text_in(
        crate::font::PX,
        R::new(b.x, y, b.w, 18),
        msg,
        ui.t.text_faint,
    );
    let y = y + 18 + 46;
    crate::halo::tab(ui, st, R::new(b.x, y, b.w, b.h));
}

/// что идёт и сколько кадров; возвращает низ
fn mode(ui: &mut Ui, st: &State, b: R) -> i32 {
    use crate::settings::opt_btn;
    use crate::snow::{kind, Kind, FPS, MODES};
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let name = |l: &[(&'static str, &'static str)], v: &str| {
        l.iter().find(|x| x.0 == v).map(|x| x.1).unwrap_or(l[0].1)
    };
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "осадки");
    opt_btn(
        ui,
        R::new(lx, y, half, 26),
        "что идёт",
        name(MODES, &s.snow_mode),
        Act::Drop("snow_mode"),
    );
    opt_btn(
        ui,
        R::new(rx, y, half, 26),
        "кадров в секунду",
        name(FPS, &s.snow_fps.to_string()),
        Act::Drop("snow_fps"),
    );
    y += 34;
    // по сезону и по погоде: что выпало сейчас
    if matches!(s.snow_mode.as_str(), "season" | "weather") {
        let now = match kind(st) {
            Some((Kind::Rain, true)) => crate::i18n::tr("гроза").to_string(),
            Some((k, _)) => crate::i18n::tr(k.name()).to_string(),
            None if s.snow_mode == "weather" && st.weather.at == 0 => {
                crate::i18n::tr("погода ещё не пришла").to_string()
            }
            None => crate::i18n::tr("ничего").to_string(),
        };
        ui.text_in(
            crate::font::PX,
            R::new(b.x, y, b.w, 18),
            &format!("{}: {now}", crate::i18n::tr("сейчас")),
            ui.t.text_faint,
        );
        y += 24;
    }
    ui.text_in(
        crate::font::PX,
        R::new(b.x, y, b.w, 18),
        &crate::i18n::tr("у каждой погоды свои настройки — на её подвкладке"),
        ui.t.text_faint,
    );
    y + 18
}
