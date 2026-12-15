// Виджеты рабочего стола: свой слой bottom (над обоями, под окнами). Каждый — со своими
// настройками (вид графика, анимация, размер, цвет, подложка…): ПКМ по виджету или
// настройки → виджеты. В режиме расстановки таскаются мышью по сетке 8 px.

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY_FULL, RU_MON, RU_MON_NOM};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::menu::{MAct, MItem, MenuState};
use crate::theme::{Theme, WHITE};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

pub const KINDS: &[(&str, &str)] = &[
    ("clock", "часы"),
    ("graph", "график"),
    ("net", "сеть"),
    ("media", "музыка"),
    ("vinyl", "пластинка"),
    ("plugin", "плагин"),
    ("cal", "календарь"),
    ("timer", "таймер"),
    ("notes", "заметки"),
    ("wallclock", "часы"),
];
pub const SOURCES: &[(&str, &str)] = &[
    ("cpu", "процессор"),
    ("ram", "память"),
    ("temp", "температура"),
    ("gpu", "видеокарта"),
];
pub const STYLES: &[(&str, &str)] = &[
    ("bars", "столбики"),
    ("line", "линия"),
    ("blocks", "клетки"),
    ("wave", "волна"),
    ("dots", "точки"),
];
pub const ANIMS: &[(&str, &str)] = &[
    ("scroll", "бегущий"),
    ("rise", "рост"),
    ("flicker", "мерцание"),
    ("none", "без анимации"),
];
pub const SIZES: &[(&str, &str)] = &[("s", "маленький"), ("m", "средний"), ("l", "большой")];
/// у виджета музыки есть ещё квадратный: шириной с календарь и средние часы
pub const MEDIA_SIZES: &[(&str, &str)] = &[
    ("s", "маленький"),
    ("m", "средний"),
    ("l", "большой"),
    ("sq", "квадратный"),
];

/// размеры, что есть у виджета этого вида
pub fn sizes_of(kind: &str) -> &'static [(&'static str, &'static str)] {
    if kind == "media" {
        MEDIA_SIZES
    } else if kind == "wallclock" {
        crate::wallclock::SIZES
    } else {
        SIZES
    }
}
pub const COLORS: &[(&str, &str)] = &[
    ("accent", "акцент"),
    ("bright", "яркий"),
    ("ok", "зелёный"),
    ("warn", "жёлтый"),
    ("text", "белый"),
];

pub fn name_of(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or("?")
}

pub fn color(t: &Theme, c: &str) -> C {
    match c {
        "bright" => t.ember,
        "ok" => t.ok,
        "warn" => t.warn,
        "text" => t.text,
        _ => t.red,
    }
}

/// чернила строки: сдвиг от верха строки до первого закрашенного ряда, высота, сдвиг слева и
/// ширина закрашенного (без пустого хвоста последней буквы)
fn ink(f: &mut crate::font::Fonts, face: crate::font::Face, s: &str) -> (i32, i32, i32, i32) {
    let asc = f.ascent(face);
    let (mut top, mut bot, mut left, mut right, mut pen) =
        (i32::MAX, i32::MIN, i32::MAX, i32::MIN, 0);
    for ch in s.chars() {
        if let Some(g) = f.glyph(face, ch) {
            if g.w > 0 && g.h > 0 {
                top = top.min(asc + g.top);
                bot = bot.max(asc + g.top + g.h);
                left = left.min(pen + g.left);
                right = right.max(pen + g.left + g.w);
            }
        }
        pen += f.advance(face, ch);
    }
    if top == i32::MAX {
        return (0, f.line(face), 0, pen);
    }
    (top, bot - top, left, right - left)
}

const GAP: i32 = 10;

/// стили часов (поле style): «цифры» — исходный вид, остальные рисует clock_styled
pub const CLOCK_STYLES: &[(&str, &str)] = &[
    ("digits", "цифры"),
    ("stack", "стопка"),
    ("arc", "дуга"),
    ("matrix", "матрица"),
    ("day", "полоса дня"),
    ("wave", "волнистый"),
];

pub fn clock_style_of(w: &Widget) -> &str {
    clock_style(w)
}

fn clock_style(w: &Widget) -> &str {
    let s = w.style.as_str();
    if CLOCK_STYLES.iter().any(|x| x.0 == s) {
        s
    } else {
        "digits"
    }
}

fn size_k(w: &Widget) -> usize {
    match w.size.as_str() {
        "s" => 0,
        "l" => 2,
        _ => 1,
    }
}

/// точечный шрифт 3×5: цифры и двоеточие
const DOTS: [&str; 11] = [
    "111101101101111",
    "010110010010111",
    "111001111100111",
    "111001111001111",
    "101101111001001",
    "111100111001111",
    "111100111101111",
    "111001001001001",
    "111101111101111",
    "111101111001111",
    "000010000010000",
];
const MX_CELL: [i32; 3] = [8, 12, 16];
const ARC_D: [i32; 3] = [120, 160, 220];
const WAVE_D: [i32; 3] = [130, 170, 230];
/// матрица с секундами: 17 клеток «чч:мм», клетка зазора и «сс» клетками вдвое мельче (7 полуклеток)
const MX_COLS_SEC: i32 = 22;

fn date_line() -> String {
    let tm = local_now();
    crate::tf!(
        "{}, {} {}",
        "{}, {} {}",
        crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]),
        tm.day,
        crate::i18n::tr(RU_MON[(tm.mon - 1) as usize])
    )
}

/// размер часов по умолчанию (s | m | l), без поля под тень +4; растянутые — свой w×h
pub fn clock_size(w: &Widget, f: &mut crate::font::Fonts) -> (i32, i32) {
    if w.w > 0 && w.h > 0 {
        return (w.w.max(CLOCK_MIN.0), w.h.max(CLOCK_MIN.1));
    }
    let k = size_k(w);
    let pad = if w.frame { 16 } else { 4 };
    let date_h = if w.date { GAP + 16 } else { 0 };
    let dw = if w.date {
        ink(f, PX, &date_line()).3
    } else {
        0
    };
    match clock_style(w) {
        "stack" => {
            let i = ink(f, font::px([64, 96, 128][k]), "00");
            let sec = if w.seconds {
                ink(f, font::px([32, 48, 64][k]), "00").1 + GAP
            } else {
                0
            };
            (
                i.3.max(dw) + 2 * pad,
                2 * i.1 + GAP + sec + date_h + 2 * pad,
            )
        }
        "arc" => (ARC_D[k] + 2 * pad, ARC_D[k] + 2 * pad),
        "wave" => (WAVE_D[k] + 2 * pad, WAVE_D[k] + 2 * pad),
        "matrix" => {
            let c = MX_CELL[k];
            let cols = if w.seconds { MX_COLS_SEC } else { 17 };
            (
                (cols * c - 2).max(dw) + 2 * pad,
                5 * c - 2 + date_h + 2 * pad,
            )
        }
        "day" => {
            let i = ink(
                f,
                font::px([32, 48, 64][k]),
                if w.seconds { "00:00:00" } else { "00:00" },
            );
            (
                [180, 240, 320][k].max(i.3) + 2 * pad,
                i.1 + GAP + 8 + 6 + 16 + date_h + 2 * pad,
            )
        }
        _ => {
            let i = ink(f, font::px([48, 64, 96][k]), "00:00");
            let sec = if w.seconds { GAP + 4 } else { 0 };
            (i.3.max(dw) + 2 * pad, i.1 + sec + date_h + 2 * pad)
        }
    }
}

/// меньше не сжимается: цифры ещё читаются
pub const CLOCK_MIN: (i32, i32) = (96, 56);

/// самый крупный пиксельный кегль (шаг 8 px), при котором s влезает в maxw×maxh
fn fit_face(f: &mut crate::font::Fonts, s: &str, maxw: i32, maxh: i32) -> crate::font::Face {
    let i = ink(f, font::px(16), s);
    let k = (maxw as f32 / i.3.max(1) as f32).min(maxh as f32 / i.1.max(1) as f32);
    let n = ((k * 16.0) as i32 / 8 * 8).clamp(16, 640);
    font::px(n as u16)
}

fn ink_center(ui: &mut Ui, face: crate::font::Face, cx: i32, y: i32, s: &str, c: C) -> i32 {
    let i = ink(ui.f, face, s);
    ui.text(face, cx - i.3 / 2 - i.2, y - i.0, s, c);
    i.1
}

