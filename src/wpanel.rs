// Окно настроек виджета: шестерёнка в панели редактора, ПКМ или двойной щелчок по виджету в
// режиме расстановки. Живёт в поверхности меню (MenuState::widget), рисуется своей раскладкой:
// разделы «виджет» и «подложка», строка — подпись слева и управление справа (сегменты,
// переключатель, образцы цвета). У часов сперва вид — цифровые или стрелочные, под ним плитки
// циферблатов этого вида с живыми миниатюрами. Правка применяется сразу, окно остаётся открытым.

use crate::app::State;
use crate::config::Widget;
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use crate::widgets::{
    color, kind_icon, name_of, widget_color, ANIMS, CLOCK_STYLES, COLORS, KINDS,
    PLATE_SHADOWS, PLATE_SHAPES, PLATE_TONES, SOURCES, STYLES,
};

const PAD: i32 = 14;
/// ширина содержимого
const LW: i32 = 420;
/// ширина управления справа от подписи
const CW: i32 = 290;
const ROW: i32 = 34;

/// циферблаты по видам: цифровые и стрелочные (круглые)
pub const DIGITAL: &[&str] = &["digits", "stack", "matrix", "day", "tonal"];
pub const ANALOG: &[&str] = &["analog", "arc", "wave"];
const CLOCK_TYPES: &[(&str, &str)] = &[("digital", "цифровые"), ("analog", "стрелочные")];
const LAYERS: &[(&str, &str)] = &[("clock", "над обоями"), ("wallclock", "за объектом")];

pub fn is_analog(style: &str) -> bool {
    ANALOG.contains(&style)
}

/// строки раскладки: одна и та же для размера и для рисования
enum Row {
    Head,
    Sec(&'static str),
    /// подпись и сегменты; ключ настройки и варианты
    Seg(
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    ),
    /// подпись и переключатель
    Switch(&'static str, &'static str, bool),
    Colors,
    /// плитки циферблатов выбранного вида
    Faces,
    /// громкость сигнала таймера и «прослушать»
    Volume,
    Foot,
}

fn is_clock(w: &Widget) -> bool {
    matches!(w.kind.as_str(), "clock" | "wallclock")
}

fn faces(w: &Widget) -> &'static [&'static str] {
    if is_analog(crate::widgets::clock_style_of(w)) {
        ANALOG
    } else {
        DIGITAL
    }
}

fn rows(w: &Widget, contrast_def: bool) -> Vec<Row> {
    let mut v = vec![Row::Head, Row::Sec("виджет")];
    match w.kind.as_str() {
        "clock" | "wallclock" => {
            v.push(Row::Seg("вид", "clock_type", CLOCK_TYPES));
            v.push(Row::Faces);
            v.push(Row::Switch(
                if crate::widgets::clock_style_of(w) == "arc" {
                    "секунды по дуге"
                } else {
                    "секунды"
                },
                "seconds",
                w.seconds,
            ));
            v.push(Row::Switch("дата", "date", w.date));
            if w.kind == "wallclock" && crate::widgets::clock_style_of(w) == "digits" {
                v.push(Row::Switch("погода", "weather", w.weather));
            }
        }
        "graph" => {
            v.push(Row::Seg("данные", "source", SOURCES));
            v.push(Row::Seg("график", "style", STYLES));
            v.push(Row::Seg("анимация", "anim", ANIMS));
        }
        "net" => {
            v.push(Row::Seg("график", "style", STYLES));
            v.push(Row::Seg("анимация", "anim", ANIMS));
        }
        "media" => {
            v.push(Row::Seg("стиль", "look", crate::widgets::MEDIA_LOOKS));
            match crate::widgets::media_look(w) {
                "eq" => v.push(Row::Seg("эквалайзер", "style", STYLES)),
                "card" => {
                    v.push(Row::Seg("слева", "disc", crate::widgets::DISCS));
                    v.push(Row::Switch("пиксельная обложка", "pixel_art", w.pixel_art));
                    v.push(Row::Seg("прогресс", "progress", crate::widgets::PROGRESS));
                }
                _ => {}
            }
        }
        "timer" => v.push(Row::Volume),
        _ => {}
    }
    if matches!(w.kind.as_str(), "graph" | "net" | "media") {
        v.push(Row::Switch("подпись", "label", w.label));
    }
    v.push(Row::Colors);
    if is_clock(w) {
        v.push(Row::Seg("слой", "layer", LAYERS));
        if w.kind == "wallclock" {
            v.push(Row::Switch("место само", "auto", w.auto));
            v.push(Row::Switch(
                "авто-контраст",
                "contrast",
                w.contrast.unwrap_or(contrast_def),
            ));
        }
    }
    if w.kind != "wallclock" {
        v.push(Row::Sec("подложка"));
        v.push(Row::Switch("подложка", "frame", w.frame));
        if w.frame {
            v.push(Row::Seg("углы", "plate_shape", PLATE_SHAPES));
            v.push(Row::Seg("тон", "plate_tone", PLATE_TONES));
            v.push(Row::Seg("тень", "plate_shadow", PLATE_SHADOWS));
        } else {
            v.push(Row::Switch(
                "авто-контраст",
                "contrast",
                w.contrast.unwrap_or(contrast_def),
            ));
        }
    }
    v.push(Row::Foot);
    v
}

