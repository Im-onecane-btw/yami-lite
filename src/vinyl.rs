// Пластинка: виджет стола. Пиксельный винил, в центре — обложка трека; крутится, пока играет
// (угол — от позиции трека: на паузе стоит, после неё идёт дальше с того же места). Справа —
// исполнитель, полоса времени, крупное название и кнопки. Щелчок — пауза, колесо — следующий / прошлый трек.
// Нет плеера — пустая чёрная пластинка стоит.

use crate::app::State;
use crate::config::Widget;
use crate::font::PX;
use crate::gfx::{C, R};
use crate::ui::{Act, Cur, Tone, Ui};

/// сторона одного «пикселя» пластинки
const CELL: i32 = 3;
/// 6 оборотов в минуту: медленно, обложку видно
const RPS: f64 = 6.0 / 60.0;
/// доля радиуса под обложку
const LABEL: f32 = 0.44;

fn diameter(size: &str) -> i32 {
    match size {
        "s" => 132,
        "l" => 228,
        _ => 168,
    }
}

fn pad(w: &Widget) -> i32 {
    if w.frame {
        10
    } else {
        2
    }
}

/// колонка справа от диска: исполнитель, полоса времени, название, кнопки
fn column(size: &str) -> (i32, u16) {
    match size {
        "s" => (170, 16),
        "l" => (300, 32),
        _ => (220, 24),
    }
}
const GAP: i32 = 16;
/// на столько поверхность виджета ниже рамки: ход появления в render.rs
const RISE: i32 = 16;

/// размер виджета без запаса рамки
pub fn size(w: &Widget) -> (i32, i32) {
    let d = diameter(&w.size);
    let p = pad(w);
    (
        d + GAP + column(&w.size).0 + 2 * p,
        // + ход появления виджета (render.rs отнимает его снизу) и тень
        d + 2 * p + CELL + RISE,
    )
}

/// пластинка крутится: виджету нужны частые кадры (tick.rs)
pub fn spinning(st: &State) -> bool {
    st.media.playing()
        && !st.media.title.is_empty()
        && st.set.widgets.iter().any(|w| w.on && w.kind == "vinyl")
}

