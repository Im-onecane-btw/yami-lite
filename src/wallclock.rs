// Часы за объектом — виджет «wallclock» (вкладка «виджеты»): крупные пиксельные цифры, над ними
// дата и погода, под ними секунды. Объект с картинки (маска cutout.rs) стоит перед часами — как
// «глубина» на экране блокировки.
//
// Обои рисуются один раз и отдают буфер; перерисовывать весь экран раз в секунду ради часов нельзя.
// Поэтому часы — своя поверхность на слое обоев между обоями и слоем объекта (wallobj.rs: тот же
// объект с прозрачным фоном): объект честно заслоняет цифры, а свет и туман атмосферы ложатся
// сверху на всё сразу. Каждую секунду перерисовывается только прямоугольник часов.
//
// Место — само (auto): там, где объект закрывает часть часов снизу (голова заходит на цифры), а
// верх цифр свободен; объекта нет — по центру сверху. Перетащили при расстановке — стоят там, пункт
// «за объектом» в меню виджета возвращает «само». Рамку тянут за правый нижний уголок: цифры
// заполняют её ступенями пиксельного кегля, широкая — «12:34» в строку, высокая — «12» над «34».
// При расстановке поверхность поднимается на нижний слой (над значками стола) и ловит мышь.

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::config::{Settings, Widget};
use crate::gfx::{C, R};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

pub const SIZES: &[(&str, &str)] = &[("s", "небольшие"), ("m", "средние"), ("l", "крупные")];

/// что посчитано для часов: место на мониторе и от чего оно
#[derive(Default)]
pub struct WallClock {
    pub rect: R,
    key: String,
    /// растягивают за уголок: размер рамки в начале
    pub resize_from: Option<(i32, i32)>,
}

const PAD: i32 = 12;
const GAP: i32 = 14;
/// меньше рамка не сжимается
pub const MIN: (i32, i32) = (140, 90);

/// виджет часов за объектом, если он включён
pub fn widget(st: &State) -> Option<&Widget> {
    st.set
        .widgets
        .iter()
        .find(|w| w.kind == "wallclock" && w.on)
        .filter(|_| !st.locked)
}

pub fn on(st: &State) -> bool {
    widget(st).is_some()
}

/// кегль цифр по размеру s | m | l (рамка по умолчанию)
fn preset(w: &Widget) -> crate::font::Face {
    crate::font::px(match w.size.as_str() {
        "s" => 96,
        "l" => 192,
        _ => 144,
    })
}

/// верхняя строка (дата, погода) — её высота с отступом; 0 — строки нет
fn info_h(w: &Widget, f: &mut crate::font::Fonts) -> i32 {
    if w.date || w.weather {
        f.line(crate::font::PX24) + GAP
    } else {
        0
    }
}

/// строка цифр в строку и одна строка столбика: с секундами — «00:00:00» и три строки
fn row_tpl(w: &Widget) -> &'static str {
    if w.seconds {
        "00:00:00"
    } else {
        "00:00"
    }
}

fn stack_n(w: &Widget) -> i32 {
    if w.seconds {
        3
    } else {
        2
    }
}

/// ячейка знака: у цифр — шаг «0» (Tiny5: «1» уже, по своему шагу строка ездила бы каждую
/// секунду), у двоеточия — свой
fn cell(f: &mut crate::font::Fonts, fc: crate::font::Face, ch: char) -> i32 {
    f.advance(fc, if ch.is_ascii_digit() { '0' } else { ch })
}

/// ширина строки по ячейкам
fn mono_w(f: &mut crate::font::Fonts, fc: crate::font::Face, s: &str) -> i32 {
    s.chars().map(|c| cell(f, fc, c)).sum()
}

/// строка по ячейкам: каждый знак — по середине своей ячейки, по нарисованным точкам, а не по шагу
/// (справа у знаков Tiny5 пустой столбец — блок уезжал влево)
fn mono(ui: &mut Ui, fc: crate::font::Face, x: i32, y: i32, s: &str, c: C) {
    let mut pen = x;
    for ch in s.chars() {
        let cw = cell(ui.f, fc, ch);
        let mut b = [0u8; 4];
        let one = ch.encode_utf8(&mut b);
        let dx = ui.f.ink(fc, one).map_or(0, |(lo, w)| (cw - w) / 2 - lo);
        ui.text(fc, pen + dx, y, one, c);
        pen += cw;
    }
}

