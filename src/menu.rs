// Пиксельное меню у курсора: меню трея (dbusmenu, по уровням), меню окна (свернуть,
// во весь экран, плавающим, поверх всех…), меню виджета в режиме расстановки.

use crate::app::{App, SKind, State};
use crate::font::{Fonts, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

#[derive(Clone, Debug, PartialEq)]
pub enum MAct {
    Win(u64, &'static str),
    Tray(String, String, i32),
    Widget(u32, &'static str, String),
    WidgetDel(u32),
    /// редактор виджетов: вид для «+»
    WidgetAdd(&'static str),
    Dock(&'static str, &'static str),
    /// смешанный трей: закрепить или открепить программу (ключ — popups::tray_key)
    TrayPin(String),
    /// список трея из островка: открыть программу, как щелчком по значку
    TrayOpen(String),
    /// рабочий стол: действие и его довесок (команда «открыть в»)
    Desk(&'static str, String),
}

#[derive(Clone, Debug, Default)]
pub struct MItem {
    pub label: String,
    pub icon: String,
    pub check: Option<bool>,
    pub enabled: bool,
    pub sep: bool,
    pub danger: bool,
    pub act: Option<MAct>,
    pub children: Vec<MItem>,
    /// заголовок раздела (не нажимается)
    pub head: bool,
    /// строка вариантов в ряд: подпись, действие, выбран ли
    pub chips: Vec<(String, MAct, bool)>,
    /// меню не закрывается после нажатия (настройки виджета: правишь — и сразу видно)
    pub keep: bool,
}

impl MItem {
    pub fn new(label: &str, icon: &str, act: MAct) -> MItem {
        MItem {
            label: label.into(),
            icon: icon.into(),
            enabled: true,
            act: Some(act),
            ..Default::default()
        }
    }
    pub fn sep() -> MItem {
        MItem {
            sep: true,
            ..Default::default()
        }
    }
    pub fn check(mut self, on: bool) -> MItem {
        self.check = Some(on);
        self
    }
    pub fn danger(mut self) -> MItem {
        self.danger = true;
        self
    }
    pub fn head(label: &str) -> MItem {
        MItem {
            label: label.into(),
            head: true,
            ..Default::default()
        }
    }
    /// строка вариантов: label слева, варианты — кнопками справа
    pub fn chips(label: &str, chips: Vec<(String, MAct, bool)>) -> MItem {
        MItem {
            label: label.into(),
            enabled: true,
            chips,
            keep: true,
            ..Default::default()
        }
    }
    pub fn keep(mut self) -> MItem {
        self.keep = true;
        self
    }
    pub fn sub(label: &str, icon: &str, children: Vec<MItem>) -> MItem {
        MItem {
            label: label.into(),
            icon: icon.into(),
            enabled: true,
            children,
            ..Default::default()
        }
    }
}

pub struct MenuState {
    pub output: String,
    pub x: i32,
    pub y: i32,
    /// y — низ меню (меню встаёт над точкой), а не верх
    pub above: bool,
    pub stack: Vec<(String, Vec<MItem>)>,
    pub cur: Option<usize>,
    /// смена уровня (список трея ↔ меню программы): рамка тянется от прежнего размера к новому
    pub from: Option<(i32, i32, std::time::Instant)>,
    /// размер последнего уровня — от него начнётся следующая смена
    pub last: Option<(i32, i32)>,
    /// меню настроек этого виджета: после правки пересобирается на месте
    pub widget: Option<u32>,
    /// панель настроек виджета (wpanel) вместо строк меню: снимок виджета — для размера
    pub panel: Option<crate::config::Widget>,
}

impl MenuState {
    pub fn new(output: &str, x: i32, y: i32, title: &str, items: Vec<MItem>) -> MenuState {
        MenuState {
            output: output.into(),
            x,
            y,
            above: false,
            stack: vec![(title.into(), items)],
            cur: None,
            from: None,
            last: None,
            widget: None,
            panel: None,
        }
    }
    fn top(&self) -> &(String, Vec<MItem>) {
        self.stack.last().unwrap()
    }
    /// строки меню: «назад» на подуровнях
    fn rows(&self) -> Vec<MItem> {
        let mut v = vec![];
        if self.stack.len() > 1 {
            v.push(MItem {
                label: "назад".into(),
                icon: "up".into(),
                enabled: true,
                ..Default::default()
            });
        }
        v.extend(self.top().1.iter().cloned());
        v
    }
}

const W_MIN: i32 = 230;

fn row_h(r: &MItem) -> i32 {
    if r.sep {
        7
    } else if r.head {
        20
    } else if !r.chips.is_empty() {
        26
    } else {
        22
    }
}

pub fn size(m: &MenuState, f: &mut Fonts) -> (i32, i32) {
    if let Some(w) = &m.panel {
        return crate::wpanel::size(w);
    }
    let rows = m.rows();
    let mut w = W_MIN;
    for r in &rows {
        let chips: i32 = r
            .chips
            .iter()
            .map(|c| f.width(PX, crate::i18n::tr(&c.0)) + 14 + 4)
            .sum();
        let lw = if r.chips.is_empty() {
            60
        } else {
            24 + chips + 16
        };
        w = w.max(f.width(PX, crate::i18n::tr(&r.label)) + lw);
    }
    let mut h = 8 + if m.top().0.is_empty() { 0 } else { 20 };
    for r in &rows {
        h += row_h(r);
    }
    (w.min(560) + 4, h + 4)
}

/// меню; возвращает, где ловить мышь (рамка во время смены уровня меньше поверхности)
pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) -> Option<R> {
    let t = ui.t;
    let Some(m) = &st.menu else { return None };
    if let (Some(id), Some(_)) = (m.widget, &m.panel) {
        return crate::wpanel::draw(ui, st, id, w, h);
    }
    // смена уровня: рамка тянется к размеру нового уровня, содержимое — по рамке
    let (w, h) = match m.from {
        Some((fw, fh, at)) => {
            let (tw, th) = size(m, ui.f);
            let dur = if st.set.anim() {
                170.0 * st.set.anim_speed.max(0.1)
            } else {
                0.0
            };
            let k = if dur == 0.0 {
                1.0
            } else {
                (at.elapsed().as_secs_f32() * 1000.0 / dur).min(1.0)
            };
            if k < 1.0 {
                ui.anim = true;
            }
            let e = 1.0 - (1.0 - k).powi(3);
            let lerp = |a: i32, b: i32| a + ((b - a) as f32 * e).round() as i32;
            (lerp(fw, tw).min(w), (lerp(fh, th) + 4).min(h))
        }
        None => (w, h),
    };
    let fr = R::new(0, 0, w - 4, h - 8);
    ui.cv.pxbox(fr, &BoxStyle::new(t.panel, t.red).shadow(4));
    ui.zone(fr, Act::Block, Cur::Default);
    ui.cv.push_clip(fr.inset(1));
    let mut y = 4;
    let title = &m.top().0;
    if !title.is_empty() {
        ui.text_in(PX, R::new(10, y, fr.w - 20, 20), title, t.red);
        if !m.above {
            ui.zone(R::new(1, y, fr.w - 2, 20), Act::MDrag, Cur::Grab);
        }
        y += 20;
    }
    for (i, it) in m.rows().iter().enumerate() {
        if it.sep {
            ui.cv.fill(R::new(8, y + 3, fr.w - 16, 1), t.border);
            y += 7;
            continue;
        }
        if it.head {
            ui.text_in(
                PX,
                R::new(10, y + 2, fr.w - 20, 18),
                &it.label,
                t.text_faint,
            );
            y += 20;
            continue;
        }
        if !it.chips.is_empty() {
            let r = R::new(4, y, fr.w - 8, 26);
            ui.text_in(PX, R::new(r.x + 6, r.y, r.w, r.h), &it.label, t.text);
            // варианты прижаты вправо
            let ws: Vec<i32> = it
                .chips
                .iter()
                .map(|c| ui.f.width(PX, crate::i18n::tr(&c.0)) + 14)
                .collect();
            let mut x = r.right() - 4 - ws.iter().map(|w| w + 4).sum::<i32>() + 4;
            for (j, (lab, _, on)) in it.chips.iter().enumerate() {
                let b = R::new(x, r.y + 3, ws[j], 20);
                let hov = ui.hover(b);
                let bg = if *on {
                    t.red
                } else if hov {
                    t.surface_hi
                } else {
                    t.code_bg
                };
                ui.cv
                    .pxbox(b, &BoxStyle::new(bg, if *on { t.red } else { t.border }));
                ui.text_center(
                    PX,
                    b,
                    lab,
                    if *on {
                        t.on_accent
                    } else if hov {
                        t.text_hi
                    } else {
                        t.text_dim
                    },
                );
                ui.zone(b, Act::MenuChip(i, j), Cur::Pointer);
                x += ws[j] + 4;
            }
            y += 26;
            continue;
        }
        let r = R::new(4, y, fr.w - 8, 22);
        let hov = it.enabled && (ui.hover(r) || m.cur == Some(i));
        if hov {
            ui.cv
                .fill(r, if it.danger { t.blood } else { t.surface_hi });
        }
        let ic = R::new(r.x + 6, r.y, 14, r.h);
        if let Some(on) = it.check {
            // флажок: квадрат с «лампочкой» (px.rs toggle)
            let b = R::new(ic.x + 1, r.cy() - 6, 12, 12);
            ui.cv.pxbox(b, &BoxStyle::new(t.code_bg, t.border));
            if on {
                ui.cv.fill(R::new(b.x + 3, b.y + 3, 6, 6), t.ember);
            }
        } else if let Some(t) = match &it.act {
            // программа из списка трея — её же значок, что в баре (файл, тема или картинка)
            Some(MAct::TrayOpen(svc)) => st.tray.iter().find(|t| t.service == *svc),
            _ => None,
        } {
            crate::bar::tray_icon(ui, t, ic.x - 1, r.cy() - 8, st.set.tray_pixel);
        } else if !it.icon.is_empty() {
            if crate::gfx::icon7(&it.icon).is_some() {
                ui.cv.icon_in(
                    &it.icon,
                    ic,
                    2,
                    if it.danger { t.ember } else { t.text_dim },
                );
            } else {
                let name = it.icon.clone();
                ui.app_icon(&name, ic.x - 1, r.cy() - 8, 16, 1.0);
            }
        }
        let c = if !it.enabled {
            t.text_faint
        } else if hov {
            t.text_hi
        } else {
            t.text
        };
        ui.text_in(PX, R::new(r.x + 28, r.y, r.w - 46, r.h), &it.label, c);
        if !it.children.is_empty() {
            ui.text_right(PX, R::new(r.x, r.y, r.w - 6, r.h), "▸", t.text_dim);
        }
        if it.enabled {
            ui.zone(
                r,
                if i == 0 && m.stack.len() > 1 {
                    Act::MenuBack
                } else {
                    Act::Menu(i)
                },
                Cur::Pointer,
            );
        }
        y += 22;
    }
    ui.cv.pop_clip();
    Some(R::new(0, 0, w, h + 4))
}

impl App {
    pub fn menu_pick(&mut self, i: usize) {
        let Some(m) = self.st.menu.as_mut() else {
            return;
        };
        let rows = m.rows();
        let Some(it) = rows.get(i).cloned() else {
            return;
        };
        if m.stack.len() > 1 && i == 0 {
            m.stack.pop();
            m.cur = None;
            self.resize_menu();
            return;
        }
        if !it.children.is_empty() {
            m.stack.push((it.label.clone(), it.children.clone()));
            m.cur = None;
            self.resize_menu();
            return;
        }
        let act = it.act.clone();
        if it.keep {
            if let Some(a) = act {
                self.menu_act(a);
            }
            self.menu_refresh();
            return;
        }
        self.close_menu();
        if let Some(a) = act {
            self.menu_act(a);
        }
    }

    pub fn menu_chip(&mut self, i: usize, j: usize) {
        let Some(m) = self.st.menu.as_ref() else {
            return;
        };
        let Some(a) = m
            .rows()
            .get(i)
            .and_then(|it| it.chips.get(j))
            .map(|c| c.1.clone())
        else {
            return;
        };
        self.menu_act(a);
        self.menu_refresh();
    }

    /// меню настроек виджета: пересобрать пункты после правки (и подогнать размер)
    pub fn menu_refresh(&mut self) {
        let Some(id) = self.st.menu.as_ref().and_then(|m| m.widget) else {
            return;
        };
        let Some(w) = self.st.set.widgets.iter().find(|w| w.id == id).cloned() else {
            self.close_menu();
            return;
        };
        if let Some(m) = self.st.menu.as_mut() {
            if m.panel.is_some() {
                m.panel = Some(w);
            } else if let Some(top) = m.stack.last_mut() {
                top.1 = crate::widgets::widget_menu(&w);
            }
        }
        self.resize_menu();
        self.dirty_where(|k| *k == SKind::Menu);
    }

    fn resize_menu(&mut self) {
        let anim = self.st.set.anim();
        let Some(m) = self.st.menu.as_mut() else {
            return;
        };
        let (w, h) = size(m, &mut self.res.fonts);
        // плавно — только вниз и вправо (меню над точкой растёт вверх: ему пришлось бы ехать)
        let smooth = anim && !m.above;
        let prev = m.last.unwrap_or((w, h));
        m.last = Some((w, h));
        m.from = smooth.then(|| (prev.0, prev.1, std::time::Instant::now()));
        for s in self.surfs.values_mut() {
            if s.kind == SKind::Menu && !s.closing {
                // поверхность — под больший из двух: рамка тянется внутри, без пересоздания
                let (w, h) = if smooth {
                    (w.max(s.w), h.max(s.h - 4))
                } else {
                    (w, h)
                };
                s.layer.set_size(w as u32, (h + 4) as u32);
                s.layer.commit();
                s.dirty = true;
            }
        }
    }

    pub fn menu_act(&mut self, a: MAct) {
        match a {
            MAct::WidgetAdd(k) => {
                // выбор вида в редакторе: его добавит «+»
                self.st.add_kind = k;
                self.dirty(&crate::app::SKind::EditBar);
            }
            MAct::Win(id, op) => self.window_op(id, op),
            MAct::Tray(svc, path, item) => {
                crate::dbus::tray_menu_click(&svc, &path, item);
                // пункт выбран из меню во всплывашке трея — закрыть и её
                if self.st.popup_is("tray") {
                    self.close_popup();
                }
            }
            MAct::Widget(id, "layer", kind) => {
                // одни часы, два слоя: над обоями (виджет) или за объектом обоев (одни на экран —
                // прежние «за объектом» уходят наверх, туда же, где стояли)
                let wc_rect = self.st.wclock.rect;
                let wc_cur = crate::wallclock::widget(&self.st).map(|w| w.id);
                // рамка этих часов на экране: их виджет, а поверхность обоев — только если она их
                let cur = self
                    .surfs
                    .values()
                    .find(|o| !o.closing && o.kind == SKind::Widget(id))
                    .or_else(|| {
                        self.surfs.values().find(|o| {
                            !o.closing && o.kind == SKind::WallClock && wc_cur == Some(id)
                        })
                    })
                    .map(crate::widgets::visible_rect);
                let fonts = &mut self.res.wfonts;
                if kind == "wallclock" {
                    for w in self
                        .st
                        .set
                        .widgets
                        .iter_mut()
                        .filter(|w| w.kind == "wallclock" && w.id != id)
                    {
                        w.kind = "clock".into();
                        w.auto = false;
                        // те, что сейчас видны за объектом (и стояли «само», x = y = -1), встают
                        // наверху там же и того же размера
                        if wc_cur == Some(w.id) && wc_rect.w > 1 {
                            w.x = wc_rect.x;
                            w.y = wc_rect.y;
                            let (a, b) = crate::widgets::size_of(w, fonts);
                            if (a - 4, b - 4 - crate::widgets::RISE) != (wc_rect.w, wc_rect.h) {
                                w.w = wc_rect.w;
                                w.h = wc_rect.h;
                            }
                        }
                    }
                }
                // часы остаются где стояли и того же размера. Подложку (frame) не трогаем: часы за
                // объектом рисуются без неё и так, а наверху она снова нужна
                if let Some(w) = self.st.set.widget_mut(id) {
                    if w.kind != kind {
                        w.auto = false;
                        w.kind = kind;
                        if let Some(r) = cur {
                            w.x = r.x;
                            w.y = r.y;
                            // по содержимому у нового слоя выйдет другой размер (минимумы разные) —
                            // закрепить прежний
                            let got = if w.kind == "wallclock" {
                                crate::wallclock::frame_size(w, fonts)
                            } else {
                                let (a, b) = crate::widgets::size_of(w, fonts);
                                (a - 4, b - 4 - crate::widgets::RISE)
                            };
                            if got != (r.w, r.h) {
                                w.w = r.w;
                                w.h = r.h;
                            }
                        }
                    }
                }
                self.settings_changed();
                // смена слоя — без анимаций: новая поверхность — сразу целиком, будто часы и не
                // исчезали; прежняя держит свой кадр, пока новая не нарисуется (render.rs, holds)
                let past = std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(10))
                    .unwrap_or_else(std::time::Instant::now);
                for o in self.surfs.values_mut() {
                    if o.fresh && (o.kind == SKind::Widget(id) || o.kind == SKind::WallClock) {
                        o.fresh = false;
                        o.born = past;
                    }
                }
                self.dirty(&SKind::EditGrid);
            }
            MAct::Widget(id, "hex_focus", _) => {
                if let Some(w) = self.st.set.widget_mut(id) {
                    if w.color.starts_with('#') && self.st.w_hex.text.is_empty() {
                        self.st.w_hex.set(&w.color);
                    }
                }
                self.st.field_focus = Some("w_hex");
                self.dirty(&SKind::Menu);
            }
            MAct::Widget(id, "hex_apply", _) => {
                self.apply_widget_hex(id, true);
            }
            MAct::Widget(id, "contrast", _) => {
                let def = self.st.set.widget_contrast;
                if let Some(w) = self.st.set.widget_mut(id) {
                    let cur = w.contrast.unwrap_or(def);
                    w.contrast = Some(!cur);
                }
                self.settings_changed();
            }
            MAct::Widget(id, "dup", _) => {
                let s = &mut self.st.set;
                if let Some(mut w) = s.widgets.iter().find(|w| w.id == id).cloned() {
                    w.id = s.next_widget_id();
                    w.x += 24;
                    w.y += 24;
                    w.auto = false;
                    s.widgets.push(w);
                }
                self.close_menu();
                self.settings_changed();
            }
            MAct::Widget(id, key, val) => {
                if key == "color" {
                    self.st.field_focus = None;
                    if !val.starts_with('#') {
                        self.st.w_hex.wipe();
                    }
                }
                if let Some(w) = self.st.set.widget_mut(id) {
                    crate::widgets::set_opt(w, key, &val);
                }
                self.settings_changed();
            }
            MAct::Dock(id, op) => self.dock_op(id, op),
            MAct::Desk(op, arg) => self.desk_op(op, arg),
            MAct::TrayOpen(svc) => {
                if let Some(it) = self.st.tray.iter().find(|t| t.service == svc) {
                    crate::dbus::tray_call(&it.bus.clone(), &it.path.clone(), "Activate", 0, 0);
                }
            }
            MAct::TrayPin(key) => {
                let p = &mut self.st.set.tray_pinned;
                match p.iter().position(|x| *x == key) {
                    Some(i) => {
                        p.remove(i);
                    }
                    None => p.push(key),
                }
                self.settings_changed();
                if self.st.popup_is("tray") {
                    self.resize_popup();
                    self.dirty(&SKind::Popup);
                }
            }
            MAct::WidgetDel(id) => {
                self.st.set.widgets.retain(|w| w.id != id);
                self.settings_changed();
            }
        }
    }

    fn apply_widget_hex(&mut self, id: u32, close_focus: bool) {
        let mut h = self.st.w_hex.text.trim().to_string();
        if !h.starts_with('#') {
            h.insert(0, '#');
        }
        if crate::theme::parse_hex(&h).is_some() {
            if let Some(w) = self.st.set.widget_mut(id) {
                w.color = h.clone();
            }
            self.st.w_hex.set(&h);
            if close_focus {
                self.st.field_focus = None;
            }
            self.settings_changed();
            self.menu_refresh();
        } else if close_focus {
            self.st.field_focus = None;
            self.dirty(&SKind::Menu);
        }
    }

    pub fn menu_key(&mut self, e: &KeyEvent) {
        if self.st.field_focus == Some("w_hex") {
            if let Some(id) = self.st.menu.as_ref().and_then(|m| m.widget) {
                match e.keysym {
                    Keysym::Escape => {
                        self.st.field_focus = None;
                        self.dirty(&SKind::Menu);
                    }
                    Keysym::Return | Keysym::KP_Enter => {
                        self.apply_widget_hex(id, true);
                    }
                    _ if Self::edit_field(&mut self.st.w_hex, e, &self.mods) => {
                        let raw = self.st.w_hex.text.trim().trim_start_matches('#');
                        if raw.len() == 6 && raw.chars().all(|c| c.is_ascii_hexdigit()) {
                            self.apply_widget_hex(id, false);
                        } else {
                            self.dirty(&SKind::Menu);
                        }
                    }
                    _ => {}
                }
                return;
            }
        }
        let Some(m) = self.st.menu.as_mut() else {
            return;
        };
        let rows = m.rows();
        let n = rows.len();
        let ok = |i: usize| !rows[i].sep && rows[i].enabled;
        match e.keysym {
            Keysym::Escape => self.close_menu(),
            Keysym::Down | Keysym::Up => {
                let mut i = m
                    .cur
                    .unwrap_or(if e.keysym == Keysym::Down { n - 1 } else { 0 });
                for _ in 0..n {
                    i = if e.keysym == Keysym::Down {
                        (i + 1) % n
                    } else {
                        (i + n - 1) % n
                    };
                    if ok(i) {
                        break;
                    }
                }
                m.cur = Some(i);
            }
            Keysym::Return | Keysym::KP_Enter | Keysym::Right => {
                if let Some(c) = m.cur {
                    self.menu_pick(c);
                }
            }
            Keysym::Left | Keysym::BackSpace => {
                if m.stack.len() > 1 {
                    m.stack.pop();
                    m.cur = None;
                    self.resize_menu();
                }
            }
            _ => {}
        }
        self.dirty(&SKind::Menu);
    }

    /// меню окна у курсора (ПКМ по окну в баре или по заголовку)
    pub fn open_window_menu(&mut self, id: u64, out: &str, x: i32, y: i32) {
        let Some(w) = self.st.wm.win(id).cloned() else {
            return;
        };
        let min = self.st.wm.is_min(&w);
        let mut items = vec![
            MItem::new(
                if min {
                    "вернуть"
                } else {
                    "свернуть"
                },
                if min { "up" } else { "min" },
                MAct::Win(id, "minimize"),
            ),
            MItem::new("развернуть", "max", MAct::Win(id, "maximize")),
            MItem::new("во весь экран", "max", MAct::Win(id, "fullscreen")),
            MItem::new(
                if w.floating {
                    "в ленту"
                } else {
                    "плавающим"
                },
                if w.floating { "tile" } else { "float" },
                MAct::Win(id, "float"),
            ),
            MItem::new("по центру", "grid", MAct::Win(id, "center")),
        ];
        // на другой стол
        let mut wsm = vec![];
        for ws in self.st.wm.ws.iter().filter(|x| x.output == out) {
            let name = ws
                .name
                .clone()
                .unwrap_or_else(|| crate::tf!("стол {}", "workspace {}", ws.idx));
            wsm.push(MItem::new(
                &name,
                "right",
                MAct::Win(id, Box::leak(format!("ws{}", ws.id).into_boxed_str())),
            ));
        }
        if !wsm.is_empty() {
            items.push(MItem::sub("на стол", "right", wsm));
        }
        items.push(MItem::sep());
        items.push(MItem::new("закрыть", "close", MAct::Win(id, "close")).danger());
        let title = if w.app_id.is_empty() {
            w.title.clone()
        } else {
            w.app_id.clone()
        };
        self.close_popup();
        self.open_menu(MenuState::new(out, x, y, &title, items));
    }

    pub fn window_op(&mut self, id: u64, op: &str) {
        use crate::wm::Do;
        let n = &mut self.st.wm;
        match op {
            "minimize" => n.toggle_minimize(id),
            "maximize" => n.act(Do::Maximize {
                id,
                floating: n.win(id).map(|w| w.floating).unwrap_or(false),
            }),
            "fullscreen" => n.act(Do::Fullscreen(id)),
            "float" => n.act(Do::ToggleFloat(id)),
            "center" => n.act(Do::Center(id)),
            "close" => n.close_window(id),
            "focus" => {
                if n.win(id).map(|w| n.is_min(w)).unwrap_or(false) {
                    n.restore(id);
                } else {
                    n.focus(id);
                }
            }
            // ws<id стола>
            o if o.starts_with("ws") => {
                if let Some(ws) = o[2..]
                    .parse::<u64>()
                    .ok()
                    .and_then(|w| n.ws.iter().find(|x| x.id == w))
                    .cloned()
                {
                    n.act(Do::MoveToWs(id, ws));
                }
            }
            _ => {}
        }
    }

    /// строка i открытого меню — программа из списка трея (островок): её служба
    pub fn menu_tray_svc(&self, i: usize) -> Option<String> {
        match self.st.menu.as_ref()?.rows().get(i)?.act.as_ref()? {
            MAct::TrayOpen(svc) => Some(svc.clone()),
            _ => None,
        }
    }

    pub fn open_tray_menu(&mut self, svc: &str, items: Vec<MItem>) {
        if items.is_empty() {
            return;
        }
        // из списка трея: подуровнем того же меню
        if self.tray_sub.take().as_deref() == Some(svc) && self.st.menu.is_some() {
            let it = self.st.tray.iter().find(|t| t.service == svc);
            let title = it
                .map(|t| crate::popups::tray_name(&self.st, t))
                .unwrap_or_default();
            let mut sub = items.clone();
            // смешанный трей: «Закрепить» — сразу под «назад», программа встанет в полосу значком
            if let (Some(t), "hybrid") = (it, self.st.set.tray_mode.as_str()) {
                let key = crate::popups::tray_key(t);
                let pinned = self.st.set.tray_pinned.contains(&key);
                sub.insert(
                    0,
                    MItem::new(
                        if pinned {
                            "Открепить"
                        } else {
                            "Закрепить"
                        },
                        "pin",
                        MAct::TrayPin(key),
                    ),
                );
                sub.insert(1, MItem::sep());
            }
            if let Some(m) = self.st.menu.as_mut() {
                m.stack.push((title, sub));
                m.cur = None;
                self.resize_menu();
                self.dirty(&SKind::Menu);
                return;
            }
        }
        let (out, x, y, above) = self.tray_anchor.clone().unwrap_or_else(|| {
            let out = self.focus_out();
            // бар снизу — меню встанет над ним (open_menu прижимает к нему)
            let y = if crate::bar::low(&self.st.set) {
                i32::MAX / 2
            } else {
                self.bar_bottom(&out) + 2
            };
            (out, 100, y, false)
        });
        let it = self.st.tray.iter().find(|t| t.service == svc);
        let title = it
            .map(|t| crate::popups::tray_name(&self.st, t))
            .unwrap_or_default();
        let mut items = items;
        // смешанный трей: закрепить в баре или убрать под стрелку
        if let (Some(t), "hybrid") = (it, self.st.set.tray_mode.as_str()) {
            let key = crate::popups::tray_key(t);
            let pinned = self.st.set.tray_pinned.contains(&key);
            items.push(MItem::sep());
            items.push(MItem::new(
                if pinned {
                    "Открепить"
                } else {
                    "Закрепить"
                },
                "pin",
                MAct::TrayPin(key),
            ));
        }
        let mut m = MenuState::new(&out, x, y, &title, items);
        m.above = above;
        self.open_menu(m);
    }
}
