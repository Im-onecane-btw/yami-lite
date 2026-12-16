// Вкладка «панель управления»: живое превью панели с пятью местами под плитки и полка
// остальных плиток. Плитки таскаются: с полки на место (старая уходит на полку), между
// местами (меняются), с места на полку (убрать, если она не последняя). Ниже — страницы
// ленты, ползунки и что показывать на главной странице.

use crate::app::{App, State};
use crate::control::{tile_face, MAX_TILES, SLIDERS, TABS, TILES};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::settings::title;
use crate::ui::{Act, Cur, Ui};
use std::cell::{Cell, RefCell};

/// перетаскивание плиток во вкладке
#[derive(Default)]
pub struct CtlEd {
    pub drag: Option<CDrag>,
    /// места в превью (по порядку) и полка — по последнему кадру, для попадания
    pub slots: RefCell<Vec<R>>,
    pub shelf: Cell<R>,
}

pub struct CDrag {
    /// откуда: номер места или с полки
    pub from: Option<usize>,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub off: (i32, i32),
}

const SIDE: i32 = 52;
const GAP: i32 = 10;

fn tile_of(k: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    TILES.iter().find(|t| t.0 == k)
}

/// превью панели: лента, часы, полоса с ползунками и местами под плитки; низ превью
fn preview(ui: &mut Ui, st: &State, b: R) -> i32 {
    let t = ui.t;
    let s = &st.set;
    let ed = &st.ctl_ed;
    let drag = ed.drag.as_ref();
    let frame = R::new(b.x, b.y, b.w, 250);
    ui.cv.pxbox(frame, &BoxStyle::new(t.panel, t.border).bevel(true));
    // лента страниц
    let pages = crate::control::pages(s);
    let rail = R::new(frame.x + 8, frame.y + 8, 26, frame.h - 16);
    let n = pages.len() as i32;
    let cell = ((rail.h - (n - 1) * 4) / n.max(1)).min(24);
    for (i, (k, icon, _)) in pages.into_iter().enumerate() {
        let c = R::new(rail.x, rail.y + i as i32 * (cell + 4), rail.w, cell);
        if *k == "control" {
            ui.cv.pxbox(c, &BoxStyle::new(t.red, t.ember).bevel(true));
        }
        ui.cv.icon(
            icon,
            c.x + (c.w - 7) / 2,
            c.y + (c.h - 7) / 2,
            1,
            if *k == "control" { t.on_accent } else { t.text_dim },
        );
    }
    ui.cv
        .fill(R::new(rail.right() + 4, rail.y, 1, rail.h), t.border);
    let body = R::new(rail.right() + 12, frame.y + 8, frame.right() - rail.right() - 20, frame.h - 16);
    // часы
    let strip_h = SIDE + 16;
    let card = R::new(body.x, body.y, body.w, body.h - strip_h - 8);
    ui.cv.pxbox(card, &BoxStyle::new(t.code_bg, t.border));
    let tm = crate::clock::local_now();
    let face = crate::font::px(32);
    let time = hikari_px::time::hm(&tm, s.control_seconds);
    ui.text(face, card.x + 12, card.y + 10, &time, t.text_hi);
    if s.control_date {
        let date = crate::tf!(
            "{}, {} {}",
            "{}, {} {}",
            crate::i18n::tr(crate::clock::RU_DAY_FULL[tm.wday as usize]),
            tm.day,
            crate::i18n::tr(crate::clock::RU_MON[(tm.mon - 1) as usize])
        );
        let ly = card.y + 14 + ui.f.line(face);
        ui.text_in(PX, R::new(card.x + 12, ly, card.w - 24, 16), &date, t.text);
    }
    if s.control_uptime {
        ui.text_in(PX, R::new(card.x + 12, card.bottom() - 24, 160, 16), "uptime", t.text_dim);
    }
    if s.control_coffee {
        let c = R::new(card.right() - 86, card.bottom() - 30, 78, 22);
        ui.cv.pxbox(c, &BoxStyle::new(t.surface, t.border));
        ui.text_center(PX, c, "кофеин", t.text);
    }
    ui.cv.icon("gear", card.right() - 22, card.y + 10, 2, t.text);
    // полоса: ползунки и места
    let strip = R::new(body.x, card.bottom() + 8, body.w, strip_h);
    ui.cv.pxbox(strip, &BoxStyle::new(t.surface.alpha(0.6), t.border));
    let slots_w = MAX_TILES as i32 * SIDE + (MAX_TILES as i32 - 1) * GAP;
    let x0 = strip.right() - 8 - slots_w;
    let sl: Vec<&(&str, &str)> = s
        .control_sliders
        .iter()
        .filter_map(|k| SLIDERS.iter().find(|x| x.0 == k))
        .collect();
    if !sl.is_empty() {
        let sw = x0 - GAP - strip.x - 8;
        let n = sl.len() as i32;
        let sh = ((strip.h - 16 - (n - 1) * 6) / n).clamp(12, 26);
        let mut y = strip.y + (strip.h - (n * sh + (n - 1) * 6)) / 2;
        for (k, _) in sl {
            let r = R::new(strip.x + 8, y, sw, sh);
            ui.cv.pxbox(r, &BoxStyle::new(t.surface, t.border).bevel(true));
            ui.cv
                .fill(R::new(r.x + 2, r.y + 2, (r.w - 4) * 3 / 5, r.h - 4), t.red);
            let icon = match *k {
                "vol" => "speaker",
                "mic" => "mic",
                _ => "sun",
            };
            ui.cv.icon(icon, r.x + 8, r.y + (r.h - 7) / 2, 1, t.on_accent);
            y += sh + 6;
        }
    }
    // места: плитки без той, что в руке
    let mut rects = vec![];
    for i in 0..MAX_TILES {
        let r = R::new(x0 + i as i32 * (SIDE + GAP), strip.y + 8, SIDE, SIDE);
        rects.push(r);
        let k = s.control_tiles.get(i).filter(|_| drag.and_then(|d| d.from) != Some(i));
        let hot = drag.is_some() && ui.hover(r);
        match k.and_then(|k| tile_of(k)) {
            Some((k, name, icon)) => {
                tile_face(ui, st, r, k, name, icon);
                if hot {
                    ui.cv.outline(r, t.ember, 2);
                }
                ui.zone(r, Act::SCtlDrag(Some(i), k), Cur::Grab);
            }
            None => ui.cv.ants(r, if hot { t.ember } else { t.border }, 2, 0),
        }
    }
    *ed.slots.borrow_mut() = rects;
    frame.bottom()
}