/// рамка часов: растянутая за уголок или по содержимому размера s | m | l
pub fn frame_size(w: &Widget, f: &mut crate::font::Fonts) -> (i32, i32) {
    if w.w > 0 && w.h > 0 {
        return (w.w.max(MIN.0), w.h.max(MIN.1));
    }
    let fc = preset(w);
    (
        f.width(fc, row_tpl(w)) + 2 * PAD,
        f.line(fc) + info_h(w, f) + 2 * PAD,
    )
}

/// раскладка цифр в рамке W×H
pub struct Lay {
    pub face: crate::font::Face,
    /// «12» над «34»
    pub stacked: bool,
    /// верх цифр от верха рамки и высота их блока
    pub dig_y: i32,
    pub dig_h: i32,
    /// верх всего содержимого (строка даты) — по середине рамки
    pub top: i32,
}

/// самый крупный кегль, при котором цифры влезают: ступенями по 24 px (Tiny5 чёткий на них);
/// в строку или столбиком — что даёт цифры крупнее (поровну — в строку)
pub fn lay(w: &Widget, f: &mut crate::font::Fonts, fw: i32, fh: i32) -> Lay {
    let info = info_h(w, f);
    let (aw, ah) = (fw - 2 * PAD, fh - 2 * PAD - info);
    // пиксельный шрифт растёт ровно с кеглем: мерка на 24 px — и дальше арифметикой, без
    // растеризации огромных глифов на каждое движение мыши
    let base = crate::font::px(24);
    let n = stack_n(w);
    let (w4, w2, lh) = (
        f.width(base, row_tpl(w)) as f32 / 24.0,
        f.width(base, "00") as f32 / 24.0,
        f.line(base) as f32 / 24.0,
    );
    let fit = |stacked: bool| -> u16 {
        let (kw, kh) = if stacked {
            (w2, n as f32 * lh)
        } else {
            (w4, lh)
        };
        // запас на округление ширины глифов в крупном кегле
        let n = (aw as f32 / kw).min(ah as f32 / kh) * 0.97;
        ((n / 24.0).floor() as i32 * 24).clamp(24, 480) as u16
    };
    let (row, col) = (fit(false), fit(true));
    let stacked = col > row;
    let face = crate::font::px(row.max(col));
    let dig_h = if stacked {
        n * f.line(face)
    } else {
        f.line(face)
    };
    let content = info + dig_h;
    let top = ((fh - content) / 2).max(PAD);
    Lay {
        face,
        stacked,
        dig_y: top + info,
        dig_h,
        top,
    }
}

/// прежние настройки «больших часов» — в виджет, один раз
pub fn migrate(s: &mut Settings) {
    if s.fx_v >= 2 {
        return;
    }
    if s.wclock && !s.widgets.iter().any(|w| w.kind == "wallclock") {
        let id = s.next_widget_id();
        let mut w = Widget::new(id, "wallclock");
        w.size = if SIZES.iter().any(|x| x.0 == s.wclock_size) {
            s.wclock_size.clone()
        } else {
            "m".into()
        };
        w.date = s.wclock_date;
        w.weather = s.wclock_weather;
        w.seconds = s.wclock_seconds;
        s.widgets.push(w);
    }
    s.fx_v = 2;
}