/// часы любого стиля, вписанные в рамку r (свои поля внутри): растягиваются как угодно —
/// всё содержимое по центру, кегль и клетки — самые крупные, что влезают
pub fn clock_fit(ui: &mut Ui, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let tm = local_now();
    let pad = if w.frame { 16 } else { 4 };
    let inner = R::new(r.x + pad, r.y + pad, r.w - 2 * pad, r.h - 2 * pad);
    let (hh, mm) = (format!("{:02}", tm.hour), format!("{:02}", tm.min));
    let hm = format!("{}:{}", hh, mm);
    let blink = w.seconds && tm.sec % 2 == 1;
    let date = w.date.then(date_line);
    let date_h = if date.is_some() { GAP + 12 } else { 0 };
    let style = clock_style(w);
    // блок часов (без даты): высота считается заранее — всё вместе ставится по середине
    let avail_h = inner.h - date_h;
    let cx = inner.x + inner.w / 2;
    let draw_date = |ui: &mut Ui, top: i32| {
        if let Some(d) = &date {
            ink_center(ui, PX, cx, top + GAP, d, t.text_dim);
        }
    };
    match style {
        "stack" => {
            // секунды — третьей строкой вдвое мельче, цветом акцента
            let parts = if w.seconds { 5 } else { 4 };
            let face = fit_face(
                ui.f,
                "00",
                inner.w,
                (avail_h - GAP * (parts - 3)) * 2 / parts,
            );
            let h1 = ink(ui.f, face, "00").1;
            let sface = font::px((face.px / 2 / 8 * 8).max(16));
            let sh = if w.seconds {
                ink(ui.f, sface, "00").1 + GAP
            } else {
                0
            };
            let y = inner.y + (avail_h - (2 * h1 + GAP + sh)) / 2;
            ink_center(ui, face, cx, y, &hh, t.text);
            ink_center(ui, face, cx, y + h1 + GAP, &mm, c);
            if w.seconds {
                ink_center(
                    ui,
                    sface,
                    cx,
                    y + 2 * h1 + 2 * GAP,
                    &format!("{:02}", tm.sec),
                    t.text_dim,
                );
            }
            draw_date(ui, y + 2 * h1 + GAP + sh);
        }
        "matrix" => {
            // секунды — числом из точек вдвое мельче справа внизу, двоеточие не мигает
            let cols = if w.seconds { MX_COLS_SEC } else { 17 };
            let cell = (inner.w / cols).min(avail_h / 5).max(4);
            let dot = (cell - cell / 4).max(2);
            let (bw, bh) = (cols * cell - (cell - dot), 5 * cell - (cell - dot));
            let (mut x, y) = (inner.x + (inner.w - bw) / 2, inner.y + (avail_h - bh) / 2);
            let blink = false;
            if w.seconds {
                let sc = cell / 2;
                let sd = (sc - sc / 4).max(2);
                let mut sx = x + 18 * cell;
                let sy = y + bh - (5 * sc - (sc - sd));
                for ch in format!("{:02}", tm.sec).chars() {
                    let g = DOTS[ch.to_digit(10).unwrap_or(0) as usize];
                    for row in 0..5 {
                        for col in 0..3 {
                            let on = g.as_bytes()[row * 3 + col] == b'1';
                            ui.cv.fill(
                                R::new(sx + col as i32 * sc, sy + row as i32 * sc, sd, sd),
                                if on { c } else { t.border.fade(0.45) },
                            );
                        }
                    }
                    sx += 4 * sc;
                }
            }
            for ch in hm.chars() {
                let colon = ch == ':';
                let g = DOTS[if colon {
                    10
                } else {
                    ch.to_digit(10).unwrap_or(0) as usize
                }];
                for row in 0..5 {
                    for col in 0..3 {
                        if colon && col != 1 {
                            continue;
                        }
                        let on = g.as_bytes()[row * 3 + col] == b'1';
                        let px = x + if colon { 0 } else { col as i32 * cell };
                        let cc = if !on {
                            t.border.fade(0.45)
                        } else if colon {
                            if blink {
                                t.dim
                            } else {
                                c
                            }
                        } else {
                            t.text
                        };
                        let d = R::new(px, y + row as i32 * cell, dot, dot);
                        // «круглая» точка: срезанные уголки
                        let cut = (dot / 5).max(1);
                        ui.cv.fill(R::new(d.x + cut, d.y, d.w - 2 * cut, d.h), cc);
                        ui.cv.fill(R::new(d.x, d.y + cut, d.w, d.h - 2 * cut), cc);
                    }
                }
                x += if colon { cell * 2 } else { cell * 4 };
            }
            draw_date(ui, y + bh);
        }
        "arc" | "wave" => {
            let d = inner.w.min(inner.h);
            let (ccx, ccy) = (cx, inner.y + inner.h / 2);
            if style == "arc" {
                let rad = d as f32 / 2.0 - 4.0;
                // 60 клеток по дуге 270° (снизу открыта): секунды или минуты часа
                let frac = if w.seconds {
                    tm.sec as f32 / 60.0
                } else {
                    tm.min as f32 / 60.0
                };
                let sz = (d / 40).clamp(2, 8);
                for i in 0..60 {
                    let a = (135.0 + 270.0 * i as f32 / 59.0).to_radians();
                    let (x, y) = (ccx as f32 + rad * a.cos(), ccy as f32 + rad * a.sin());
                    let on = (i as f32) < frac * 60.0 + 0.5;
                    ui.cv.fill(
                        R::new(x as i32 - sz / 2, y as i32 - sz / 2, sz, sz),
                        if on { c } else { t.border.fade(0.6) },
                    );
                }
                let face = fit_face(ui.f, &hm, d * 3 / 5, d / 4);
                let th = ink(ui.f, face, &hm).1;
                let ty = ccy - th / 2 - if w.date { 8 } else { 0 };
                ink_center(ui, face, ccx, ty, &hm, t.text);
                if w.date {
                    let sd = format!(
                        "{} {}",
                        tm.day,
                        crate::i18n::tr(RU_MON[(tm.mon - 1) as usize])
                    );
                    ink_center(ui, PX, ccx, ty + th + 8, &sd, t.text_dim);
                }
            } else {
                let base = d as f32 / 2.0 - 6.0;
                let amp = (d as f32 / 40.0).clamp(2.0, 8.0);
                let rr = |a: f32| base + amp * (a * 12.0).cos();
                // заливка под волной: построчно по 2 px
                let mut y = ccy - d / 2;
                while y < ccy + d / 2 {
                    let dy = (y - ccy) as f32;
                    let mut half = 0.0f32;
                    for j in 0..360 {
                        let a = (j as f32).to_radians();
                        let rad = rr(a);
                        if (rad * a.sin() - dy).abs() < 1.5 {
                            half = half.max((rad * a.cos()).abs());
                        }
                    }
                    if half > 0.0 {
                        ui.cv.fill(
                            R::new(ccx - half as i32, y, (half * 2.0) as i32, 2),
                            c.fade(0.12),
                        );
                    }
                    y += 2;
                }
                let dotsz = (d / 80).clamp(2, 4);
                // с секундами линия заполняется от верха по часовой: пройденное — акцентом
                let filled = if w.seconds {
                    tm.sec as f32 / 60.0 * 720.0
                } else {
                    720.0
                };
                for j in 0..720 {
                    let a = (j as f32 / 2.0 - 90.0).to_radians();
                    let rad = rr(a);
                    ui.cv.fill(
                        R::new(
                            (ccx as f32 + rad * a.cos()) as i32 - 1,
                            (ccy as f32 + rad * a.sin()) as i32 - 1,
                            dotsz,
                            dotsz,
                        ),
                        if (j as f32) < filled {
                            c
                        } else {
                            t.border.fade(0.6)
                        },
                    );
                }
                let face = fit_face(ui.f, "00", d / 2, d / 4);
                let h1 = ink(ui.f, face, &hh).1;
                let total = h1 * 2 + 6;
                ink_center(ui, face, ccx, ccy - total / 2, &hh, t.text);
                ink_center(ui, face, ccx, ccy - total / 2 + h1 + 6, &mm, c);
            }
        }
        "day" => {
            // с секундами — «чч:мм:сс», секунды акцентом
            let full = if w.seconds {
                format!("{}:{:02}", hm, tm.sec)
            } else {
                hm.clone()
            };
            let face = fit_face(ui.f, &full, inner.w, avail_h - GAP - 8 - 6 - 16);
            let i = ink(ui.f, face, &full);
            let th = i.1;
            let bh = th + GAP + 8 + 6 + 16;
            let y = inner.y + (avail_h - bh) / 2;
            let x0 = cx - i.3 / 2 - i.2;
            let hw = ui.text(face, x0, y - i.0, &hm, t.text);
            if w.seconds {
                ui.text(face, x0 + hw, y - i.0, &format!(":{:02}", tm.sec), c);
            }
            let by = y + th + GAP;
            let frac = (tm.hour as f32 * 60.0 + tm.min as f32 + tm.sec as f32 / 60.0) / 1440.0;
            let seg = (inner.w / 6).clamp(12, 96);
            ui.cv.gauge(
                R::new(inner.x, by, inner.w, 8),
                seg,
                frac,
                c,
                t.border.fade(0.6),
                2,
            );
            let ly = by + 8 + 6;
            ui.text_in(PX, R::new(inner.x, ly, 40, 16), "00", t.text_faint);
            ui.text_right(PX, R::new(inner.x, ly, inner.w, 16), "24", t.text_faint);
            ui.text_center(
                PX,
                R::new(inner.x, ly, inner.w, 16),
                &crate::tf!("{:.0}% дня", "{:.0}% of day", frac * 100.0),
                t.text_dim,
            );
            draw_date(ui, ly + 16 - GAP + 4);
        }
        _ => {
            // цифры: «чч:мм», под ними — 12 клеток секунд по 5 с
            let sec_h = if w.seconds { GAP + 4 } else { 0 };
            let face = fit_face(ui.f, &hm, inner.w, avail_h - sec_h);
            let i = ink(ui.f, face, &hm);
            let y = inner.y + (avail_h - (i.1 + sec_h)) / 2;
            let mut x = cx - i.3 / 2 - i.2;
            let ty = y - i.0;
            x += ui.text(face, x, ty, &hh, t.text);
            x += ui.text(face, x, ty, ":", if blink { t.dim } else { c });
            ui.text(face, x, ty, &mm, t.text);
            let mut bottom = y + i.1;
            if w.seconds {
                let full = i.3;
                let cw = (full + 2) / 12 - 2;
                let off = cx - i.3 / 2 + (full - (12 * (cw + 2) - 2)) / 2;
                for k in 0..12 {
                    let on = k < (tm.sec / 5) as i32 + 1;
                    ui.cv.fill(
                        R::new(off + k * (cw + 2), bottom + GAP, cw, 4),
                        if on { c } else { t.border.fade(0.7) },
                    );
                }
                bottom += sec_h;
            }
            draw_date(ui, bottom);
        }
    }
}

