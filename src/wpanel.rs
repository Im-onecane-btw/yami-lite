// Панель настроек виджета: открывается шестерёнкой, ПКМ или двойным щелчком в режиме
// расстановки. Живёт в поверхности меню (MenuState::widget), но рисуется своей раскладкой:
// плитки стилей, переключатели, образцы цвета, слой; у часов справа — живой предпросмотр.
// Правка применяется сразу (виджет на столе меняется тут же), панель остаётся открытой.

use crate::app::State;
use crate::config::Widget;
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use crate::widgets::{
    clock_fit, color, name_of, sizes_of, ANIMS, CLOCK_STYLES, COLORS, KINDS, SOURCES, STYLES,
};

const PAD: i32 = 12;
const LW: i32 = 400;
const PREVIEW: i32 = 208;

/// строки раскладки: одна и та же для размера и для рисования
enum Row {
    Title,
    Sec(&'static str),
    /// плитки стилей часов, по 3 в ряд
    Tiles,
    /// подпись и варианты кнопками
    Chips(
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    ),
    /// пара переключателей (второй может отсутствовать)
    Toggles(Vec<(&'static str, &'static str, bool)>),
    Colors,
    Layer,
    Actions,
}

fn is_clock(w: &Widget) -> bool {
    matches!(w.kind.as_str(), "clock" | "wallclock")
}

fn rows(w: &Widget, menu: bool) -> Vec<Row> {
    let mut v = if menu { vec![Row::Title] } else { vec![] };
    match w.kind.as_str() {
        "clock" | "wallclock" => {
            v.push(Row::Sec("стиль"));
            v.push(Row::Tiles);
        }
        "graph" => {
            v.push(Row::Sec("данные"));
            v.push(Row::Chips("источник", "source", SOURCES));
            v.push(Row::Sec("вид"));
            v.push(Row::Chips("график", "style", STYLES));
            v.push(Row::Chips("анимация", "anim", ANIMS));
        }
        "net" => {
            v.push(Row::Sec("вид"));
            v.push(Row::Chips("график", "style", STYLES));
            v.push(Row::Chips("анимация", "anim", ANIMS));
        }
        "media" => {
            v.push(Row::Sec("вид"));
            v.push(Row::Chips("эквалайзер", "style", STYLES));
        }
        _ => {}
    }
    let mut show: Vec<(&'static str, &'static str, bool)> = vec![];
    if is_clock(w) {
        show.push((
            if w.style == "arc" {
                "секунды по дуге"
            } else {
                "секунды"
            },
            "seconds",
            w.seconds,
        ));
        show.push(("дата", "date", w.date));
        if w.kind == "wallclock" && crate::widgets::clock_style_of(w) == "digits" {
            show.push(("погода", "weather", w.weather));
        }
    }
    if matches!(w.kind.as_str(), "graph" | "net" | "media") {
        show.push(("подпись", "label", w.label));
    }
    if w.kind != "wallclock" {
        show.push(("подложка", "frame", w.frame));
    }
    v.push(Row::Sec("показывать"));
    for pair in show.chunks(2) {
        v.push(Row::Toggles(pair.to_vec()));
    }
    v.push(Row::Sec("оформление"));
    v.push(Row::Chips("размер", "size", sizes_of(&w.kind)));
    v.push(Row::Colors);
    if is_clock(w) {
        v.push(Row::Sec("слой"));
        v.push(Row::Layer);
        if w.kind == "wallclock" {
            v.push(Row::Toggles(vec![("место выбирать само", "auto", w.auto)]));
        }
    }
    if menu {
        v.push(Row::Actions);
    }
    v
}

fn row_h(r: &Row) -> i32 {
    match r {
        Row::Title => 30,
        Row::Sec(_) => 24,
        Row::Tiles => 2 * 38,
        Row::Chips(..) | Row::Colors | Row::Layer => 30,
        Row::Toggles(_) => 28,
        Row::Actions => 44,
    }
}

/// размер панели (с полем под тень, как у меню)
pub fn size(w: &Widget) -> (i32, i32) {
    let h: i32 = rows(w, true).iter().map(row_h).sum::<i32>() + 2 * PAD;
    let wd = LW + 2 * PAD + if is_clock(w) { PREVIEW + PAD } else { 0 };
    (wd + 4, h + 8)
}

pub fn draw(ui: &mut Ui, st: &State, id: u32, sw: i32, sh: i32) -> Option<R> {
    let t = ui.t;
    let w = st.set.widgets.iter().find(|w| w.id == id)?.clone();
    let fr = R::new(0, 0, sw - 4, sh - 8);
    ui.cv.pxbox(fr, &BoxStyle::new(t.panel, t.red).shadow(4));
    ui.zone(fr, Act::Block, Cur::Default);
    body(ui, &w, PAD, PAD, true);
    // предпросмотр часов: тот же рисунок, вписанный в квадрат
    if is_clock(&w) {
        let px = PAD + LW + PAD;
        let pv = R::new(px, PAD + 30, PREVIEW, PREVIEW);
        ui.cv.fill(pv, t.code_bg);
        ui.cv.ants(pv, t.red, 4, 0);
        let mut pw = w.clone();
        pw.frame = false;
        clock_fit(ui, &pw, pv.inset(6), color(&t, &w.color));
        let hy = pv.bottom() + 10;
        for (i, s) in ["колесо — размер", "уголок — растянуть"].iter().enumerate()
        {
            ui.text_center(
                PX,
                R::new(px, hy + i as i32 * 18, PREVIEW, 18),
                s,
                t.text_faint,
            );
        }
    }
    Some(R::new(0, 0, sw, sh))
}

/// поля панели в точке (x0, y0) шириной LW; menu — с заголовком и кнопками внизу.
/// Возвращает высоту
pub fn body(ui: &mut Ui, w: &Widget, x0: i32, y0: i32, menu: bool) -> i32 {
    let t = ui.t;
    let id = w.id;
    let w = w.clone();
    let mut y = y0;
    let set = |k: &'static str, v: &'static str| Act::WSet(id, k, v);
    for row in rows(&w, menu) {
        let h = row_h(&row);
        match &row {
            Row::Title => {
                let kind = crate::i18n::tr(name_of(KINDS, &w.kind));
                let tw = ui.text_in(PX, R::new(x0, y, LW, 22), kind, t.red);
                if is_clock(&w) {
                    let s = format!(
                        "· {}",
                        crate::i18n::tr(name_of(CLOCK_STYLES, crate::widgets::clock_style_of(&w)))
                    );
                    ui.text_in(PX, R::new(x0 + tw + 8, y, LW, 22), &s, t.text_dim);
                }
                // заголовок — ручка: окно настроек виджета можно утащить от виджета
                ui.zone(R::new(x0, y, LW - 28, 22), Act::MDrag, Cur::Grab);
                ui.button(
                    R::new(x0 + LW - 24, y, 24, 22),
                    "",
                    "close",
                    Tone::Ghost,
                    false,
                    true,
                    set("close", ""),
                );
            }
            Row::Sec(s) => {
                ui.text_in(PX, R::new(x0, y + 4, LW, 18), s, t.text_faint);
                let lw = ui.f.width(PX, crate::i18n::tr(s));
                ui.cv
                    .fill(R::new(x0 + lw + 8, y + 13, LW - lw - 8, 1), t.border);
            }
            Row::Tiles => {
                let cur = crate::widgets::clock_style_of(&w);
                let tw = (LW - 2 * 6) / 3;
                for (i, (k, n)) in CLOCK_STYLES.iter().enumerate() {
                    let r = R::new(
                        x0 + (i as i32 % 3) * (tw + 6),
                        y + (i as i32 / 3) * 38,
                        tw,
                        32,
                    );
                    ui.button(r, n, "", Tone::Plain, *k == cur, true, set("style", k));
                }
            }
            Row::Chips(label, key, list) => {
                ui.text_in(PX, R::new(x0, y + 4, 90, 20), label, t.text);
                let cur: &str = match *key {
                    "source" => &w.source,
                    "style" => &w.style,
                    "anim" => &w.anim,
                    _ => &w.size,
                };
                let ax = x0 + 92;
                let n = list.len() as i32;
                let bw = (LW - 92 - (n - 1) * 4) / n;
                for (i, (k, nm)) in list.iter().enumerate() {
                    let r = R::new(ax + i as i32 * (bw + 4), y + 2, bw, 24);
                    ui.button(r, nm, "", Tone::Plain, *k == cur, true, set(key, k));
                }
            }
            Row::Toggles(list) => {
                for (i, (label, key, on)) in list.iter().enumerate() {
                    let r = R::new(x0 + i as i32 * (LW / 2), y, LW / 2 - 4, 24);
                    ui.toggle(r, label, "", *on, set(key, ""));
                }
            }
            Row::Colors => {
                ui.text_in(PX, R::new(x0, y + 4, 90, 20), "цвет", t.text);
                for (i, (k, n)) in COLORS.iter().enumerate() {
                    let r = R::new(x0 + 92 + i as i32 * 34, y + 3, 28, 22);
                    let on = w.color == *k;
                    let hov = ui.hover(r);
                    ui.cv.fill(r, if on || hov { t.text_hi } else { t.border });
                    ui.cv.fill(r.inset(if on { 3 } else { 1 }), color(&t, k));
                    ui.zone(r, set("color", k), Cur::Pointer);
                    if hov {
                        ui.text_in(
                            PX,
                            R::new(x0 + 92 + 5 * 34 + 4, y + 4, 90, 20),
                            n,
                            t.text_dim,
                        );
                    }
                }
            }
            Row::Layer => {
                let bw = (LW - 4) / 2;
                ui.button(
                    R::new(x0, y + 2, bw, 24),
                    "над обоями",
                    "",
                    Tone::Plain,
                    w.kind == "clock",
                    true,
                    set("layer", "clock"),
                );
                ui.button(
                    R::new(x0 + bw + 4, y + 2, bw, 24),
                    "за объектом",
                    "",
                    Tone::Plain,
                    w.kind == "wallclock",
                    true,
                    set("layer", "wallclock"),
                );
            }
            Row::Actions => {
                let yy = y + 14;
                ui.cv.fill(R::new(x0, y + 6, LW, 1), t.border);
                let bw = (LW - 8) / 3;
                ui.button(
                    R::new(x0, yy, bw, 26),
                    "дублировать",
                    "plus",
                    Tone::Plain,
                    false,
                    true,
                    set("dup", ""),
                );
                ui.button(
                    R::new(x0 + bw + 4, yy, bw, 26),
                    "спрятать",
                    "eye",
                    Tone::Plain,
                    false,
                    true,
                    set("on", ""),
                );
                ui.button(
                    R::new(x0 + 2 * (bw + 4), yy, bw, 26),
                    "удалить",
                    "trash",
                    Tone::Danger,
                    false,
                    true,
                    Act::WDel(id),
                );
            }
        }
        y += h;
    }
    y - y0
}