/// место часов w×h на мониторе ow×oh: по карте объекта (cutout::occlusion, уровень 2) — где он
/// закрывает около четверти часов, и больше снизу, чем сверху. Верх часов — не выше бара
fn place(
    st: &State,
    ow: i32,
    oh: i32,
    w: i32,
    h: i32,
    top: i32,
    dig_y: i32,
    digits: i32,
) -> (i32, i32) {
    let fallback = ((ow - w) / 2, top + oh / 10);
    let (occ, cols) = crate::cutout::occlusion(st, ow, oh);
    if occ.is_empty() || cols <= 0 {
        return fallback;
    }
    let cell = crate::cutout::OCC_CELL;
    let rows = occ.len() as i32 / cols;
    // сумма по прямоугольнику клеток — за O(1) по таблице сумм
    let stride = (cols + 1) as usize;
    let mut sum = vec![0u32; stride * (rows + 1) as usize];
    for j in 0..rows as usize {
        let mut run = 0u32;
        for i in 0..cols as usize {
            run += (occ[j * cols as usize + i] >= 2) as u32;
            sum[(j + 1) * stride + i + 1] = sum[j * stride + i + 1] + run;
        }
    }
    let area = |x0: i32, y0: i32, x1: i32, y1: i32| -> f32 {
        let (x0, y0) = (
            (x0 / cell).clamp(0, cols) as usize,
            (y0 / cell).clamp(0, rows) as usize,
        );
        let (x1, y1) = (
            (x1 / cell).clamp(0, cols) as usize,
            (y1 / cell).clamp(0, rows) as usize,
        );
        let n = ((x1 - x0) * (y1 - y0)).max(1) as f32;
        (sum[y1 * stride + x1] + sum[y0 * stride + x0]
            - sum[y0 * stride + x1]
            - sum[y1 * stride + x0]) as f32
            / n
    };
    let mut best = (f32::MIN, fallback);
    let (ymin, ymax) = (top + 24, (oh * 2 / 3 - h).max(top + 24));
    let mut y = ymin;
    while y <= ymax {
        let mut x = 32;
        while x <= ow - w - 32 {
            // строка даты — свободна; цифры: верх почти свободен, низ заслонён (около трети)
            let dy = y + dig_y;
            let line = area(x, y, x + w, dy);
            let up = area(x, dy, x + w, dy + digits / 2);
            let down = area(x, dy + digits / 2, x + w, dy + digits);
            // ни одна цифра не скрыта больше чем наполовину: «11:23» не должно читаться как «1:23»
            let slot = (w - 2 * PAD) / 5;
            let worst = [0, 1, 3, 4]
                .iter()
                .map(|&i| {
                    area(
                        x + PAD + i * slot,
                        dy,
                        x + PAD + (i + 1) * slot,
                        dy + digits,
                    )
                })
                .fold(0.0f32, f32::max);
            let score = -line * 6.0
                - (up - 0.08).max(0.0) * 3.0
                - (down - 0.35).abs() * 1.5
                - (worst - 0.45).max(0.0) * 5.0
                - (y - ymin) as f32 / oh as f32 * 0.3;
            if down > 0.08 && score > best.0 {
                best = (score, (x, y));
            }
            x += 16;
        }
        y += 16;
    }
    best.1
}

pub fn draw(ui: &mut Ui, st: &State, fw: i32, fh: i32) {
    ui.cv.clear(C(0));
    let Some(w) = widget(st) else { return };
    let t = ui.t;
    // стиль часов не «цифры»: тот же рисунок, что у обычных часов, вписанный в рамку
    if crate::widgets::clock_style_of(w) != "digits" {
        let mut w2 = w.clone();
        w2.frame = false;
        crate::widgets::clock_fit(
            ui,
            &w2,
            R::new(0, 0, fw, fh),
            crate::widgets::color(&t, &w.color),
        );
    } else {
        let l = lay(w, ui.f, fw, fh);
        let fc = l.face;
        let tm = local_now();
        let ink = t.text_hi;
        let shade = C(0xff00_0000).alpha(0.35);
        let off = (fc.px as i32 / 32).max(3);
        // ширина блока цифр — по ней строка даты и секунды; блок по середине рамки
        let dw = mono_w(ui.f, fc, if l.stacked { "00" } else { row_tpl(w) });
        let cw = dw.max(if w.date || w.weather {
            (fw - 2 * PAD).min(dw.max(320))
        } else {
            0
        });
        let x0 = (fw - cw) / 2;
        let mut y = l.top;
        // сверху — дата и погода: объект заходит на цифры снизу, а эта строка остаётся видна
        if w.date || w.weather {
            let f24 = crate::font::PX24;
            if w.date {
                let s = crate::tf!(
                    "{}, {} {}",
                    "{}, {} {}",
                    crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]),
                    tm.day,
                    crate::i18n::tr(RU_MON[(tm.mon - 1) as usize])
                );
                ui.text(f24, x0 + 2, y + 2, &s, shade);
                ui.text(f24, x0, y, &s, ink);
            }
            let wt = &st.weather;
            if w.weather && wt.at > 0 {
                let s = crate::weather::deg(wt.temp);
                let tw = ui.f.width(f24, &s);
                let tx = x0 + cw - tw;
                ui.text(f24, tx + 2, y + 2, &s, shade);
                ui.text(f24, tx, y, &s, ink);
                let cell = 3;
                let iy = y + (ui.f.line(f24) - 7 * cell) / 2;
                let icon = crate::weather::icon(wt.code, wt.day);
                ui.cv
                    .icon(icon, tx - 7 * cell - 10 + 2, iy + 2, cell, shade);
                ui.cv.icon(icon, tx - 7 * cell - 10, iy, cell, ink);
            }
        }
        y = l.dig_y;
        // цифры с мягкой тенью — на любых обоях читаются
        let dx = (fw - dw) / 2;
        let mut parts = vec![format!("{:02}", tm.hour), format!("{:02}", tm.min)];
        if w.seconds {
            parts.push(format!("{:02}", tm.sec));
        }
        let rows: Vec<String> = if l.stacked {
            parts
        } else {
            vec![parts.join(":")]
        };
        for r in &rows {
            mono(ui, fc, dx + off, y + off, r, shade);
            mono(ui, fc, dx, y, r, ink);
            y += ui.f.line(fc);
        }
    }
    // расстановка: рамка, вся — ручка, шестерёнка — меню, уголок — размер
    if st.editing {
        let r = R::new(0, 0, fw, fh);
        ui.cv.fill(r, t.red.fade(0.08));
        ui.cv.outline(r, t.red, 2);
        let name = crate::i18n::tr(crate::widgets::name_of(crate::widgets::KINDS, "wallclock"));
        let tag = R::new(2, 2, ui.f.width(crate::font::PX, name) + 12, 22);
        ui.cv.fill(tag, t.red);
        ui.text_in(
            crate::font::PX,
            R::new(tag.x + 6, tag.y, tag.w, tag.h),
            name,
            t.on_accent,
        );
        ui.zone(r, Act::WDrag(w.id), Cur::Grab);
        ui.button(
            R::new(fw - 28, 4, 24, 22),
            "",
            "gear",
            Tone::Primary,
            false,
            true,
            Act::WMenu(w.id),
        );
        // уголок: три ступеньки пикселей
        let g = R::new(fw - 22, fh - 22, 20, 20);
        for i in 0..3 {
            let k = 4 + i * 6;
            ui.cv
                .fill(R::new(g.right() - k, g.bottom() - 4 - i * 6, k, 4), t.red);
        }
        ui.zone(g, Act::WResize(w.id), Cur::Resize);
    }
}