/// виджет всплывает при появлении на столько px (render.rs): подложка — ниже этого поля
pub const RISE: i32 = 16;

pub fn size_of(w: &Widget, f: &mut crate::font::Fonts) -> (i32, i32) {
    if w.kind == "wallclock" {
        return crate::wallclock::frame_size(w, f);
    }
    if w.kind == "clock" {
        let (a, b) = clock_size(w, f);
        return (a + 4, b + 4);
    }
    if w.kind == "media" && w.size == "sq" {
        return (280 + 4, 280 + 4);
    }
    if w.kind == "vinyl" {
        let (a, b) = crate::vinyl::size(w);
        return (a + 4, b + 4);
    }
    if w.kind == "timer" {
        let (a, b) = crate::timer::size(&w.size);
        return (a + 4, b + 4);
    }
    if w.kind == "notes" {
        let (a, b) = crate::notes::size(&w.size);
        return (a + 4, b + 4);
    }
    let k = match w.size.as_str() {
        "s" => 0,
        "l" => 2,
        _ => 1,
    };
    let (a, b, c) = match w.kind.as_str() {
        "graph" | "net" => ((220, 96), (300, 124), (440, 180)),
        "media" => ((320, 112), (400, 136), (500, 170)),
        "cal" => ((236, 220), (280, 252), (350, 316)),
        "script" | "plugin" => ((220, 96), (300, 130), (400, 170)),
        _ => ((200, 100), (300, 140), (400, 200)),
    };
    let (w, h) = [a, b, c][k];
    (w + 4, h + 4)
}

pub fn set_opt(w: &mut Widget, key: &str, val: &str) {
    match key {
        "source" => w.source = val.into(),
        "style" => w.style = val.into(),
        "anim" => w.anim = val.into(),
        "size" => {
            w.size = val.into();
            // размер из списка — рамка снова по нему, а не растянутая
            w.w = 0;
            w.h = 0;
        }
        "weather" => w.weather = !w.weather,
        // «за объектом»: место само; выключили — остаются, где стоят (wallclock.rs)
        "auto" => {
            w.auto = !w.auto;
            w.x = -1;
            w.y = -1;
        }
        "color" => w.color = val.into(),
        "frame" => w.frame = !w.frame,
        "label" => w.label = !w.label,
        "seconds" => w.seconds = !w.seconds,
        "date" => w.date = !w.date,
        "on" => w.on = !w.on,
        _ => {}
    }
}

/// меню виджета: разделы, варианты кнопками в ряд; меню не закрывается — правка сразу видна
pub fn widget_menu(w: &Widget) -> Vec<MItem> {
    let id = w.id;
    let ch = |key: &'static str,
              list: &[(&'static str, &'static str)],
              cur: &str|
     -> Vec<(String, MAct, bool)> {
        list.iter()
            .map(|(v, n)| {
                (
                    crate::i18n::tr(n).to_string(),
                    MAct::Widget(id, key, v.to_string()),
                    *v == cur,
                )
            })
            .collect()
    };
    let tog = |label: &str, key: &'static str, on: bool| {
        MItem::new(label, "", MAct::Widget(id, key, String::new()))
            .check(on)
            .keep()
    };
    let mut items = vec![];
    match w.kind.as_str() {
        "clock" | "wallclock" => {
            items.push(MItem::head("вид"));
            let cur = clock_style(w);
            let (a, b) = CLOCK_STYLES.split_at(3);
            items.push(MItem::chips("", ch("style", a, cur)));
            items.push(MItem::chips("", ch("style", b, cur)));
        }
        "graph" => {
            items.push(MItem::head("данные"));
            items.push(MItem::chips("источник", ch("source", SOURCES, &w.source)));
            items.push(MItem::head("вид"));
            items.push(MItem::chips("график", ch("style", STYLES, &w.style)));
            items.push(MItem::chips("анимация", ch("anim", ANIMS, &w.anim)));
        }
        "net" => {
            items.push(MItem::head("вид"));
            items.push(MItem::chips("график", ch("style", STYLES, &w.style)));
            items.push(MItem::chips("анимация", ch("anim", ANIMS, &w.anim)));
        }
        "media" => {
            items.push(MItem::head("вид"));
            items.push(MItem::chips("эквалайзер", ch("style", STYLES, &w.style)));
        }
        _ => {}
    }
    let mut show = vec![];
    match w.kind.as_str() {
        "clock" | "wallclock" => {
            show.push(tog(
                if clock_style(w) == "arc" {
                    "секунды по дуге"
                } else {
                    "секунды"
                },
                "seconds",
                w.seconds,
            ));
            show.push(tog("дата", "date", w.date));
            if w.kind == "wallclock" && clock_style(w) == "digits" {
                show.push(tog("погода", "weather", w.weather));
            }
        }
        "graph" | "net" | "media" | "vinyl" => show.push(tog("подпись", "label", w.label)),
        _ => {}
    }
    if !show.is_empty() {
        items.push(MItem::head("показывать"));
        items.extend(show);
    }
    if matches!(w.kind.as_str(), "clock" | "wallclock") {
        items.push(MItem::head("слой"));
        items.push(MItem::chips(
            "",
            vec![
                (
                    crate::i18n::tr("над обоями").to_string(),
                    MAct::Widget(id, "layer", "clock".into()),
                    w.kind == "clock",
                ),
                (
                    crate::i18n::tr("за объектом").to_string(),
                    MAct::Widget(id, "layer", "wallclock".into()),
                    w.kind == "wallclock",
                ),
            ],
        ));
        if w.kind == "wallclock" {
            items.push(tog("место выбирать само", "auto", w.auto));
        }
    }
    items.push(MItem::head("оформление"));
    items.push(MItem::chips(
        "размер",
        ch("size", sizes_of(&w.kind), &w.size),
    ));
    items.push(MItem::chips("цвет", ch("color", COLORS, &w.color)));
    if w.kind != "wallclock" {
        items.push(tog("подложка", "frame", w.frame));
    }
    items.push(MItem::sep());
    items.push(MItem::new(
        "дублировать",
        "plus",
        MAct::Widget(id, "dup", String::new()),
    ));
    items.push(MItem::new(
        "спрятать",
        "eye",
        MAct::Widget(id, "on", String::new()),
    ));
    items.push(MItem::new("убрать совсем", "trash", MAct::WidgetDel(id)).danger());
    items
}

/// следующий размер виджета (колесо над ним в режиме расстановки)
pub fn next_size(w: &Widget, d: i32) -> String {
    let list = sizes_of(&w.kind);
    let i = list.iter().position(|x| x.0 == w.size).unwrap_or(1) as i32;
    let j = (i - d).clamp(0, list.len() as i32 - 1) as usize;
    list[j].0.to_string()
}