/// кнопок циферблатов в ряд и их высота
const FACE_COLS: i32 = 3;
const FACE_H: i32 = 28;

fn row_h(r: &Row, w: &Widget) -> i32 {
    match r {
        Row::Head => 40,
        Row::Sec(_) => 30,
        Row::Faces => {
            let n = faces(w).len() as i32;
            (n + FACE_COLS - 1) / FACE_COLS * (FACE_H + 6) + 4
        }
        Row::Colors => 96,
        Row::Volume => 48,
        Row::Foot => 50,
        _ => ROW,
    }
}

/// размер окна (с полем под тень, как у меню)
pub fn size(w: &Widget) -> (i32, i32) {
    let h: i32 = rows(w, true).iter().map(|r| row_h(r, w)).sum::<i32>() + PAD;
    (LW + 2 * PAD + 4, h + 8)
}

/// текущее значение настройки по ключу (пустые поля подложки — их значения по умолчанию)
fn cur<'a>(w: &'a Widget, key: &str) -> &'a str {
    let or = |v: &'a str, d: &'static str| if v.is_empty() { d } else { v };
    match key {
        "source" => &w.source,
        "style" => &w.style,
        "anim" => &w.anim,
        "size" => &w.size,
        "layer" => &w.kind,
        "clock_type" => {
            if is_analog(crate::widgets::clock_style_of(w)) {
                "analog"
            } else {
                "digital"
            }
        }
        "look" => crate::widgets::media_look(w),
        "progress" => or(&w.progress, "snake"),
        "disc" => or(&w.disc, "cover"),
        "plate_shape" => or(&w.plate_shape, "square"),
        "plate_tone" => or(&w.plate_tone, "glass"),
        "plate_shadow" => or(&w.plate_shadow, "hard"),
        _ => "",
    }
}