impl App {
    /// поверхность часов на мониторе в фокусе: место и заплатка — когда сменились обои, маска,
    /// место, размер или экран
    pub fn sync_wallclock(&mut self) {
        let have = self.find(&SKind::WallClock);
        // «за объектом» выключили, места своего нет — остаются там, где стояли
        let rect = self.st.wclock.rect;
        if let Some(w) = self
            .st
            .set
            .widgets
            .iter_mut()
            .find(|w| w.kind == "wallclock" && !w.auto && (w.x < 0 || w.y < 0))
        {
            (w.x, w.y) = if rect.w > 0 {
                (rect.x, rect.y)
            } else {
                (48, 120)
            };
        }
        let Some(w) = widget(&self.st).cloned() else {
            for id in have {
                self.destroy(id);
            }
            // начало растягивания обычных часов (widgets::widget_resize) живёт тут же — не терять его
            self.st.wclock = WallClock {
                resize_from: self.st.wclock.resize_from,
                ..Default::default()
            };
            self.sync_wallobj();
            return;
        };
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        // заплатка — из полной картинки обоев: отложенную уменьшенную сначала вернуть
        if self.st.wall_parked && self.st.cut.data.is_some() {
            self.wall_need();
            return;
        }
        let (ow, oh) = self.output_size(&out);
        let (fw, fh) = frame_size(&w, &mut self.res.wfonts);
        let s = &self.st.set;
        let spot = if w.auto {
            "auto".to_string()
        } else {
            format!("{},{}", w.x, w.y)
        };
        let key = format!(
            "{out}|{ow}x{oh}|{fw}x{fh}|{spot}|{}|{}|{}|{}|{}{}",
            self.st.wall_stamp,
            self.st.cut.job,
            self.st.cut.data.is_some(),
            s.wall_fit,
            w.date || w.weather,
            w.seconds
        );
        let fresh = key != self.st.wclock.key;
        if fresh {
            let (x, y) = if w.auto {
                let top = self.bar_bottom(&out);
                let l = lay(&w, &mut self.res.wfonts, fw, fh);
                place(&self.st, ow, oh, fw, fh, top, l.dig_y, l.dig_h)
            } else {
                crate::widgets::keep_visible(w.x, w.y, fw, fh, ow, oh)
            };
            self.st.wclock.rect = R::new(x, y, fw, fh);
            self.st.wclock.key = key;
        }
        let r = self.st.wclock.rect;
        let cur = have
            .iter()
            .copied()
            .find(|id| self.surfs.get(id).is_some_and(|s| s.output == out));
        for id in have.iter().copied().filter(|id| Some(*id) != cur) {
            self.destroy(id);
        }
        // при расстановке — на нижнем слое и ловит мышь; иначе на слое обоев, мышь сквозь
        let edit = self.st.editing;
        let side = if edit { "edit" } else { "wall" };
        match cur {
            Some(id) => {
                let mut back = false;
                if let Some(s) = self.surfs.get_mut(&id) {
                    if s.anchor_side != side {
                        s.anchor_side = side.into();
                        s.layer.set_layer(if edit {
                            Layer::Bottom
                        } else {
                            Layer::Background
                        });
                        s.input = if edit { None } else { Some(vec![]) };
                        back = !edit;
                    }
                }
                if fresh {
                    // тащат мышью — двигает on_drag, место то же
                    self.move_surface(id, r.x, r.y);
                    if let Some(s) = self.surfs.get_mut(&id) {
                        if s.w != r.w || s.h != r.h {
                            s.layer.set_size(r.w as u32, r.h as u32);
                        }
                        s.layer.commit();
                    }
                }
                self.dirty(&SKind::WallClock);
                if back {
                    // вернулись на слой обоев — встали над объектом, атмосферой, снегом и столом
                    self.restack_above(&SKind::WallClock);
                }
            }
            None => {
                let layer = if edit {
                    Layer::Bottom
                } else {
                    Layer::Background
                };
                let id = self.mk(
                    SKind::WallClock,
                    &out,
                    layer,
                    crate::atmo::WALL_NS,
                    Anchor::TOP | Anchor::LEFT,
                    (r.w, r.h),
                    (r.y, 0, 0, r.x),
                    -1,
                    KeyboardInteractivity::None,
                );
                if let Some(s) = self.surfs.get_mut(&id) {
                    s.margin = (r.x, r.y);
                    s.applied = (r.x, r.y);
                    s.anchor_side = side.into();
                    if !edit {
                        // мышь — сквозь часы, к столу
                        if let Ok(reg) = Region::new(&self.compositor) {
                            s.layer.wl_surface().set_input_region(Some(reg.wl_region()));
                        }
                        s.input = Some(vec![]);
                        s.input_set = s.input.clone();
                    }
                    s.layer.commit();
                }
                if !edit {
                    self.restack_above(&SKind::WallClock);
                }
            }
        }
        // объект — своим слоем над часами
        self.sync_wallobj();
    }