// ── графики ─────────────────────────────────────────────────────────────────
/// график по точкам 0..1 (старые слева). phase 0..1 — доля секунды до следующей точки.
#[allow(clippy::too_many_arguments)]
pub fn graph(
    ui: &mut Ui,
    r: R,
    data: &[f32],
    style: &str,
    anim: &str,
    phase: f32,
    c: C,
    mirror_c: Option<(&[f32], C)>,
) {
    let t = ui.t;
    let col = match style {
        "line" | "dots" => 3,
        "blocks" => 6,
        _ => 4,
    };
    let n = (r.w / col) as usize + 2;
    let pts: Vec<f32> = data.iter().rev().take(n).rev().copied().collect();
    // бегущий график: сдвиг на долю столбца, по 2 px
    let shift = if anim == "scroll" {
        ((phase * col as f32 / 2.0).floor() as i32) * 2
    } else {
        0
    };
    // рост: свежая точка вырастает ступенями
    let grow = if anim == "rise" {
        ((phase * 3.0).ceil() / 3.0).min(1.0)
    } else {
        1.0
    };
    let cnt = pts.len();
    let base = r.bottom();
    ui.cv.push_clip(r);
    // сетка: редкие точки
    for gy in (r.y..r.bottom()).step_by(8) {
        for gx in (r.x..r.right()).step_by(8) {
            ui.cv.fill(R::new(gx, gy, 1, 1), t.border.fade(0.5));
        }
    }
    let x_of = |i: usize| r.right() - ((cnt - i) as i32) * col - shift + col;
    let val = |i: usize| -> f32 {
        let v = pts[i].clamp(0.0, 1.0);
        if i + 1 == cnt && grow < 1.0 && i > 0 {
            pts[i - 1] + (v - pts[i - 1]) * grow
        } else {
            v
        }
    };
    let mut prev_y: Option<i32> = None;
    for i in 0..cnt {
        let x = x_of(i);
        let v = val(i);
        let newest = i + 1 == cnt;
        let mut cc = c;
        if anim == "flicker" {
            // CRT: свежий столбец вспыхивает, старые тлеют
            let age = (cnt - i) as f32 / cnt as f32;
            cc = c.lerp(t.bg, age * 0.55);
            if newest && (phase * 6.0) as i32 % 2 == 0 {
                cc = t.ember;
            }
        } else if newest {
            cc = c.lerp(WHITE, 0.25);
        }
        let h = (v * r.h as f32).round() as i32;
        match style {
            "line" => {
                let y = base - h.max(1);
                ui.cv.fill(R::new(x, y - 1, col, 2), cc);
                if let Some(py) = prev_y {
                    let (a, b) = (py.min(y), py.max(y));
                    ui.cv.fill(R::new(x, a - 1, 2, b - a + 2), cc);
                }
                // заливка под линией — шахматкой
                for yy in (y + 2..base).step_by(2) {
                    let off = if (yy / 2) % 2 == 0 { 0 } else { 1 };
                    for xx in (x + off..x + col).step_by(2) {
                        ui.cv.fill(R::new(xx, yy, 1, 1), cc.fade(0.35));
                    }
                }
                prev_y = Some(y);
            }
            "dots" => {
                let y = base - h.max(2);
                ui.cv.fill(R::new(x, y, 2, 2), cc);
            }
            "blocks" => {
                let cells = (h / 5).max(if v > 0.01 { 1 } else { 0 });
                for k in 0..cells {
                    let cy = base - (k + 1) * 5;
                    let top = k + 1 == cells;
                    ui.cv.fill(
                        R::new(x, cy + 1, col - 1, 4),
                        if top {
                            cc.lerp(WHITE, 0.2)
                        } else {
                            cc.fade(0.85)
                        },
                    );
                }
            }
            "wave" => {
                let mid = r.y + r.h / 2;
                let hh = (h / 2).max(1);
                ui.cv
                    .fill(R::new(x, mid - hh, col - 1, hh * 2), cc.fade(0.85));
                ui.cv
                    .fill(R::new(x, mid - hh, col - 1, 1), cc.lerp(WHITE, 0.3));
            }
            _ => {
                if h > 0 {
                    ui.cv.fill(R::new(x, base - h, col - 1, h), cc.fade(0.8));
                    ui.cv
                        .fill(R::new(x, base - h, col - 1, 2.min(h)), cc.lerp(WHITE, 0.3));
                }
            }
        }
    }
    // вторая серия (сеть: отдача) — контуром поверх
    if let Some((d2, c2)) = mirror_c {
        let p2: Vec<f32> = d2.iter().rev().take(n).rev().copied().collect();
        let cnt2 = p2.len();
        let mut py: Option<i32> = None;
        for i in 0..cnt2 {
            let x = r.right() - ((cnt2 - i) as i32) * col - shift + col;
            let y = base - (p2[i].clamp(0.0, 1.0) * r.h as f32).round().max(1.0) as i32;
            ui.cv.fill(R::new(x, y - 1, col, 2), c2);
            if let Some(p) = py {
                let (a, b) = (p.min(y), p.max(y));
                ui.cv.fill(R::new(x, a - 1, 2, b - a + 2), c2);
            }
            py = Some(y);
        }
    }
    ui.cv.pop_clip();
    ui.cv.fill(R::new(r.x, r.bottom(), r.w, 1), t.border);
}

/// эквалайзер: полосы 0..1
pub fn viz(ui: &mut Ui, r: R, bands: &[f32], style: &str, c: C, idle: bool) {
    let t = ui.t;
    let n = bands.len().max(1) as i32;
    let bw = (r.w / n).max(2);
    for i in 0..n {
        let v = if idle {
            0.04
        } else {
            bands.get(i as usize).copied().unwrap_or(0.0)
        };
        let x = r.x + i * bw;
        let h = ((v * r.h as f32).round() as i32).max(2);
        match style {
            "wave" => {
                let mid = r.y + r.h / 2;
                ui.cv.fill(R::new(x, mid - h / 2, bw - 1, h.max(2)), c);
            }
            "dots" => {
                ui.cv.fill(R::new(x, r.bottom() - h, bw - 1, 2), c);
            }
            "blocks" => {
                let cells = (h / 4).max(1);
                for k in 0..cells {
                    let top = k + 1 == cells;
                    ui.cv.fill(
                        R::new(x, r.bottom() - (k + 1) * 4 + 1, bw - 1, 3),
                        if top { t.ember } else { c },
                    );
                }
            }
            "line" => {
                let y = r.bottom() - h;
                ui.cv.fill(R::new(x, y, bw, 2), c);
            }
            _ => {
                ui.cv.fill(R::new(x, r.bottom() - h, bw - 1, h), c);
                ui.cv.fill(R::new(x, r.bottom() - h, bw - 1, 2), t.ember);
            }
        }
    }
}

fn panel(ui: &mut Ui, w: &Widget, r: R) {
    let t = ui.t;
    if w.frame {
        ui.cv
            .pxbox(r, &BoxStyle::new(t.glass_bg(), t.border).shadow(4));
    }
}