pub fn draw(ui: &mut Ui, st: &State, id: u32, sw: i32, sh: i32) -> Option<R> {
    let t = ui.t;
    let w = st.set.widgets.iter().find(|w| w.id == id)?.clone();
    let fr = R::new(0, 0, sw - 4, sh - 8);
    ui.cv
        .pxbox(fr, &BoxStyle::new(t.panel, t.border).shadow(4));
    ui.zone(fr, Act::Block, Cur::Default);
    let set = |k: &'static str, v: &'static str| Act::WSet(id, k, v);
    let x0 = PAD;
    let cx = x0 + LW - CW;
    let mut y = 0;
    for row in rows(&w, st.set.widget_contrast) {
        let h = row_h(&row, &w);
        match &row {
            Row::Head => {
                // шапка: ≡, значок и имя вида, стиль часов, крестик; снизу — полоса акцента.
                // за шапку окно тащится по экрану, как панель редактора
                let head = R::new(1, 1, fr.w - 2, h - 1);
                let gh = ui.hover(head);
                ui.cv.fill(head, if gh { t.surface_hi } else { t.surface });
                ui.cv.fill(R::new(1, h - 2, fr.w - 2, 2), t.red);
                ui.cv.icon("menu", x0, (h - 12) / 2, 2, if gh { t.text_hi } else { t.text_dim });
                let kx = x0 + 24;
                ui.cv.icon(kind_icon(&w.kind), kx, (h - 16) / 2, 2, t.red);
                let kind = crate::i18n::tr(name_of(KINDS, &w.kind));
                let tw = ui.text_in(PX, R::new(kx + 24, 0, LW - 48, h - 2), kind, t.text_hi);
                if is_clock(&w) {
                    let s = format!(
                        "· {}",
                        crate::i18n::tr(name_of(CLOCK_STYLES, crate::widgets::clock_style_of(&w)))
                    );
                    ui.text_in(PX, R::new(kx + 24 + tw + 8, 0, LW - 80 - tw, h - 2), &s, t.text_dim);
                }
                ui.zone(head, Act::EditBarDrag, Cur::Grab);
                ui.button(
                    R::new(x0 + LW - 26, (h - 24) / 2 - 1, 26, 24),
                    "",
                    "close",
                    Tone::Ghost,
                    false,
                    true,
                    set("close", ""),
                );
            }
            Row::Sec(s) => {
                ui.cv.fill(R::new(x0, y + 15, 4, 4), t.red);
                ui.text_in(PX, R::new(x0 + 10, y + 7, LW, 20), s, t.red);
            }
            Row::Seg(label, key, list) => {
                ui.text_in(PX, R::new(x0, y, cx - x0 - 8, h), label, t.text);
                seg(ui, &w, R::new(cx, y + 4, CW, h - 8), key, list, id);
            }
            Row::Switch(label, key, on) => {
                ui.text_in(PX, R::new(x0, y, cx - x0 - 8, h), label, t.text);
                switch(ui, R::new(x0 + LW - 40, y + 7, 40, 20), *on, set(key, ""));
            }
            Row::Colors => {
                ui.text_in(PX, R::new(x0, y, cx - x0 - 8, 32), "цвет", t.text);
                // 2 ряда по 6 готовых цветов
                let cols = 6;
                let gap = 6;
                let bw = (CW - (cols - 1) * gap) / cols;
                for (i, (k, _)) in COLORS.iter().enumerate() {
                    let col = i as i32 % cols;
                    let row_i = i as i32 / cols;
                    let r = R::new(cx + col * (bw + gap), y + 6 + row_i * 27, bw, 22);
                    let on = w.color == *k;
                    let hov = ui.hover(r);
                    ui.cv.fill(
                        r,
                        if on {
                            t.text_hi
                        } else if hov {
                            t.text_dim
                        } else {
                            t.border
                        },
                    );
                    ui.cv.fill(r.inset(if on { 3 } else { 1 }), color(&t, k));
                    ui.zone(r, set("color", k), Cur::Pointer);
                }
                // нижний ряд: кнопка «из обоев» и поле своего #hex
                let ry = y + 62;
                let wall_r = R::new(cx, ry, 122, 26);
                let wall_on = w.color == "wall";
                let wall_hov = ui.hover(wall_r);
                ui.cv.pxbox(
                    wall_r,
                    &BoxStyle::new(
                        if wall_on {
                            t.red
                        } else if wall_hov {
                            t.surface_hi
                        } else {
                            t.code_bg
                        },
                        if wall_on {
                            t.red
                        } else if wall_hov {
                            t.text_dim
                        } else {
                            t.border
                        },
                    ),
                );
                let tint = st.widget_tint.get(&id).copied().unwrap_or(t.red);
                let sw_r = R::new(wall_r.x + 6, ry + 6, 14, 14);
                ui.cv.fill(sw_r, if wall_on { t.on_accent } else { t.border });
                ui.cv.fill(sw_r.inset(1), tint);
                ui.text_in(
                    PX,
                    R::new(sw_r.right() + 6, ry, wall_r.w - 28, 26),
                    "из обоев",
                    if wall_on { t.on_accent } else { t.text },
                );
                ui.zone(wall_r, set("color", "wall"), Cur::Pointer);

                // образец, поле ввода #hex и кнопка применения
                let hx = wall_r.right() + 8;
                let box_r = R::new(hx, ry + 1, 24, 24);
                let hex_on = w.color.starts_with('#');
                let preview = crate::theme::parse_hex(&st.w_hex.text)
                    .map(|rgb| crate::gfx::C(0xff00_0000 | rgb))
                    .unwrap_or_else(|| widget_color(&t, st, &w));
                ui.cv.fill(box_r, if hex_on { t.text_hi } else { t.border });
                ui.cv.fill(box_r.inset(if hex_on { 2 } else { 1 }), preview);
                let fx = box_r.right() + 6;
                let fw = cx + CW - fx - 30;
                let focused = st.field_focus == Some("w_hex");
                ui.field(
                    R::new(fx, ry, fw, 26),
                    &st.w_hex,
                    "#hex",
                    focused,
                    false,
                    Act::WSet(id, "hex_focus", ""),
                );
                let hex_valid = crate::theme::parse_hex(&st.w_hex.text).is_some()
                    || crate::theme::parse_hex(&format!("#{}", st.w_hex.text.trim())).is_some();
                ui.button(
                    R::new(cx + CW - 26, ry, 26, 26),
                    "",
                    "check",
                    if hex_valid { Tone::Primary } else { Tone::Plain },
                    false,
                    true,
                    Act::WSet(id, "hex_apply", ""),
                );
            }
            Row::Faces => {
                // циферблаты вида — кнопками с названиями, по FACE_COLS в ряд
                let list = faces(&w);
                let tw = (LW - (FACE_COLS - 1) * 6) / FACE_COLS;
                let style = crate::widgets::clock_style_of(&w);
                for (i, k) in list.iter().enumerate() {
                    let r = R::new(
                        x0 + (i as i32 % FACE_COLS) * (tw + 6),
                        y + 2 + (i as i32 / FACE_COLS) * (FACE_H + 6),
                        tw,
                        FACE_H,
                    );
                    let on = *k == style;
                    let hov = ui.hover(r);
                    ui.cv.pxbox(
                        r,
                        &BoxStyle::new(
                            if on {
                                t.red
                            } else if hov {
                                t.surface_hi
                            } else {
                                t.code_bg
                            },
                            if on {
                                t.red
                            } else if hov {
                                t.text_dim
                            } else {
                                t.border
                            },
                        ),
                    );
                    ui.text_center(
                        PX,
                        r,
                        name_of(CLOCK_STYLES, k),
                        if on { t.on_accent } else { t.text },
                    );
                    ui.zone(r, set("style", k), Cur::Pointer);
                }
            }
            Row::Volume => {
                let v = format!("{:.0}%", w.volume * 100.0);
                ui.slider(
                    R::new(x0, y + 2, LW - 120, 40),
                    "громкость сигнала",
                    w.volume,
                    &v,
                    20,
                    Act::TimerVol(id),
                );
                ui.button(
                    R::new(x0 + LW - 110, y + 14, 110, 26),
                    "прослушать",
                    "play",
                    Tone::Plain,
                    false,
                    true,
                    Act::TimerTest(id),
                );
            }
            Row::Foot => {
                ui.cv.fill(R::new(x0, y + 8, LW, 1), t.border);
                let by = y + 18;
                ui.button(
                    R::new(x0, by, 110, 26),
                    "сбросить",
                    "reboot",
                    Tone::Ghost,
                    false,
                    true,
                    set("reset", ""),
                );
                let mut bx = x0 + LW;
                for (icon, act, tone) in [
                    ("trash", Act::WDel(id), Tone::Danger),
                    (if w.on { "eye" } else { "eye_off" }, set("on", ""), Tone::Plain),
                    ("copy", set("dup", ""), Tone::Plain),
                ] {
                    bx -= 28;
                    ui.button(R::new(bx, by, 28, 26), "", icon, tone, false, true, act);
                    bx -= 4;
                }
            }
        }
        y += h;
    }
    Some(R::new(0, 0, sw, sh))
}