pub(crate) fn tab_control(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let ed = &st.ctl_ed;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "панель управления");
    ui.text_in(
        PX,
        R::new(b.x, y - 6, b.w, 18),
        "открывается правым щелчком по бару · плитки тащите мышью",
        t.text_faint,
    );
    y += 18;
    y = preview(ui, st, R::new(b.x, y, b.w, 0)) + 14;

    // полка: плитки, которых нет в панели
    y = title(ui, b.x, y, b.w, "плитки");
    let shelf_list: Vec<&(&str, &str, &str)> = TILES
        .iter()
        .filter(|x| !s.control_tiles.iter().any(|k| k == x.0))
        .collect();
    let per_row = ((b.w + GAP) / (SIDE + 30 + GAP)).max(1);
    let rows = (shelf_list.len() as i32 + per_row - 1) / per_row;
    let shelf = R::new(b.x, y, b.w, rows.max(1) * (SIDE + 30) + 12);
    let over = ed.drag.as_ref().is_some_and(|d| d.from.is_some()) && ui.hover(shelf);
    ui.cv.pxbox(
        shelf,
        &BoxStyle::new(t.code_bg, if over { t.red } else { t.border }),
    );
    ed.shelf.set(shelf);
    if shelf_list.is_empty() {
        ui.text_in(
            PX,
            R::new(shelf.x + 12, shelf.y + 6, shelf.w - 24, 18),
            "все плитки уже в панели",
            t.text_faint,
        );
    }
    let cw = SIDE + 30;
    for (i, (k, name, icon)) in shelf_list.into_iter().enumerate() {
        let (c, r) = (i as i32 % per_row, i as i32 / per_row);
        let cell = R::new(shelf.x + 8 + c * (cw + GAP), shelf.y + 6 + r * (SIDE + 30), cw, SIDE + 26);
        if ed.drag.as_ref().is_some_and(|d| d.from.is_none() && d.name == *k) {
            continue;
        }
        let tr = R::new(cell.x + (cw - SIDE) / 2, cell.y, SIDE, SIDE);
        tile_face(ui, st, tr, k, name, icon);
        ui.text_center(
            crate::font::px(12),
            R::new(cell.x - 4, tr.bottom() + 2, cell.w + 8, 18),
            name,
            t.text_dim,
        );
        ui.zone(tr, Act::SCtlDrag(None, k), Cur::Grab);
    }
    y = shelf.bottom() + 16;

    // какие страницы в ленте
    y = title(ui, b.x, y, b.w, "страницы");
    let third = (b.w - 40) / 3;
    let mut i = 0;
    for (k, _, label) in TABS.iter().filter(|x| x.0 != "control") {
        let on = s.control_pages.iter().any(|p| p == k);
        ui.toggle(
            R::new(b.x + (i % 3) * (third + 20), y + (i / 3) * 32, third, 26),
            label,
            "",
            on,
            Act::SCtlPage(k),
        );
        i += 1;
    }
    y += (i + 2) / 3 * 32 + 8;

    // ползунки и главная страница
    y = title(ui, b.x, y, b.w, "ползунки");
    for (i, (k, label)) in SLIDERS.iter().enumerate() {
        let on = s.control_sliders.iter().any(|p| p == k);
        ui.toggle(
            R::new(b.x + i as i32 * (third + 20), y, third, 26),
            label,
            "",
            on,
            Act::SCtlSlider(k),
        );
    }
    y += 40;
    y = title(ui, b.x, y, b.w, "главная страница");
    ui.toggle(R::new(lx, y, half, 26), "секунды", "", s.control_seconds, Act::SBool("control_seconds"));
    ui.toggle(R::new(rx, y, half, 26), "дата", "", s.control_date, Act::SBool("control_date"));
    y += 34;
    ui.toggle(R::new(lx, y, half, 26), "uptime", "", s.control_uptime, Act::SBool("control_uptime"));
    ui.toggle(R::new(rx, y, half, 26), "кнопка «кофеин»", "", s.control_coffee, Act::SBool("control_coffee"));

    // плитка в руке — поверх всего
    if let Some(d) = ed.drag.as_ref() {
        if let Some((k, name, icon)) = tile_of(&d.name) {
            let r = R::new(d.x - d.off.0, d.y - d.off.1, SIDE, SIDE);
            tile_face(ui, st, r, k, name, icon);
            ui.cv.outline(r, t.ember, 2);
        }
    }
}