/// средняя яркость обоев (0..1) под прямоугольником r монитора ow×oh. Картинка обоев ложится на
/// монитор «как обложка» (wall::cover) — тем же пересчётом; берётся сетка ~48×24 точек
pub fn wall_luma(img: &crate::gfx::Img, ow: i32, oh: i32, r: R) -> Option<f32> {
    if img.w <= 0 || img.h <= 0 || r.w <= 0 || r.h <= 0 {
        return None;
    }
    let k = (ow as f32 / img.w as f32).max(oh as f32 / img.h as f32);
    let (offx, offy) = (
        (ow as f32 - img.w as f32 * k) / 2.0,
        (oh as f32 - img.h as f32 * k) / 2.0,
    );
    let (sx, sy) = ((r.w / 48).max(1), (r.h / 24).max(1));
    let (mut sum, mut n) = (0.0f32, 0u32);
    for y in (r.y..r.bottom()).step_by(sy as usize) {
        for x in (r.x..r.right()).step_by(sx as usize) {
            let ix = (((x as f32 - offx) / k) as i32).clamp(0, img.w - 1);
            let iy = (((y as f32 - offy) / k) as i32).clamp(0, img.h - 1);
            let p = img.px[(iy * img.w + ix) as usize];
            let (rr, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            sum += (0.299 * rr as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
            n += 1;
        }
    }
    (n > 0).then(|| sum / n as f32)
}

/// виджет прямо на обоях: тема под их яркость (светлая — тёмный текст) и тень у букв в
/// противоположный тон. Решает замер App::widget_contrast; с подложкой — тема шелла как есть
pub fn draw(ui: &mut Ui, st: &State, id: u32, sw: i32, sh: i32) {
    let Some(w) = st.set.widgets.iter().find(|x| x.id == id) else {
        return;
    };
    let (saved, bright) = (
        ui.t,
        st.widget_bg
            .get(&id)
            .copied()
            .filter(|_| !w.frame && st.set.widget_contrast),
    );
    if let Some(light) = bright {
        let s = &st.set;
        if light != saved.light {
            ui.t = Theme::new(s.accent_rgb(), s.tint, s.glass_v(), s.lift, s.inner, light)
                .with_accent2(s.accent2_rgb());
        }
        ui.cv.text_shade = Some(if light {
            C(0xffffffff).alpha(0.55)
        } else {
            C(0xff000000).alpha(0.6)
        });
    }
    draw_widget(ui, st, w, sw, sh);
    ui.t = saved;
    ui.cv.text_shade = None;
}

fn draw_widget(ui: &mut Ui, st: &State, w: &Widget, sw: i32, sh: i32) {
    let id = w.id;
    let t = ui.t;
    let r = R::new(0, 0, sw - 4, sh - 4);
    let c = color(&t, &w.color);
    let phase = st.sys_phase();
    match w.kind.as_str() {
        "clock" => {
            panel(ui, w, r);
            clock_fit(ui, w, r, c);
        }
        "graph" => {
            panel(ui, w, r);
            let (ser, full) = st.sys.series(&w.source);
            let data: Vec<f32> = ser.tail(160).iter().map(|v| v / full).collect();
            let (label, val) = match w.source.as_str() {
                "ram" => (
                    "память",
                    crate::tf!(
                        "{:.0}%  {:.1}/{:.0} ГБ",
                        "{:.0}%  {:.1}/{:.0} GB",
                        st.sys.mem * 100.0,
                        st.sys.mem_used,
                        st.sys.mem_total
                    ),
                ),
                "temp" => ("температура", format!("{:.0}°C", st.sys.temp)),
                "gpu" if st.sys.gpu_sleep => ("видеокарта", "сон".into()),
                "gpu" => (
                    "видеокарта",
                    format!("{:.0}°C  {:.0}%", st.sys.gpu_temp, st.sys.gpu_load * 100.0),
                ),
                _ => ("процессор", format!("{:.0}%", st.sys.cpu * 100.0)),
            };
            let pad = if w.frame { 10 } else { 2 };
            let mut gy = pad;
            if w.label {
                ui.cv.icon(
                    match w.source.as_str() {
                        "ram" => "ram",
                        "temp" | "gpu" => "temp",
                        _ => "cpu",
                    },
                    pad,
                    pad + 1,
                    2,
                    c,
                );
                ui.text_in(PX, R::new(pad + 20, pad, r.w / 2, 18), label, t.text_dim);
                ui.text_right(PX, R::new(pad, pad, r.w - 2 * pad, 18), &val, t.text);
                gy += 24;
            }
            graph(
                ui,
                R::new(pad, gy, r.w - 2 * pad, r.h - gy - pad),
                &data,
                &w.style,
                &w.anim,
                phase,
                c,
                None,
            );
            if w.anim != "none" {
                ui.anim = false;
            }
        }
        "net" => {
            panel(ui, w, r);
            let full = st.sys.h_rx.max().max(st.sys.h_tx.max()).max(64.0 * 1024.0);
            let rx: Vec<f32> = st.sys.h_rx.tail(160).iter().map(|v| v / full).collect();
            let tx: Vec<f32> = st.sys.h_tx.tail(160).iter().map(|v| v / full).collect();
            let pad = if w.frame { 10 } else { 2 };
            let mut gy = pad;
            if w.label {
                ui.cv.icon("net", pad, pad + 1, 2, c);
                let s = crate::tf!("↓{}/с", "↓{}/s", crate::sys::rate(st.sys.rx));
                let s2 = crate::tf!("↑{}/с", "↑{}/s", crate::sys::rate(st.sys.tx));
                let w1 = ui.text_in(PX, R::new(pad + 20, pad, 120, 18), &s, c);
                ui.text_in(PX, R::new(pad + 32 + w1, pad, 120, 18), &s2, t.text_dim);
                ui.text_right(
                    PX,
                    R::new(pad, pad, r.w - 2 * pad, 18),
                    &st.sys.iface,
                    t.text_faint,
                );
                gy += 24;
            }
            graph(
                ui,
                R::new(pad, gy, r.w - 2 * pad, r.h - gy - pad),
                &rx,
                &w.style,
                &w.anim,
                phase,
                c,
                Some((&tx, t.text_dim)),
            );
        }
        "media" => {
            panel(ui, w, r);
            if w.size == "sq" {
                media_square(ui, st, R::new(12, 12, r.w - 24, r.h - 24), &w.style, c);
            } else {
                media_card(
                    ui,
                    st,
                    R::new(10, 10, r.w - 20, r.h - 20),
                    &w.style,
                    c,
                    w.label,
                    true,
                );
            }
        }
        "plugin" => {
            panel(ui, w, r);
            crate::plugins::widget(ui, st, &w.source, r, c, w.frame);
        }
        "vinyl" => {
            panel(ui, w, r);
            crate::vinyl::draw(ui, st, w, r, c);
        }
        "cal" => {
            panel(ui, w, r);
            let pad = if w.frame { 12 } else { 2 };
            calendar(
                ui,
                st,
                R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad),
                0,
                c,
                false,
            );
        }
        "timer" => {
            panel(ui, w, r);
            let pad = if w.frame { 12 } else { 4 };
            crate::timer::draw(
                ui,
                st,
                id,
                &w.size,
                R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad),
                c,
            );
        }
        "notes" => {
            panel(ui, w, r);
            let pad = if w.frame { 12 } else { 4 };
            crate::notes::draw(
                ui,
                st,
                id,
                R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad),
                c,
            );
        }
        _ => {}
    }

    // режим расстановки: рамка, весь виджет — ручка; ПКМ — настройки
    if st.editing {
        ui.cv.fill(r, t.red.fade(0.08));
        ui.cv.outline(r, t.red, 2);
        let tag = R::new(r.x + 2, r.y + 2, 120, 22);
        ui.cv.fill(tag, t.red);
        ui.text_in(
            PX,
            R::new(tag.x + 6, tag.y, tag.w, tag.h),
            name_of(KINDS, &w.kind),
            t.on_accent,
        );
        ui.zone(r, Act::WDrag(id), Cur::Grab);
        ui.button(
            R::new(r.right() - 28, r.y + 4, 24, 22),
            "",
            "gear",
            Tone::Primary,
            false,
            true,
            Act::WMenu(id),
        );
        // часы тянутся за уголок: три ступеньки пикселей
        if w.kind == "clock" {
            let g = R::new(r.right() - 22, r.bottom() - 22, 20, 20);
            for i in 0..3 {
                let k = 4 + i * 6;
                ui.cv
                    .fill(R::new(g.right() - k, g.bottom() - 4 - i * 6, k, 4), t.red);
            }
            ui.zone(g, Act::WResize(id), Cur::Resize);
        }
    }
}

/// карточка музыки: обложка, трек, полоса, кнопки, эквалайзер
/// плеер: обложка (show_art; без неё строки начинаются от края), название, исполнитель, кнопки,
/// полоса позиции и под ними эквалайзер стилем style ("off" — без него)
#[allow(clippy::too_many_arguments)]
pub fn media_card(ui: &mut Ui, st: &State, r: R, style: &str, c: C, label: bool, show_art: bool) {
    let t = ui.t;
    let m = &st.media;
    if m.title.is_empty() {
        ui.cv.icon("music", r.x, r.y + 2, 2, t.text_faint);
        ui.text_in(
            PX,
            R::new(r.x + 22, r.y, r.w, 18),
            "тишина — ничего не играет",
            t.text_faint,
        );
        if style != "off" {
            viz(
                ui,
                R::new(r.x, r.bottom() - 24, r.w, 24),
                &[],
                style,
                t.border,
                true,
            );
        }
        return;
    }
    let art = st.art.get(&m.art).cloned().flatten();
    let side = (r.h - 30).clamp(32, 64);
    let mut x = r.x;
    if show_art {
        let a = R::new(r.x, r.y, side, side);
        match &art {
            Some(img) => {
                ui.cv.image_scaled(img, a, 1.0);
                ui.cv.outline(a, t.border, 1);
            }
            None => {
                ui.cv.pxbox(a, &BoxStyle::new(t.surface, t.border));
                ui.cv.icon_in("music", a, 3, t.dim);
            }
        }
        x += side + 10;
    }
    let tw = r.right() - x;
    ui.text_in(PX, R::new(x, r.y, tw, 18), &m.title, t.text);
    if label || !m.artist.is_empty() {
        ui.text_in(
            PX,
            R::new(x, r.y + 20, tw, 18),
            if m.artist.is_empty() {
                &m.player
            } else {
                &m.artist
            },
            t.text_dim,
        );
    }
    // кнопки
    let by = r.y + side - 22;
    ui.button(
        R::new(x, by, 26, 22),
        "",
        "prev",
        Tone::Ghost,
        false,
        true,
        Act::MediaPrev,
    );
    ui.button(
        R::new(x + 30, by, 30, 22),
        "",
        if m.playing() { "pause" } else { "play" },
        Tone::Primary,
        false,
        true,
        Act::MediaPlay,
    );
    ui.button(
        R::new(x + 64, by, 26, 22),
        "",
        "next",
        Tone::Ghost,
        false,
        true,
        Act::MediaNext,
    );
    if m.length > 0.0 && r.right() - x - 100 > 40 {
        seek_bar(
            ui,
            st,
            R::new(x + 100, by, r.right() - x - 100, 22),
            c,
            false,
        );
        if m.playing() {
            ui.anim = false;
        }
    }
    let vy = r.y + side + 6;
    if style != "off" && r.bottom() - vy >= 8 {
        viz(
            ui,
            R::new(r.x, vy, r.w, r.bottom() - vy),
            &st.viz,
            style,
            c,
            st.viz.is_empty() || !m.playing(),
        );
    }
}