/// сегменты в одну полосу; не влезают подписи — листалка «‹ значение ›»
fn seg(
    ui: &mut Ui,
    w: &Widget,
    r: R,
    key: &'static str,
    list: &'static [(&'static str, &'static str)],
    id: u32,
) {
    let t = ui.t;
    let now = cur(w, key);
    let n = list.len() as i32;
    let sw = r.w / n.max(1);
    let fits = list
        .iter()
        .all(|(_, nm)| ui.f.width(PX, crate::i18n::tr(nm)) + 12 <= sw);
    ui.cv.pxbox(r, &BoxStyle::new(t.code_bg, t.border));
    if fits {
        for (i, (k, nm)) in list.iter().enumerate() {
            let i = i as i32;
            let s = R::new(
                r.x + i * sw,
                r.y,
                if i == n - 1 { r.w - i * sw } else { sw },
                r.h,
            );
            let on = *k == now;
            let hov = ui.hover(s);
            if on {
                ui.cv.fill(s.inset(2), t.red);
            } else if hov {
                ui.cv.fill(s.inset(2), t.surface_hi);
            }
            ui.text_center(PX, s, nm, if on { t.on_accent } else { t.text });
            ui.zone(s, Act::WSet(id, key, k), Cur::Pointer);
        }
        return;
    }
    // листалка: стрелки по краям, значение посередине
    let i = list.iter().position(|(k, _)| *k == now).unwrap_or(0);
    let prev = list[(i + list.len() - 1) % list.len()].0;
    let next = list[(i + 1) % list.len()].0;
    let l = R::new(r.x, r.y, 26, r.h);
    let rr = R::new(r.right() - 26, r.y, 26, r.h);
    for (b, icon, v) in [(l, "left", prev), (rr, "right", next)] {
        let hov = ui.hover(b);
        if hov {
            ui.cv.fill(b.inset(2), t.surface_hi);
        }
        ui.cv.icon(
            icon,
            b.x + (b.w - 14) / 2,
            b.y + (b.h - 14) / 2,
            2,
            if hov { t.red } else { t.text_dim },
        );
        ui.zone(b, Act::WSet(id, key, v), Cur::Pointer);
    }
    ui.text_center(
        PX,
        R::new(l.right(), r.y, rr.x - l.right(), r.h),
        list[i].1,
        t.text_hi,
    );
}

/// переключатель: дорожка и пиксельный бегунок
fn switch(ui: &mut Ui, r: R, on: bool, act: Act) {
    let t = ui.t;
    let hov = ui.hover(r);
    ui.cv.pxbox(
        r,
        &BoxStyle::new(
            if on { t.red } else { t.code_bg },
            if on {
                t.red
            } else if hov {
                t.text_dim
            } else {
                t.border
            },
        ),
    );
    let k = r.h - 8;
    let kx = if on { r.right() - 4 - k } else { r.x + 4 };
    ui.cv.fill(
        R::new(kx, r.y + 4, k, k),
        if on { t.on_accent } else { t.text_dim },
    );
    ui.zone(r, act, Cur::Pointer);
}