impl App {
    /// тащим плитку: запомнить, откуда и что, дальше — только место под курсором
    pub fn ctl_drag(&mut self, a: &Act, zone: R, press: (f64, f64), x: f64, y: f64) {
        let (x, y) = (x as i32, y as i32);
        if self.st.ctl_ed.drag.is_none() {
            let Act::SCtlDrag(from, name) = a else { return };
            let off = (press.0 as i32 - zone.x, press.1 as i32 - zone.y);
            self.st.ctl_ed.drag = Some(CDrag {
                from: *from,
                name: name.to_string(),
                x,
                y,
                off,
            });
        }
        if let Some(d) = self.st.ctl_ed.drag.as_mut() {
            (d.x, d.y) = (x, y);
        }
        self.dirty_panels();
    }

    /// отпустили: на место — поставить или поменять, на полку — убрать, мимо — ничего
    pub fn ctl_drop(&mut self) {
        let Some(d) = self.st.ctl_ed.drag.take() else {
            return;
        };
        let (x, y) = (d.x as f64, d.y as f64);
        let slot = self
            .st
            .ctl_ed
            .slots
            .borrow()
            .iter()
            .position(|r| r.contains(x, y));
        let on_shelf = self.st.ctl_ed.shelf.get().contains(x, y);
        let l = &mut self.st.set.control_tiles;
        let mut changed = false;
        match (d.from, slot) {
            // между местами: поменять (на пустое — в конец)
            (Some(f), Some(to)) if f != to && f < l.len() => {
                if to < l.len() {
                    l.swap(f, to);
                } else {
                    let k = l.remove(f);
                    l.push(k);
                }
                changed = true;
            }
            // с места на полку: убрать, если не последняя
            (Some(f), None) if on_shelf && f < l.len() && l.len() > 1 => {
                l.remove(f);
                changed = true;
            }
            // с полки на место: заменить (старая уходит на полку) или добавить
            (None, Some(to)) => {
                if to < l.len() {
                    l[to] = d.name;
                } else if l.len() < MAX_TILES {
                    l.push(d.name);
                }
                changed = true;
            }
            _ => {}
        }
        if changed {
            self.settings_changed();
        }
        self.dirty_panels();
    }
}