/// квадратный виджет музыки: обложка по центру, название и исполнитель, кнопки, перемотка,
/// внизу — эквалайзер
fn media_square(ui: &mut Ui, st: &State, r: R, style: &str, c: C) {
    let t = ui.t;
    let m = &st.media;
    if m.title.is_empty() {
        ui.cv
            .icon_in("music", R::new(r.x, r.y, r.w, r.h - 30), 6, t.text_faint);
        ui.text_center(
            PX,
            R::new(r.x, r.bottom() - 24, r.w, 18),
            "тишина — ничего не играет",
            t.text_faint,
        );
        return;
    }
    let side = 112;
    let a = R::new(r.x + (r.w - side) / 2, r.y, side, side);
    match st.art.get(&m.art).cloned().flatten() {
        Some(img) => {
            ui.cv.image_scaled(&img, a, 1.0);
            ui.cv.outline(a, t.border, 1);
        }
        None => {
            ui.cv.pxbox(a, &BoxStyle::new(t.surface, t.border));
            ui.cv.icon_in("music", a, 4, t.dim);
        }
    }
    let mut y = a.bottom() + 8;
    ui.text_center(PX, R::new(r.x, y, r.w, 18), &m.title, t.text);
    y += 20;
    ui.text_center(
        PX,
        R::new(r.x, y, r.w, 18),
        if m.artist.is_empty() {
            &m.player
        } else {
            &m.artist
        },
        t.text_dim,
    );
    y += 24;
    let bx = r.x + (r.w - 98) / 2;
    ui.button(
        R::new(bx, y, 30, 24),
        "",
        "prev",
        Tone::Ghost,
        false,
        true,
        Act::MediaPrev,
    );
    ui.button(
        R::new(bx + 34, y, 30, 24),
        "",
        if m.playing() { "pause" } else { "play" },
        Tone::Primary,
        false,
        true,
        Act::MediaPlay,
    );
    ui.button(
        R::new(bx + 68, y, 30, 24),
        "",
        "next",
        Tone::Ghost,
        false,
        true,
        Act::MediaNext,
    );
    y += 28;
    if m.length > 0.0 {
        seek_bar(ui, st, R::new(r.x, y, r.w, 16), c, false);
        if m.playing() {
            ui.anim = false;
        }
    }
    y += 20;
    if style != "off" && r.bottom() - y >= 8 {
        viz(
            ui,
            R::new(r.x, y, r.w, r.bottom() - y),
            &st.viz,
            style,
            c,
            st.viz.is_empty() || !m.playing(),
        );
    }
}

/// полоса позиции трека: щёлкнуть или потянуть — перемотка (пока тянут, бегунок там, где
/// курсор); big — толстая, с крупным бегунком (вкладка музыки)
pub fn seek_bar(ui: &mut Ui, st: &State, r: R, c: C, big: bool) {
    let t = ui.t;
    let m = &st.media;
    let k = st
        .seek
        .unwrap_or((m.now_pos() / m.length.max(0.001)) as f32)
        .clamp(0.0, 1.0);
    let hov = ui.hover(r) || st.seek.is_some();
    let th = if big { 4 } else { 2 };
    let ty = r.y + (r.h - th) / 2;
    let kx = r.x + (r.w as f32 * k) as i32;
    let track = if big {
        t.code_bg.lerp(t.border, 0.6)
    } else if hov {
        t.text_faint
    } else {
        t.border
    };
    ui.cv.fill(R::new(r.x, ty, r.w, th), track);
    ui.cv.fill(R::new(r.x, ty, kx - r.x, th), c);
    if big {
        ui.cv.fill(
            R::new(kx - 4, ty - 4, 8, th + 8),
            if hov { t.ember } else { t.text_hi },
        );
    } else {
        ui.cv.fill(
            R::new(
                kx - 2,
                ty - if hov { 3 } else { 2 },
                4,
                if hov { 8 } else { 6 },
            ),
            t.ember,
        );
    }
    ui.zone(r, Act::MediaSeek, Cur::Pointer);
}

/// месяц сеткой: сегодня — в акценте, выходные — тусклее
pub fn calendar(ui: &mut Ui, st: &State, r: R, month_shift: i32, c: C, nav: bool) {
    let t = ui.t;
    let now = local_now();
    let mut y = now.year;
    let mut m = now.mon as i32 - 1 + month_shift;
    y += m.div_euclid(12);
    m = m.rem_euclid(12);
    let title = format!("{} {}", crate::i18n::tr(RU_MON_NOM[m as usize]), y);
    let head = R::new(r.x, r.y, r.w, 22);
    if nav {
        ui.button(
            R::new(head.x, head.y, 24, 22),
            "",
            "left",
            Tone::Ghost,
            false,
            true,
            Act::CalMonth(-1),
        );
        ui.button(
            R::new(head.right() - 24, head.y, 24, 22),
            "",
            "right",
            Tone::Ghost,
            false,
            true,
            Act::CalMonth(1),
        );
        ui.text_center(PX, head, &title, if month_shift == 0 { t.text } else { c });
        ui.zone(
            R::new(head.x + 30, head.y, head.w - 60, head.h),
            Act::CalMonth(0),
            Cur::Pointer,
        );
    } else {
        ui.text_in(PX, head, &title, t.text);
    }
    let cw = r.w / 7;
    let ch = ((r.h - 50) / 6).max(16);
    for (i, d) in ["пн", "вт", "ср", "чт", "пт", "сб", "вс"]
        .iter()
        .enumerate()
    {
        ui.text_center(
            PX,
            R::new(r.x + i as i32 * cw, r.y + 26, cw, 18),
            d,
            if i >= 5 {
                t.red.fade(0.7)
            } else {
                t.text_faint
            },
        );
    }
    // первый день месяца
    let first = days_from_civil(y, m as u32 + 1, 1);
    let wd = ((first + 3).rem_euclid(7)) as i32; // 0 = пн
    let dim = days_in_month(y, m as u32 + 1);
    let gy = r.y + 48;
    for d in 1..=dim as i32 {
        let cell = d - 1 + wd;
        let (cx, cy) = (r.x + (cell % 7) * cw, gy + (cell / 7) * ch);
        let rr = R::new(cx + 1, cy, cw - 2, ch - 2);
        let today = month_shift == 0 && d == now.day as i32;
        let day = first + d as i64 - 1;
        let picked = nav && st.cal_pick == Some(day);
        if today {
            ui.cv.pxbox(rr, &BoxStyle::new(c, t.ember).bevel(true));
        } else if picked {
            ui.cv.pxbox(rr, &BoxStyle::new(t.surface_hi, c));
        } else if nav && ui.hover(rr) {
            ui.cv.fill(rr, t.surface_hi);
        }
        let col = if today {
            t.on_accent
        } else if picked {
            t.text_hi
        } else if cell % 7 >= 5 {
            t.red.lerp(t.text, 0.4)
        } else {
            t.text
        };
        ui.text_center(PX, rr, &d.to_string(), col);
        // во всплывашке день выбирается щелчком: сверху — через сколько он
        if nav {
            ui.zone(rr, Act::CalDay(day), Cur::Pointer);
        }
    }
}