    /// тянут уголок часов: размер от начального на сдвиг мыши; место перестаёт быть «само»
    pub fn wallclock_resize(&mut self, id: u32, dx: f64, dy: f64) {
        let Some(sid) = self.find(&SKind::WallClock).into_iter().next() else {
            return;
        };
        let Some((sw, sh, mx, my, out)) = self
            .surfs
            .get(&sid)
            .map(|s| (s.w, s.h, s.margin.0, s.margin.1, s.output.clone()))
        else {
            return;
        };
        let from = *self.st.wclock.resize_from.get_or_insert((sw, sh));
        let (ow, oh) = self.output_size(&out);
        // ступенями по 8 px: меньше пересчётов и новых буферов
        let nw = ((from.0 as f64 + dx).round() as i32).clamp(MIN.0, (ow - mx).max(MIN.0)) / 8 * 8;
        let nh = ((from.1 as f64 + dy).round() as i32).clamp(MIN.1, (oh - my).max(MIN.1)) / 8 * 8;
        if let Some(w) = self.st.set.widget_mut(id) {
            if (w.w, w.h) == (nw, nh) && !w.auto {
                return;
            }
            w.w = nw;
            w.h = nh;
            if w.auto {
                w.auto = false;
                w.x = mx;
                w.y = my;
            }
        }
        self.sync_wallclock();
    }
}

#[cfg(test)]
mod tests {
    use crate::config::{Settings, Widget};

    #[test]
    fn old_big_clock_becomes_a_widget_once() {
        let mut s: Settings = serde_json::from_str(
            r#"{"fxV":1,"wclock":true,"wclockSize":"l","wclockSeconds":true,"widgets":[]}"#,
        )
        .unwrap();
        s.sanitize();
        let w: Vec<&Widget> = s.widgets.iter().filter(|w| w.kind == "wallclock").collect();
        assert_eq!(w.len(), 1);
        assert!(w[0].auto && w[0].seconds && w[0].size == "l");
        s.sanitize();
        assert_eq!(
            s.widgets.iter().filter(|w| w.kind == "wallclock").count(),
            1
        );
        assert!(!serde_json::to_string(&s).unwrap().contains("wclock"));
    }

    #[test]
    fn wide_frame_is_a_row_tall_frame_is_stacked() {
        let mut f = crate::font::Fonts::new();
        let w = Widget::new(1, "wallclock");
        let wide = super::lay(&w, &mut f, 900, 300);
        let tall = super::lay(&w, &mut f, 300, 600);
        assert!(!wide.stacked && tall.stacked);
        assert!(wide.face.px >= 96);
    }
}