pub fn draw(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let m = &st.media;
    let p = pad(w);
    // диск и его тень целиком внутри поверхности: у виджета снизу отнят ход появления
    let d = diameter(&w.size).min(r.h - 2 * p - CELL) / CELL * CELL;
    let disc = R::new(r.x + p, r.y + p, d, d);
    let live = !m.title.is_empty();
    let art = if live {
        st.art.get(&m.art).cloned().flatten()
    } else {
        None
    };
    let ang = if live {
        (m.now_pos() * RPS * std::f64::consts::TAU) as f32
    } else {
        0.0
    };
    let (sa, ca) = ang.sin_cos();

    let n = d / CELL;
    let half = n as f32 / 2.0;
    let vinyl = C::hex(0x131313);
    let groove = C::hex(0x1c1c1c);
    let rim = C::hex(0x2a2a2a);
    let lead = C::hex(0x0c0c0c);
    let shine = C::hex(0xd8d8d8);
    // тень под диском: без подложки он висит прямо над обоями
    if !w.frame {
        for j in 0..n {
            for i in 0..n {
                let (dx, dy) = (i as f32 + 0.5 - half, j as f32 + 0.5 - half);
                if (dx * dx + dy * dy).sqrt() / half <= 1.0 {
                    ui.cv.fill(
                        R::new(disc.x + i * CELL + CELL, disc.y + j * CELL + CELL, CELL, CELL),
                        C(0xff000000).alpha(0.3),
                    );
                }
            }
        }
    }
    for j in 0..n {
        for i in 0..n {
            let (dx, dy) = (i as f32 + 0.5 - half, j as f32 + 0.5 - half);
            let rr = (dx * dx + dy * dy).sqrt() / half;
            if rr > 1.0 {
                continue;
            }
            let cell = R::new(disc.x + i * CELL, disc.y + j * CELL, CELL, CELL);
            let col = if rr < 0.06 {
                // ось проигрывателя
                t.text_dim
            } else if rr < LABEL {
                // обложка, повёрнутая вместе с диском
                let u = (dx * ca + dy * sa) / (half * LABEL);
                let v = (-dx * sa + dy * ca) / (half * LABEL);
                match &art {
                    Some(img) if img.w > 0 && img.h > 0 => {
                        // вписанный в круг квадрат обложки растянут до круга: углы срезаны
                        let k = std::f32::consts::FRAC_1_SQRT_2;
                        let sx = (((u * k + 1.0) / 2.0) * img.w as f32) as i32;
                        let sy = (((v * k + 1.0) / 2.0) * img.h as f32) as i32;
                        let px = img.px[(sy.clamp(0, img.h - 1) * img.w + sx.clamp(0, img.w - 1))
                            as usize];
                        C(0xff000000 | (px & 0xffffff))
                    }
                    // без обложки — бумажная наклейка цветом виджета с кольцом и меткой
                    _ => {
                        let base = if live { c } else { c.lerp(vinyl, 0.75) };
                        if (0.78..0.86).contains(&(rr / LABEL)) || (u > 0.5 && v.abs() < 0.12) {
                            base.lerp(C::hex(0x000000), 0.35)
                        } else {
                            base
                        }
                    }
                }
            } else if rr > 0.965 {
                rim
            } else if rr < LABEL + 0.05 || rr > 0.92 {
                // гладкие дорожки у наклейки и у края
                lead
            } else if (i + j) % 2 == 0 && ((rr * half) as i32) % 2 == 0 {
                groove
            } else if ((rr * half) as i32) % 2 == 0 {
                groove.lerp(vinyl, 0.5)
            } else {
                vinyl
            };
            // блик: две полосы света крест-накрест, неподвижные — диск крутится под ними
            let col = if rr >= LABEL + 0.05 && rr <= 0.965 {
                let th = dy.atan2(dx) + 0.75;
                let s = (2.0 * th).cos().max(0.0).powi(10);
                if s > 0.05 {
                    col.lerp(shine, s * 0.22)
                } else {
                    col
                }
            } else {
                col
            };
            ui.cv.fill(cell, col);
        }
    }
    ui.zone(disc, Act::Vinyl, Cur::Pointer);

    // колонка: исполнитель, под ним полоса времени, крупное название, кнопки
    let (cw, fs) = column(&w.size);
    let face = crate::font::px(fs);
    let th = fs as i32 + 4;
    let x = disc.right() + GAP;
    let cw = cw.min(r.right() - p - x);
    let h = 18 + 6 + 12 + 6 + th + 8 + 24;
    let mut y = disc.y + (d - h) / 2;
    if !live {
        ui.text_in(PX, R::new(x, y, cw, 18), "тишина", t.text_faint);
        y += 18 + 6;
        ui.cv.fill(R::new(x, y + 5, cw, 2), t.border);
        y += 12 + 6;
        ui.text_in(face, R::new(x, y, cw, th), "ничего не играет", t.text_faint);
        return;
    }
    if w.label {
        let who = if m.artist.is_empty() { &m.player } else { &m.artist };
        ui.text_in(PX, R::new(x, y, cw, 18), who, t.text_dim);
    }
    y += 18 + 6;
    if m.length > 0.0 {
        crate::widgets::seek_bar(ui, st, R::new(x, y, cw, 12), c, false);
    } else {
        ui.cv.fill(R::new(x, y + 5, cw, 2), t.border);
    }
    y += 12 + 6;
    ui.text_in(face, R::new(x, y, cw, th), &m.title, t.text);
    y += th + 8;
    ui.button(R::new(x, y, 30, 24), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
    ui.button(
        R::new(x + 34, y, 34, 24),
        "",
        if m.playing() { "pause" } else { "play" },
        Tone::Primary,
        false,
        true,
        Act::MediaPlay,
    );
    ui.button(R::new(x + 72, y, 30, 24), "", "next", Tone::Ghost, false, true, Act::MediaNext);
}

thread_local! {
    static WHEEL_AT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

impl crate::app::App {
    /// колесо над пластинкой: вниз — следующий трек, вверх — прошлый; тачпад сыплет шагами,
    /// поэтому не чаще раза в 0.4 с
    pub fn vinyl_wheel(&mut self, up: bool) {
        let now = std::time::Instant::now();
        let busy = WHEEL_AT.with(|c| c.get().is_some_and(|t| now.duration_since(t).as_millis() < 400));
        if busy {
            return;
        }
        WHEEL_AT.with(|c| c.set(Some(now)));
        self.media_ctl(if up { "previous" } else { "next" });
    }
}