/// подпись к выбранному дню: «завтра», «через 13 дней», «3 дня назад»; сегодня — пусто
pub fn days_until(d: i64) -> String {
    let n = d.abs();
    // 1 день, 2–4 дня, 5–20 дней; 21 день, 22 дня…
    let word = match (n % 10, n % 100) {
        (1, x) if x != 11 => "день",
        (2..=4, x) if !(12..=14).contains(&x) => "дня",
        _ => "дней",
    };
    match d {
        0 => String::new(),
        1 => crate::i18n::tr("завтра").into(),
        -1 => crate::i18n::tr("вчера").into(),
        d if d > 0 => crate::tf!(
            "через {} {}",
            "in {} {}",
            n,
            if crate::i18n::en() { "days" } else { word }
        ),
        _ => crate::tf!(
            "{} {} назад",
            "{} {} ago",
            n,
            if crate::i18n::en() { "days" } else { word }
        ),
    }
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// шаг сетки расстановки, px
pub const GRID: i32 = 32;
/// откуда притягивают края, крест, бар и соседи; сетка — слабее
const MAGNET: i32 = 12;
const GRID_MAGNET: i32 = 8;

/// положение виджета w×h на мониторе ow×oh: хоть кусок GRID×GRID остаётся на экране
pub fn keep_visible(x: i32, y: i32, w: i32, h: i32, ow: i32, oh: i32) -> (i32, i32) {
    (
        x.clamp(GRID - w, (ow - GRID).max(GRID - w)),
        y.clamp(GRID - h, (oh - GRID).max(GRID - h)),
    )
}

/// одна ось: начало pos у отрезка длиной size. guides — линии (координата, это крест); к линии
/// прилипает начало или конец отрезка, к кресту — ещё и середина. Нет линии рядом — сетка
/// (начало или конец на её линии). Возвращает начало и прилип ли к кресту
/// линии сетки идут от середины монитора (origin) — от креста, а не от края
fn snap_axis(pos: i32, size: i32, origin: i32, guides: &[(i32, bool)]) -> (i32, bool) {
    let mut best: Option<(i32, i32, bool)> = None;
    for &(g, cross) in guides {
        let mut cands = vec![g, g - size];
        if cross {
            cands.push(g - size / 2);
        }
        for c in cands {
            let d = (c - pos).abs();
            if d <= MAGNET && best.is_none_or(|b| d < b.0) {
                best = Some((d, c, cross));
            }
        }
    }
    if let Some((_, c, cross)) = best {
        return (c, cross);
    }
    let round = |v: i32| origin + ((v - origin) as f32 / GRID as f32).round() as i32 * GRID;
    let (a, b) = (round(pos), round(pos + size) - size);
    let c = if (a - pos).abs() <= (b - pos).abs() {
        a
    } else {
        b
    };
    if (c - pos).abs() <= GRID_MAGNET {
        (c, false)
    } else {
        (pos, false)
    }
}

/// куда встать виджету w×h, который тянут в (x, y): края монитора, крест посередине, края бара
/// (bars — горизонтальные линии), стороны других виджетов — встык и вровень; дальше — сетка
#[allow(clippy::too_many_arguments)]
pub fn snap(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    ow: i32,
    oh: i32,
    bars: &[i32],
    others: &[R],
) -> (i32, i32, (bool, bool)) {
    let mut gx = vec![(0, false), (ow, false), (ow / 2, true)];
    let mut gy = vec![(0, false), (oh, false), (oh / 2, true)];
    gy.extend(
        bars.iter()
            .filter(|b| **b > 0 && **b < oh)
            .map(|b| (*b, false)),
    );
    for o in others {
        gx.extend([(o.x, false), (o.right(), false)]);
        gy.extend([(o.y, false), (o.bottom(), false)]);
    }
    let (nx, cx) = snap_axis(x, w, ow / 2, &gx);
    let (ny, cy) = snap_axis(y, h, oh / 2, &gy);
    let (nx, ny) = keep_visible(nx, ny, w, h, ow, oh);
    (nx, ny, (cx, cy))
}

/// сетка расстановки поверх обоев: вуаль для контраста, линии через GRID точками от креста посередине
/// (горит, когда к нему прилип виджет)
pub fn draw_grid(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    ui.cv.fill(R::new(0, 0, w, h), t.bg.alpha(0.3));
    let dot = t.text.fade(0.22);
    // клетки расходятся от креста: первая линия — середина минус целые клетки
    for x in ((w / 2) % GRID..w).step_by(GRID as usize) {
        for y in (0..h).step_by(4) {
            ui.cv.fill(R::new(x, y, 1, 1), dot);
        }
    }
    for y in ((h / 2) % GRID..h).step_by(GRID as usize) {
        for x in (0..w).step_by(4) {
            ui.cv.fill(R::new(x, y, 1, 1), dot);
        }
    }
    let (cx, cy) = st.snap_cross;
    let line = |on: bool| {
        if on {
            (t.red, 2)
        } else {
            (t.red.fade(0.45), 1)
        }
    };
    let (c, lw) = line(cx);
    ui.cv.fill(R::new(w / 2 - lw / 2, 0, lw, h), c);
    let (c, lw) = line(cy);
    ui.cv.fill(R::new(0, h / 2 - lw / 2, w, lw), c);
    // призрак будущего места: куда магниты поставят виджет при отпускании
    if let Some(g) = st.snap_ghost {
        ui.cv.outline(g, t.red, 2);
    }
}

pub fn draw_editbar(ui: &mut Ui, _st: &State, w: i32, _h: i32) {
    let t = ui.t;
    let r = R::new(0, 0, w - 4, 40);
    ui.cv
        .pxbox(r, &BoxStyle::new(t.glass_panel(), t.red).shadow(4));
    ui.zone(r, Act::Block, Cur::Default);
    ui.cv.icon("grid", 12, 13, 2, t.red);
    ui.text_in(
        PX,
        R::new(34, 0, 300, 40),
        "расстановка: тащи, шестерёнка — меню",
        t.text,
    );
    let mut x = r.right() - 6;
    for (label, icon, act, tone) in [
        ("готово", "check", Act::EditDone, Tone::Primary),
        ("виджеты", "gear", Act::SEdit, Tone::Plain),
    ] {
        let bw = ui.w(PX, label) + 34;
        x -= bw;
        ui.button(R::new(x, 8, bw, 24), label, icon, tone, false, true, act);
        x -= 6;
    }
}

impl State {
    /// доля секунды с последнего замера датчиков — для бегущих графиков
    pub fn sys_phase(&self) -> f32 {
        self.sys
            .at
            .map(|a| a.elapsed().as_secs_f32().min(1.0))
            .unwrap_or(0.0)
    }
}

impl App {
    /// какие виджеты без подложки стоят на светлых обоях: замер по готовой картинке обоев под
    /// каждым (после новых обоев, перестановки, смены настроек). Порог с запасом в обе стороны,
    /// чтобы виджет на границе не мигал темой при каждом пересчёте
    pub fn widget_contrast(&mut self) {
        let out = self.focus_out();
        let (ow, oh) = self.output_size(&out);
        let mut res = std::collections::HashMap::new();
        for s in self.surfs.values() {
            let SKind::Widget(id) = s.kind else { continue };
            let r = R::new(s.margin.0, s.margin.1, s.w, s.h);
            let luma = match &self.st.wall {
                Some(img) => wall_luma(img, ow, oh, r),
                None => Some(if self.st.t.light { 0.9 } else { 0.1 }),
            };
            let Some(l) = luma else { continue };
            let was = self.st.widget_bg.get(&id).copied();
            let light = match was {
                Some(true) => l > 0.45,
                Some(false) => l > 0.58,
                None => l > 0.52,
            };
            res.insert(id, light);
        }
        if res != self.st.widget_bg {
            self.st.widget_bg = res;
            self.dirty_where(|k| matches!(k, SKind::Widget(_)));
        }
    }

    /// поверхности виджетов — по списку из настроек
    /// растянуть часы за уголок: ступенями по 8 px, от размера в начале перетаскивания
    pub fn widget_resize(&mut self, id: u32, dx: f64, dy: f64) {
        let Some((sw, sh, mx, my, out)) = self
            .surfs
            .values()
            .find(|s| s.kind == SKind::Widget(id))
            .map(|s| (s.w - 4, s.h - 4, s.margin.0, s.margin.1, s.output.clone()))
        else {
            return;
        };
        let from = *self.st.wclock.resize_from.get_or_insert((sw, sh));
        let (ow, oh) = self.output_size(&out);
        let nw = ((from.0 as f64 + dx).round() as i32)
            .clamp(CLOCK_MIN.0, (ow - mx).max(CLOCK_MIN.0))
            / 8
            * 8;
        let nh = ((from.1 as f64 + dy).round() as i32)
            .clamp(CLOCK_MIN.1, (oh - my).max(CLOCK_MIN.1))
            / 8
            * 8;
        let Some(w) = self.st.set.widget_mut(id) else {
            return;
        };
        if (w.w, w.h) == (nw, nh) {
            return;
        }
        w.w = nw;
        w.h = nh;
        self.sync_widgets();
    }

    pub fn sync_widgets(&mut self) {
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        let (ow, oh) = self.output_size(&out);
        // часы за объектом — своя поверхность на слое обоев (wallclock.rs)
        self.sync_wallclock();
        let want: Vec<Widget> = self
            .st
            .set
            .widgets
            .iter()
            .filter(|w| w.on && !self.st.locked && w.kind != "wallclock")
            .cloned()
            .collect();
        // лишние — закрыть
        let have: Vec<(u32, u32)> = self
            .surfs
            .iter()
            .filter_map(|(sid, s)| {
                if let SKind::Widget(id) = s.kind {
                    if s.closing {
                        None
                    } else {
                        Some((*sid, id))
                    }
                } else {
                    None
                }
            })
            .collect();
        for (sid, id) in &have {
            if !want.iter().any(|w| w.id == *id) {
                self.close(*sid);
            }
        }
        let top = self.bar_bottom(&out);
        let mut auto_y = top + 40;
        for w in want {
            let (ww, wh) = size_of(&w, &mut self.res.wfonts);
            let (mut x, mut y) = (w.x, w.y);
            if x < 0 || y < 0 {
                // место по умолчанию
                x = 48;
                y = auto_y;
                auto_y += wh + 16;
            }
            // можно за край монитора и под бар, но хоть кусок остаётся на экране — за него и вытащить
            (x, y) = keep_visible(x, y, ww, wh, ow, oh);
            let sid = have.iter().find(|(_, id)| *id == w.id).map(|(s, _)| *s);
            match sid {
                None => {
                    // заметкам клавиатура нужна всегда (правка), остальным — только при расстановке
                    let kb = if self.st.editing || w.kind == "notes" {
                        KeyboardInteractivity::OnDemand
                    } else {
                        KeyboardInteractivity::None
                    };
                    // на расстановке виджет поверх окон, как плашка и меню:
                    // под максимизированным окном его иначе не видно и не взять
                    let layer = if self.st.editing {
                        Layer::Top
                    } else {
                        Layer::Bottom
                    };
                    let s = self.mk(
                        SKind::Widget(w.id),
                        &out,
                        layer,
                        "hikari-widget",
                        Anchor::TOP | Anchor::LEFT,
                        (ww, wh),
                        (y, 0, 0, x),
                        -1,
                        kb,
                    );
                    if let Some(s) = self.surfs.get_mut(&s) {
                        s.margin = (x, y);
                        s.applied = (x, y);
                    }
                }
                Some(sid) => {
                    // этот виджет сейчас тащат — его ведёт on_drag
                    let dragged = self
                        .press
                        .as_ref()
                        .map(|p| p.sid == sid && p.moved)
                        .unwrap_or(false);
                    if !dragged {
                        self.move_surface(sid, x, y);
                    }
                    if let Some(s) = self.surfs.get_mut(&sid) {
                        if s.w != ww || s.h != wh {
                            s.layer.set_size(ww as u32, wh as u32);
                        }
                        s.layer.commit();
                        s.dirty = true;
                    }
                }
            }
        }
        self.widget_contrast();
    }

    pub fn set_editing(&mut self, on: bool) {
        let was = self.st.editing;
        self.st.editing = on;
        if on {
            // окно настроек уходит на время расстановки и вернётся на той же вкладке
            if self.st.settings_shown {
                self.st.edit_reopen = true;
                self.close_settings();
            }
            let out = self.focus_out();
            if self.find(&SKind::EditGrid).is_empty() {
                let id = self.mk(
                    SKind::EditGrid,
                    &out,
                    Layer::Background,
                    "hikari-grid",
                    Anchor::all(),
                    (0, 0),
                    (0, 0, 0, 0),
                    -1,
                    KeyboardInteractivity::None,
                );
                // мышь сквозь сетку — к виджетам и столу
                if let Some(s) = self.surfs.get_mut(&id) {
                    s.input = Some(vec![]);
                }
            }
            if self.find(&SKind::EditBar).is_empty() {
                let top = self.bar_bottom(&out) + 12;
                // слой Top и клавиатура по требованию: панель не перекрывает скриншотилку и не
                // забирает у неё клавиши; Esc и Enter — после щелчка по панели
                self.mk(
                    SKind::EditBar,
                    &out,
                    Layer::Top,
                    "hikari-menu",
                    Anchor::TOP,
                    (520, 52),
                    (top, 0, 0, 0),
                    -1,
                    KeyboardInteractivity::OnDemand,
                );
            }
        } else {
            self.close_kind(&SKind::EditBar);
            self.close_kind(&SKind::EditGrid);
            self.st.snap_cross = (false, false);
            self.st.snap_ghost = None;
            if was && std::mem::take(&mut self.st.edit_reopen) {
                self.open_settings();
            }
        }
        self.sync_widgets();
        // плашка плеера на пустом столе прячется на время расстановки
        self.ovmedia_sync();
        // при расстановке щелчок по виджету даёт шеллу клавиатуру: Shift (без магнитов) виден
        let notes: Vec<u32> = self
            .st
            .set
            .widgets
            .iter()
            .filter(|w| w.kind == "notes")
            .map(|w| w.id)
            .collect();
        for s in self
            .surfs
            .values_mut()
            .filter(|s| matches!(s.kind, SKind::Widget(_)) && !s.closing)
        {
            let keep = matches!(s.kind, SKind::Widget(id) if notes.contains(&id));
            s.layer
                .set_layer(if on { Layer::Top } else { Layer::Bottom });
            s.layer.set_keyboard_interactivity(if on || keep {
                KeyboardInteractivity::OnDemand
            } else {
                KeyboardInteractivity::None
            });
            s.layer.commit();
        }
        self.dirty_where(|k| matches!(k, SKind::Widget(_)));
    }

    pub fn open_widget_menu(&mut self, id: u32) {
        let Some(w) = self.st.set.widgets.iter().find(|w| w.id == id).cloned() else {
            return;
        };
        let (x, y) = self
            .surfs
            .values()
            .find(|s| {
                s.kind == SKind::Widget(id) || (w.kind == "wallclock" && s.kind == SKind::WallClock)
            })
            .map(|s| s.margin)
            .unwrap_or((100, 100));
        let (ww, _) = size_of(&w, &mut self.res.wfonts);
        let out = self.focus_out();
        let title = crate::tf!(
            "виджет: {}",
            "widget: {}",
            crate::i18n::tr(name_of(KINDS, &w.kind))
        );
        let mut m = MenuState::new(&out, x + ww - 30, y + 30, &title, widget_menu(&w));
        m.widget = Some(id);
        m.panel = Some(w.clone());
        self.open_menu(m);
    }

    pub fn widget_key(&mut self, e: &KeyEvent) {
        if e.keysym == Keysym::Escape && self.st.editing {
            self.set_editing(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widgets_stick_to_edges_neighbours_cross_and_grid() {
        let (ow, oh) = (1920, 1080);
        // у левого края — к краю
        assert_eq!(snap(9, 300, 200, 100, ow, oh, &[], &[]).0, 0);
        // правым краем к правому краю монитора
        assert_eq!(snap(1715, 300, 200, 100, ow, oh, &[], &[]).0, 1720);
        // серединой к кресту — и он горит
        let (x, _, cross) = snap(855, 300, 200, 100, ow, oh, &[], &[]);
        assert_eq!((x, cross.0), (860, true));
        // встык справа к соседу
        let n = R::new(400, 300, 200, 100);
        assert_eq!(snap(607, 500, 100, 100, ow, oh, &[], &[n]).0, 600);
        // нижней кромкой бара сверху, но и под бар можно
        assert_eq!(snap(300, 40, 100, 100, ow, oh, &[36], &[]).1, 36);
        assert_eq!(snap(300, 10, 100, 100, ow, oh, &[36], &[]).1, 0);
        // в стороне от всего — линия сетки, далеко от неё — как есть
        assert_eq!(snap(990, 701, 100, 100, ow, oh, &[], &[]).0, 992);
        assert_eq!(snap(1010, 701, 100, 100, ow, oh, &[], &[]).0, 1010);
        // строки сетки — от середины по высоте: 540 + 5 клеток
        assert_eq!(snap(300, 703, 100, 100, ow, oh, &[], &[]).1, 700);
        // за край монитора можно, но кусок остаётся
        assert_eq!(snap(-500, 300, 200, 100, ow, oh, &[], &[]).0, GRID - 200);
    }

    #[test]
    fn days_until_reads_in_russian() {
        assert_eq!(days_until(0), "");
        assert_eq!(days_until(13), "через 13 дней");
        assert_eq!(days_until(21), "через 21 день");
        assert_eq!(days_until(22), "через 22 дня");
        assert_eq!(days_until(-3), "3 дня назад");
        assert_eq!(days_until(-11), "11 дней назад");
    }
}
