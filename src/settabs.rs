// Настройки: рисование простых вкладок (цвет, виджеты, вид, система, уведомления, док,
// о программе). Вкладки побольше — в своих файлах (bartab, games, wall); клики — setclick.rs.

use crate::app::State;
use crate::font::PX;
use crate::gfx::{BoxStyle, C, R};
use crate::settings::{num_btn, opt_btn, title};
use crate::theme::{parse_hex, PRESETS, WHITE};
use crate::ui::{Act, Cur, Tone, Ui};
use crate::widgets::{self, name_of, KINDS, SOURCES};

pub(crate) fn tab_color(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    // три раздела: палитра, свои темы (#8), программы в цветах палитры (#17)
    // кнопки разделов справа налево, каждая по своей надписи (по-английски она короче)
    let mut x = b.right();
    for (i, (name, icon, act)) in [
        ("палитра", "drop", "color_page_pal"),
        ("темы", "grid", "color_page_themes"),
        ("программы", "term", "color_page_apps"),
    ]
    .into_iter()
    .enumerate()
    .rev()
    {
        let bw = ui.w(PX, name) + 36;
        x -= bw;
        ui.button(
            R::new(x, b.y - 3, bw, 22),
            name,
            icon,
            Tone::Ghost,
            st.color_page == i as u8,
            true,
            Act::SCycle(act),
        );
        x -= 6;
    }
    let tw = x - b.x - 6;
    match st.color_page {
        1 => return crate::themetab::tab(ui, st, b, tw),
        2 => return app_themes(ui, st, b, tw),
        _ => {}
    }
    let mut y = title(
        ui,
        b.x,
        b.y,
        tw,
        "палитра — шелл и выбранные программы сразу",
    );
    let cw = (b.w - 6 * 8) / 7;
    for (i, p) in PRESETS.iter().enumerate() {
        let r = R::new(b.x + i as i32 * (cw + 8), y, cw, 64);
        let sel = s.accent.is_empty() && s.palette == p.id;
        let hov = ui.hover(r);
        ui.cv.pxbox(
            r,
            &BoxStyle::new(
                if sel { t.selection } else { t.surface },
                if sel {
                    t.ember
                } else if hov {
                    t.red
                } else {
                    t.border
                },
            )
            .bevel(true)
            .shadow(2),
        );
        let sw = R::new(r.x + 8, r.y + 8, r.w - 16, 26);
        let c = C(0xff000000 | p.accent);
        ui.cv
            .pxbox(sw, &BoxStyle::new(c, c.lerp(WHITE, 0.3)).bevel(true));
        ui.text_center(
            PX,
            R::new(r.x, r.y + 38, r.w, 22),
            p.name,
            if sel { t.text_hi } else { t.text_dim },
        );
        ui.zone(r, Act::SPreset(i), Cur::Pointer);
    }
    y += 76;
    // палитра из обоев (#26): акцент из картинки, от него фон, панели, рамки и 16 цветов терминала;
    // та же галочка, что во вкладке «обои», пресет её снимает
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "палитра из обоев",
        "акцент из картинки, с новыми обоями — заново",
        s.wall_accent,
        Act::SWall("accent"),
    );
    y += 50;
    // цвета обоев по весу: щелчок — этот акцент (и тот же номер на следующих обоях); справа — второй
    if !st.wall_cands.is_empty() {
        ui.text_in(PX, R::new(b.x, y, 150, 30), "цвета обоев", t.text_dim);
        let pick = (s.wall_pick as usize).min(st.wall_cands.len() - 1);
        for (i, c) in st.wall_cands.iter().enumerate() {
            let r = R::new(b.x + 150 + i as i32 * 44, y, 36, 30);
            let sel = s.wall_accent && i == pick;
            let hov = ui.hover(r);
            let cc = C(0xff000000 | c);
            ui.cv.pxbox(
                r,
                &BoxStyle::new(
                    cc,
                    if sel {
                        t.text_hi
                    } else if hov {
                        t.red
                    } else {
                        t.border
                    },
                )
                .bevel(true),
            );
            if sel {
                ui.cv
                    .fill(R::new(r.x + 4, r.bottom() - 6, r.w - 8, 2), t.text_hi);
            }
            ui.zone(r, Act::SWallPick(i), Cur::Pointer);
        }
        let x2 = b.x + 150 + 5 * 44 + 20;
        ui.text_in(PX, R::new(x2, y, 80, 30), "второй", t.text_dim);
        let c2 = t.accent2;
        ui.cv.pxbox(
            R::new(x2 + 70, y, 36, 30),
            &BoxStyle::new(c2, t.border).bevel(true),
        );
        y += 42;
    }
    y = title(ui, b.x, y, b.w, "свой цвет");
    let ok = parse_hex(&st.hex.text).is_some();
    let focused = st.field_focus == Some("hex");
    ui.field(
        R::new(b.x, y, 200, 30),
        &st.hex,
        "#rrggbb",
        focused,
        false,
        Act::SField("hex"),
    );
    if let Some(h) = parse_hex(&st.hex.text) {
        let c = C(0xff000000 | h);
        ui.cv.pxbox(
            R::new(b.x + 210, y, 30, 30),
            &BoxStyle::new(c, t.border).bevel(true),
        );
    }
    ui.button(
        R::new(b.x + 250, y + 2, 110, 26),
        "применить",
        "check",
        Tone::Primary,
        false,
        ok,
        Act::SCycle("hex_apply"),
    );
    ui.text_in(
        PX,
        R::new(b.x + 370, y, b.w - 370, 30),
        if s.wall_accent {
            "сейчас: из обоев"
        } else if s.accent.is_empty() {
            "сейчас: пресет"
        } else {
            "сейчас: свой"
        },
        t.text_faint,
    );
    y += 46;
    y = title(ui, b.x, y, b.w, "оттенки");
    // по два ползунка в ряд: цвет фона слева, прозрачность справа
    let hw = (b.w - 24) / 2;
    let (lx, rx) = (b.x, b.x + hw + 24);
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    ui.slider(
        R::new(lx, y, hw, 40),
        "насыщенность фона",
        s.tint / 2.0,
        &format!("{:.1}", s.tint),
        12,
        Act::SSlider("tint", 0.0, 2.0, 20),
    );
    ui.slider(
        R::new(rx, y, hw, 40),
        "плотность панелей",
        (s.glass - 0.15) / 0.85,
        &pct(s.glass),
        12,
        Act::SSlider("glass", 0.15, 1.0, 17),
    );
    y += 50;
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "без прозрачности",
        "панели, док и буфер сплошные — для компоновщиков без размытия",
        s.opaque,
        Act::SBool("opaque"),
    );
    y += 50;
    ui.slider(
        R::new(lx, y, hw, 40),
        "яркость панелей",
        s.lift,
        &pct(s.lift),
        12,
        Act::SSlider("lift", 0.0, 1.0, 20),
    );
    ui.slider(
        R::new(rx, y, hw, 40),
        "карточки и графики",
        (s.inner - 0.2) / 0.8,
        &pct(s.inner),
        12,
        Act::SSlider("inner", 0.2, 1.0, 16),
    );
    y += 50;
    ui.slider(
        R::new(lx, y, hw, 40),
        "затемнение под меню",
        s.dim / 0.8,
        &pct(s.dim),
        12,
        Act::SSlider("dim", 0.0, 0.8, 16),
    );
    // тема: тёмная или светлая — та же палитра
    ui.text_in(PX, R::new(rx, y, hw, 20), "тема", t.text);
    let bw = (hw - 8) / 2;
    ui.button(
        R::new(rx, y + 20, bw, 24),
        "тёмная",
        "moon",
        Tone::Plain,
        !s.light,
        true,
        Act::SCycle("theme_dark"),
    );
    ui.button(
        R::new(rx + bw + 8, y + 20, bw, 24),
        "светлая",
        "sun",
        Tone::Plain,
        s.light,
        true,
        Act::SCycle("theme_light"),
    );
    y += 54;
    // образец
    let r = R::new(b.x, y, b.w, (b.bottom() - y).min(70));
    if r.h > 30 {
        ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), t.border));
        let mut x = r.x + 10;
        for c in [
            t.bg,
            t.panel,
            t.surface,
            t.surface_hi,
            t.border,
            t.dim,
            t.blood,
            t.red,
            t.glow,
            t.ember,
            t.text_dim,
            t.text,
        ] {
            ui.cv.pxbox(
                R::new(x, r.y + 10, 26, r.h - 20),
                &BoxStyle::new(c, t.border),
            );
            x += 32;
        }
    }
}

/// чужие программы в цветах палитры (themeApps): только цвета, файл рядом с конфигом и одна строка
/// подключения в нём; выключенная — строка уходит, остальной конфиг не тронут
fn app_themes(ui: &mut Ui, st: &State, b: R, tw: i32) {
    let t = ui.t;
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, tw, "программы в цветах палитры");
    for (i, (id, name, hint)) in crate::recolor::apps().enumerate() {
        let on = s.theme_apps.iter().any(|a| a == id);
        let x = if i % 2 == 0 { b.x } else { b.x + half + 20 };
        ui.toggle(R::new(x, y, half, 40), name, hint, on, Act::SThemeApp(id));
        if i % 2 == 1 {
            y += 46;
        }
    }
    if crate::recolor::apps().count() % 2 == 1 {
        y += 46;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 60), "файл цветов — yami-lite-colors.* рядом с конфигом программы; выключил — строка подключения уходит. Темы, значки и курсоры не ставятся", t.text_faint, 3);
}

pub(crate) fn tab_widgets(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let y0 = title(ui, b.x, b.y, b.w, "виджеты рабочего стола");
    // каталог: плитки со значком, щелчок — новый виджет на столе
    let cat: Vec<(&'static str, &'static str)> = KINDS
        .iter()
        // виджеты плагинов ставятся из вкладки «плагины»
        .filter(|k| k.0 != "wallclock" && k.0 != "plugin")
        .copied()
        .collect();
    let n = cat.len() as i32;
    let tw = (b.w - (n - 1) * 6) / n;
    for (i, (k, nm)) in cat.iter().enumerate() {
        let r = R::new(b.x + i as i32 * (tw + 6), y0, tw, 52);
        let hov = ui.hover(r);
        ui.cv.pxbox(
            r,
            &BoxStyle::new(
                if hov { t.surface_hi } else { t.code_bg },
                if hov { t.red } else { t.border },
            ),
        );
        ui.cv.icon(
            kind_icon(k),
            r.x + r.w / 2 - 7,
            r.y + 8,
            2,
            if hov { t.red } else { t.text_dim },
        );
        ui.text_center(
            PX,
            R::new(r.x, r.y + 28, r.w, 18),
            nm,
            if hov { t.text_hi } else { t.text },
        );
        ui.text_in(
            PX,
            R::new(r.right() - 14, r.y + 2, 12, 14),
            "+",
            t.text_faint,
        );
        ui.zone(r, Act::SWidgetAdd(k), Cur::Pointer);
    }
    let y0 = y0 + 52 + 16;
    // на столе: карточки с живой миниатюрой; щелчок — выбрать, глаз — спрятать/показать
    let lw = 260;
    ui.text_in(
        PX,
        R::new(b.x, y0, lw, 18),
        &crate::tf!("на столе · {}", "on desktop · {}", s.widgets.len()),
        t.text_faint,
    );
    let mut y = y0 + 22;
    if s.widgets.is_empty() {
        ui.wrap(
            PX,
            R::new(b.x, y, lw, 40),
            "пусто — добавь виджет плиткой сверху",
            t.text_faint,
            2,
        );
    }
    for w in &s.widgets {
        let r = R::new(b.x, y, lw, 60);
        let sel = st.sel_widget == w.id;
        let hov = ui.hover(r);
        ui.cv.pxbox(
            r,
            &BoxStyle::new(
                if sel { t.surface_hi } else { t.code_bg },
                if sel {
                    t.red
                } else if hov {
                    t.text_dim
                } else {
                    t.border
                },
            ),
        );
        ui.zone(r, Act::SWidgetSel(w.id), Cur::Pointer);
        // миниатюра
        let mini = R::new(r.x + 6, r.y + 6, 84, 48);
        ui.cv.fill(mini, t.panel);
        let c = widgets::color(&t, &w.color);
        match w.kind.as_str() {
            "clock" | "wallclock" => {
                let mut m = w.clone();
                m.frame = false;
                m.date = false;
                widgets::clock_fit(ui, &m, mini, c);
            }
            "graph" | "net" => {
                let (ser, full) = if w.kind == "net" {
                    (&st.sys.h_rx, st.sys.h_rx.max().max(65536.0))
                } else {
                    st.sys.series(&w.source)
                };
                let data: Vec<f32> = ser.tail(60).iter().map(|v| v / full).collect();
                widgets::graph(ui, mini.inset(4), &data, &w.style, "none", 0.0, c, None);
            }
            k => ui.cv.icon(
                kind_icon(k),
                mini.x + mini.w / 2 - 7,
                mini.y + mini.h / 2 - 7,
                2,
                c,
            ),
        }
        if !w.on {
            ui.cv.fill(mini, t.panel.alpha(0.6));
        }
        // имя и подпись
        let tx = mini.right() + 10;
        let name = crate::i18n::tr(name_of(KINDS, &w.kind));
        ui.text_in(
            PX,
            R::new(tx, r.y + 10, lw - 140, 18),
            name,
            if w.on { t.text_hi } else { t.text_faint },
        );
        let sub = match w.kind.as_str() {
            "clock" => crate::i18n::tr(name_of(widgets::CLOCK_STYLES, widgets::clock_style_of(w)))
                .to_string(),
            "wallclock" => format!(
                "{} · {}",
                crate::i18n::tr(name_of(widgets::CLOCK_STYLES, widgets::clock_style_of(w))),
                crate::i18n::tr("за объектом")
            ),
            "graph" => crate::i18n::tr(name_of(SOURCES, &w.source)).to_string(),
            _ => String::new(),
        };
        let sub = if w.on {
            sub
        } else {
            crate::i18n::tr("спрятан").to_string()
        };
        ui.text_in(PX, R::new(tx, r.y + 30, lw - 140, 18), &sub, t.text_dim);
        ui.button(
            R::new(r.right() - 32, r.y + 18, 26, 24),
            "",
            "eye",
            Tone::Ghost,
            w.on,
            true,
            Act::SWidgetOpt(w.id, "on"),
        );
        y += 66;
    }
    // параметры справа
    let px = b.x + lw + 24;
    let pw = b.right() - px;
    let Some(w) = s.widgets.iter().find(|w| w.id == st.sel_widget) else {
        ui.text_in(
            PX,
            R::new(px, y0, pw, 20),
            "выбери виджет слева",
            t.text_faint,
        );
        return;
    };
    let id = w.id;
    let mut y = y0;
    ui.toggle(
        R::new(px, y, pw, 26),
        "показывать",
        "",
        w.on,
        Act::SWidgetOpt(id, "on"),
    );
    y += 34;
    // те же поля, что в панели виджета на столе: плитки стилей, переключатели, цвета, слой
    y += crate::wpanel::body(ui, w, px, y, false) + 8;
    if w.kind == "timer" {
        // громкость сигнала и «прослушать»
        let v = format!("{:.0}%", w.volume * 100.0);
        ui.slider(
            R::new(px, y, pw - 130, 40),
            "громкость сигнала",
            w.volume,
            &v,
            20,
            Act::TimerVol(id),
        );
        ui.button(
            R::new(px + pw - 120, y + 12, 120, 26),
            "прослушать",
            "play",
            Tone::Plain,
            false,
            true,
            Act::TimerTest(id),
        );
        y += 48;
    }
    // живое превью часов
    if matches!(w.kind.as_str(), "clock" | "wallclock") {
        let r = R::new(px, y, pw.min(400), 150);
        ui.cv.pxbox(r, &BoxStyle::new(t.code_bg, t.border));
        let mut pw2 = w.clone();
        pw2.frame = false;
        widgets::clock_fit(ui, &pw2, r.inset(8), widgets::color(&t, &w.color));
        y += 160;
    }
    // живое превью графика
    if matches!(w.kind.as_str(), "graph" | "net") {
        let r = R::new(px, y, pw, 70);
        ui.cv.pxbox(r, &BoxStyle::new(t.code_bg, t.border));
        let (ser, full) = if w.kind == "net" {
            (&st.sys.h_rx, st.sys.h_rx.max().max(65536.0))
        } else {
            st.sys.series(&w.source)
        };
        let data: Vec<f32> = ser.tail(160).iter().map(|v| v / full).collect();
        widgets::graph(
            ui,
            r.inset(6),
            &data,
            &w.style,
            &w.anim,
            st.sys_phase(),
            widgets::color(&t, &w.color),
            None,
        );
        y += 80;
    }
    let bw = (pw - 12) / 3;
    ui.button(
        R::new(px, y, bw, 28),
        "расставить",
        "drag",
        Tone::Primary,
        false,
        true,
        Act::SEdit,
    );
    ui.button(
        R::new(px + bw + 6, y, bw, 28),
        "на место",
        "reboot",
        Tone::Plain,
        false,
        true,
        Act::SResetPos,
    );
    ui.button(
        R::new(px + 2 * (bw + 6), y, bw, 28),
        "убрать",
        "trash",
        Tone::Danger,
        false,
        true,
        Act::SWidgetDel(id),
    );
    y += 44;
    // для всех виджетов: шрифт и читаемость без подложки
    y = title(ui, px, y, pw, "все виджеты");
    y += crate::fonttab::row(ui, st, R::new(px, y, pw, 26), "font_widgets", "шрифт") + 8;
    ui.toggle(
        R::new(px, y, pw, 40),
        "в тон обоям",
        "на светлом месте — тёмный текст, у букв тень",
        s.widget_contrast,
        Act::SBool("widget_contrast"),
    );
}

pub(crate) fn tab_look(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "шрифт и значки");
    y += crate::fonttab::row(ui, st, R::new(b.x, y, b.w, 26), "font_shell", "шрифт шелла") + 8;
    ui.slider(
        R::new(b.x, y, half, 40),
        "размер шрифта",
        (s.font_size as f32 - 12.0) / 8.0,
        &format!("{} px", s.font_size),
        8,
        Act::SSlider("font_size", 12.0, 20.0, 8),
    );
    y += 48;
    ui.toggle(
        R::new(b.x, y, half, 40),
        "пиксельные значки",
        "значки программ — 16×16 в тонах палитры",
        s.icon_pixel,
        Act::SBool("icon_pixel"),
    );
    ui.toggle(
        R::new(b.x + half + 20, y, half, 40),
        "значки в цвет палитры",
        "",
        s.icon_tint,
        Act::SBool("icon_tint"),
    );
    y += 50;
    // стиль значков на плитке (как Dux Icons) и живой образец на привычных программах
    let style = match s.icon_style.as_str() {
        "color" => "цветные",
        "tinted" => "два тона",
        "themed" => "в цвет акцента",
        "mono" => "монохром",
        "glass" => "стекло",
        "ring" => "с кольцом",
        _ => "как в теме",
    };
    opt_btn(
        ui,
        R::new(b.x, y, half, 26),
        "стиль значков",
        style,
        Act::Drop("icon_style"),
    );
    let mut ix = b.x + half + 20;
    for nm in [
        "firefox",
        "org.gnome.Nautilus",
        "kitty",
        "code",
        "spotify",
        "telegram",
    ] {
        if let Some(img) = ui.ic.app(nm, 28) {
            ui.cv.image(&img, ix, y - 1, 1.0);
            ix += 34;
        }
    }
    // где действует стиль: шелл и вся система (тема yami-icons)
    let hint = if st.icons_job.is_some() {
        "собираю тему значков для системы…"
    } else if s.icon_style == "orig" {
        ""
    } else {
        "и во всей системе — тема значков yami-icons"
    };
    if s.icon_pixel && s.icon_style != "orig" {
        y += 30;
        let dim = ui.t.text_dim;
        ui.text(
            yami_px::font::px(12),
            b.x,
            y,
            "пиксельные значки главнее стиля — выключите их, чтобы увидеть плитки",
            dim,
        );
    } else if !hint.is_empty() {
        y += 30;
        let dim = ui.t.text_dim;
        ui.text(yami_px::font::px(12), b.x, y, hint, dim);
    }
    y += 36;
    // курсор: тема и размер на всю систему (niri, GTK, X11, Flatpak — cursor.rs)
    let (ct, cs) = if s.cursor_theme.is_empty() {
        crate::cursor::current()
    } else {
        (s.cursor_theme.clone(), s.cursor_size)
    };
    opt_btn(
        ui,
        R::new(b.x, y, half, 26),
        "курсор",
        if ct.is_empty() { "—" } else { &ct },
        Act::Drop("cursor_theme"),
    );
    num_btn(
        ui,
        R::new(b.x + half + 20, y, half, 26),
        "размер курсора",
        cs,
        "cursor_size",
    );
}

/// анимации и эффекты поверх панелей
pub(crate) fn tab_anim(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "анимации");
    ui.toggle(
        R::new(b.x, y, half, 26),
        "анимации",
        "",
        s.animations,
        Act::SBool("animations"),
    );
    ui.toggle(
        R::new(b.x + half + 20, y, half, 26),
        "анимация закрытия",
        "",
        s.anim_close,
        Act::SBool("anim_close"),
    );
    y += 34;
    ui.slider(
        R::new(b.x, y, b.w, 40),
        "скорость анимаций (меньше — быстрее)",
        (s.anim_speed - 0.3) / 1.7,
        &format!("×{:.1}", s.anim_speed),
        17,
        Act::SSlider("anim_speed", 0.3, 2.0, 17),
    );
    y += 50;
    opt_btn(
        ui,
        R::new(b.x, y, half, 26),
        "появление",
        reveal_name(&s.reveal),
        Act::Drop("reveal"),
    );
    num_btn(
        ui,
        R::new(b.x + half + 20, y, half, 26),
        "размер клеток",
        s.num("reveal_grain"),
        "reveal_grain",
    );
    y += 46;
    y = title(ui, b.x, y, b.w, "панели");
    // размытие рисует компоновщик (ext-background-effect), если оно включено в его конфиге
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "размытие под панелями",
        "если включено в компоновщике",
        s.blur_shell,
        Act::SBool("blur_shell"),
    );
    y += 48;
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "строки развёртки",
        "как на старом мониторе",
        s.scanlines,
        Act::SBool("scanlines"),
    );
}

/// подпись узора проявления (gfx::Reveal)
pub(crate) fn reveal_name(id: &str) -> &'static str {
    match id {
        "scan" => "развёртка",
        "noise" => "шум",
        "wipe" => "диагональ",
        "blocks" => "блоки",
        _ => "дизеринг",
    }
}

pub(crate) fn tab_system(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "простой");
    let mins = |m: u32| {
        if m == 0 {
            "никогда".to_string()
        } else {
            crate::tf!("{m} мин", "{m} min")
        }
    };
    ui.slider(
        R::new(lx, y, half, 40),
        "заблокировать через",
        s.lock_after as f32 / 60.0,
        &mins(s.lock_after),
        12,
        Act::SSlider("lock_after", 0.0, 60.0, 20),
    );
    ui.slider(
        R::new(rx, y, half, 40),
        "погасить экран через",
        s.screen_off_after as f32 / 60.0,
        &mins(s.screen_off_after),
        12,
        Act::SSlider("screen_off_after", 0.0, 60.0, 20),
    );
    y += 52;
    y = title(ui, b.x, y, b.w, "сейчас");
    let bw = (b.w - 12) / 3;
    for (i, (label, icon, act)) in [
        ("заблокировать", "lock", Act::SCycle("do_lock")),
        ("процессы", "cpu", Act::SysMon),
        ("перечитать", "reboot", Act::SCycle("reload")),
    ]
    .into_iter()
    .enumerate()
    {
        ui.button(
            R::new(b.x + i as i32 * (bw + 6), y, bw, 28),
            label,
            icon,
            Tone::Plain,
            false,
            true,
            act,
        );
    }
}

/// одно место на всё: ночной свет по солнцу и погода
pub(crate) fn tab_place(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    // ночной свет: wlsunset; по координатам — от заката до восхода, иначе по часам
    let mut y = title(ui, b.x, b.y, b.w, "ночной свет: по солнцу или по часам");
    let has = crate::proc::which("wlsunset");
    ui.toggle(
        R::new(lx, y, half, 40),
        "теплее вечером",
        if has {
            "wlsunset"
        } else {
            "нужен wlsunset"
        },
        s.night,
        Act::SBool("night"),
    );
    num_btn(
        ui,
        R::new(rx, y + 6, half, 26),
        "температура, K",
        s.num("night_temp"),
        "night_temp",
    );
    y += 46;
    // координаты есть — по закату и восходу, часы тогда не нужны
    let gf = st.field_focus == Some("night_geo");
    let by_sun = crate::night::geo(&s.night_geo).is_some();
    ui.field(
        R::new(lx, y, half, 26),
        &st.geo_field,
        if s.night_geo.is_empty() {
            "широта, долгота — по солнцу"
        } else {
            &s.night_geo
        },
        gf,
        false,
        Act::SField("night_geo"),
    );
    if by_sun {
        ui.text_in(
            PX,
            R::new(rx + 8, y, half - 8, 26),
            "по закату и восходу",
            ui.t.text_faint,
        );
    } else {
        let qw = (half - 8) / 2;
        num_btn(
            ui,
            R::new(rx, y, qw, 26),
            "с",
            s.num("night_on_h"),
            "night_on_h",
        );
        num_btn(
            ui,
            R::new(rx + qw + 8, y, qw, 26),
            "до",
            s.num("night_off_h"),
            "night_off_h",
        );
    }
    y += 40;
    // погода — вкладка панели управления, осадки на обоях и часы за объектом
    y = title(ui, b.x, y, b.w, "погода");
    let wf = st.field_focus == Some("weather_city");
    ui.field(
        R::new(lx, y, half, 26),
        &st.weather_field,
        if s.weather_city.is_empty() {
            "город или широта, долгота"
        } else {
            &s.weather_city
        },
        wf,
        false,
        Act::SField("weather_city"),
    );
    opt_btn(
        ui,
        R::new(rx, y, half, 26),
        "единицы",
        if s.weather_units == "f" {
            "°F, mph"
        } else {
            "°C, м/с"
        },
        Act::SCycle("weather_units"),
    );
}

/// плееры: обложки, умная пауза, микшер
pub(crate) fn tab_media(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "плееры");
    ui.toggle(
        R::new(b.x, y, half, 40),
        "обложки из сети",
        "если плеер не дал свою",
        s.media_art_net,
        Act::SBool("media_art_net"),
    );
    y = smart_pause(ui, st, R::new(b.x, y, b.w, 0), half);
    y = title(ui, b.x, y, b.w, "звук");
    ui.button(
        R::new(b.x, y, half, 28),
        "микшер",
        "speaker",
        Tone::Plain,
        false,
        true,
        Act::Pavu,
    );
}

/// язык, фоновые службы и файл настроек
pub(crate) fn tab_svc(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "язык");
    let lang = match s.lang.as_str() {
        "ru" => "Русский", // i18n-ok: name of the language
        "en" => "English",
        _ => "авто",
    };
    opt_btn(ui, R::new(lx, y, half, 26), "язык", lang, Act::Drop("lang"));
    y += 40;
    y = title(ui, b.x, y, b.w, "службы");
    ui.toggle(
        R::new(lx, y, half, 40),
        "сервер уведомлений",
        "выключи, если пользуешься mako или dunst",
        s.agent_notif,
        Act::SBool("agent_notif"),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "трей",
        "выключи, если трей держит другая программа",
        s.agent_tray,
        Act::SBool("agent_tray"),
    );
    y += 52;
    // для тех, кто правит руками: файл открывается в редакторе, справка — yami-lite config
    y = title(ui, b.x, y, b.w, "файл настроек");
    ui.button(
        R::new(lx, y, half, 28),
        "открыть в редакторе",
        "pen",
        Tone::Plain,
        false,
        true,
        Act::SCycle("open_config"),
    );
    ui.text_in(
        PX,
        R::new(rx, y, half, 28),
        "или: yami-lite config list",
        ui.t.text_faint,
    );
}

/// умная пауза (smartpause.rs): переключатель справа от обложек; включена — задержка. Возвращает y под блоком
fn smart_pause(ui: &mut Ui, st: &State, b: R, half: i32) -> i32 {
    use crate::smartpause::Run;
    let s = &st.set;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = b.y;
    let hint = match (s.smart_pause, st.spause) {
        (true, Run::Busy) => "занята: работает другой шелл или демон",
        (true, Run::NoBus) => "нет сессионной шины",
        _ => "играет один плеер, остальные на паузе",
    };
    ui.toggle(
        R::new(rx, y, half, 40),
        "умная пауза",
        hint,
        s.smart_pause,
        Act::SBool("smart_pause"),
    );
    y += 48;
    if !s.smart_pause {
        return y;
    }
    let d = s.smart_pause_delay;
    let dt = if d <= 0.0 {
        crate::tf!("сразу", "at once")
    } else {
        crate::tf!("{d:.1} с", "{d:.1} s")
    };
    ui.slider(
        R::new(lx, y, half, 40),
        "продолжить прошлый через",
        d / 5.0,
        &dt,
        50,
        Act::SSlider("smart_pause_delay", 0.0, 5.0, 50),
    );
    y + 52
}

/// уведомления: когда приходят, сколько висят и где; OSD — на что отвечает, где и сколько висит
pub(crate) fn tab_notif(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "когда показывать");
    ui.toggle(
        R::new(lx, y, half, 40),
        "не беспокоить",
        "показываются только срочные",
        s.dnd,
        Act::SBool("dnd"),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "тихо при демонстрации",
        "пока показываешь экран — сразу в историю",
        s.cast_dnd,
        Act::SBool("cast_dnd"),
    );
    y += 48;
    y = title(ui, b.x, y, b.w, "сколько висят");
    ui.slider(
        R::new(lx, y, half, 40),
        "время на экране",
        (s.notif_timeout as f32 - 2.0) / 28.0,
        &crate::tf!("{} с", "{} s", s.notif_timeout),
        14,
        Act::SSlider("notif_timeout", 2.0, 30.0, 14),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "пауза под курсором",
        "навёл — карточка не уходит",
        s.notif_hover_pause,
        Act::SBool("notif_hover_pause"),
    );
    y += 48;
    ui.toggle(
        R::new(lx, y, half, 40),
        "срочные — до закрытия",
        "иначе уходят по тому же времени",
        s.notif_critical_stay,
        Act::SBool("notif_critical_stay"),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "время от программы",
        "если программа просит своё (до минуты)",
        s.notif_app_timeout,
        Act::SBool("notif_app_timeout"),
    );
    y += 52;
    y = title(ui, b.x, y, b.w, "карточки");
    opt_btn(
        ui,
        R::new(lx, y, half, 26),
        "на экране сразу",
        &s.notif_max.to_string(),
        Act::Drop("notif_max"),
    );
    opt_btn(
        ui,
        R::new(rx, y, half, 26),
        "в истории",
        &s.notif_history.to_string(),
        Act::Drop("notif_history"),
    );
    y += 32;
    opt_btn(
        ui,
        R::new(lx, y, half, 26),
        "место",
        crate::widgets::name_of(crate::notif::POS, &s.notif_pos),
        Act::Drop("notif_pos"),
    );
    num_btn(
        ui,
        R::new(rx, y, half, 26),
        "сверху / снизу",
        s.num("notif_offset"),
        "notif_offset",
    );
    y += 32;
    if s.notif_pos != "top" && s.notif_pos != "bottom" {
        num_btn(
            ui,
            R::new(rx, y, half, 26),
            "от края экрана",
            s.num("notif_offset_x"),
            "notif_offset_x",
        );
    }
    y += 32;
    ui.toggle(
        R::new(lx, y, b.w, 26),
        "картинки и значки программ",
        "",
        s.notif_images,
        Act::SBool("notif_images"),
    );
}

/// OSD: на что отвечает, где и сколько висит
pub(crate) fn tab_osd(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = title(ui, b.x, b.y, b.w, "на что показывать");
    let cw = (b.w - 24) / 3;
    for (i, (k, name)) in crate::notif::OSD_KINDS.iter().enumerate() {
        let on = s.osd_kinds.iter().any(|x| x == k);
        let r = R::new(
            b.x + (i as i32 % 3) * (cw + 12),
            y + (i as i32 / 3) * 32,
            cw,
            26,
        );
        ui.toggle(r, name, "", on, Act::SOsd(k));
    }
    y += crate::notif::OSD_KINDS.len().div_ceil(3) as i32 * 32 + 6;
    y = title(ui, b.x, y, b.w, "как");
    ui.slider(
        R::new(lx, y, half, 40),
        "время на экране",
        (s.osd_time - 0.5) / 4.5,
        &crate::tf!("{:.1} с", "{:.1} s", s.osd_time),
        9,
        Act::SSlider("osd_time", 0.5, 5.0, 9),
    );
    opt_btn(
        ui,
        R::new(rx, y + 8, half, 26),
        "место",
        crate::widgets::name_of(crate::notif::OSD_POS, &s.osd_pos),
        Act::Drop("osd_pos"),
    );
    y += 48;
    ui.button(
        R::new(lx, y, half, 26),
        "показать",
        "eye",
        Tone::Plain,
        false,
        true,
        Act::SCycle("osd_test"),
    );
    if s.osd_pos != "center" {
        num_btn(
            ui,
            R::new(rx, y, half, 26),
            "отступ",
            s.num("osd_offset"),
            "osd_offset",
        );
    }
}

pub(crate) fn tab_dock(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let t = ui.t;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "док");
    ui.toggle(
        R::new(b.x, y, half, 40),
        "показывать док",
        "закреплённое и открытые окна",
        s.dock,
        Act::SBool("dock"),
    );
    ui.toggle(
        R::new(b.x + half + 20, y, half, 40),
        "анимировать запуск",
        "прыгает, пока не появится окно",
        s.dock_bounce,
        Act::SBool("dock_bounce"),
    );
    y += 46;
    ui.toggle(
        R::new(b.x, y, half, 40),
        "открытые программы",
        "не только закреплённые",
        s.dock_running,
        Act::SBool("dock_running"),
    );
    ui.toggle(
        R::new(b.x + half + 20, y, half, 40),
        "подписи",
        "имя или заголовок окна",
        s.dock_labels,
        Act::SBool("dock_labels"),
    );
    y += 46;
    ui.toggle(
        R::new(b.x, y, half, 40),
        "кнопка лаунчера",
        "команда — в настройках модуля «лаунчер»",
        s.dock_launcher,
        Act::SBool("dock_launcher"),
    );
    ui.toggle(
        R::new(b.x + half + 20, y, half, 40),
        "корзина",
        "в конце дока",
        s.dock_trash,
        Act::SBool("dock_trash"),
    );
    y += 46;
    ui.toggle(
        R::new(b.x, y, half, 40),
        "индикаторы открытых программ",
        "огоньки окон под значками",
        s.dock_dots,
        Act::SBool("dock_dots"),
    );
    y += 48;
    let side = match s.dock_side.as_str() {
        "top" => "сверху",
        "left" => "слева",
        "right" => "справа",
        _ => "снизу",
    };
    let hide = match s.dock_hide.as_str() {
        "never" => "никогда (занимает место)",
        "always" => "всегда — выезжает у края",
        _ => "умно — виден на пустом столе",
    };
    opt_btn(
        ui,
        R::new(b.x, y, b.w, 26),
        "край экрана",
        side,
        Act::Drop("dock_side"),
    );
    y += 32;
    opt_btn(
        ui,
        R::new(b.x, y, b.w, 26),
        "прятать",
        hide,
        Act::Drop("dock_hide"),
    );
    y += 32;
    let anim = match s.dock_anim.as_str() {
        "none" => "нет",
        _ => "увеличение под курсором",
    };
    opt_btn(
        ui,
        R::new(b.x, y, b.w, 26),
        "при наведении",
        anim,
        Act::Drop("dock_anim"),
    );
    y += 34;
    if s.dock_anim == "magnify" {
        ui.slider(
            R::new(b.x, y, b.w, 40),
            "увеличение до",
            (s.dock_magnify_size as f32 - 32.0) / 96.0,
            &format!("{} px", s.dock_magnify_size),
            12,
            Act::SSlider("dock_magnify_size", 32.0, crate::config::MAG_MAX as f32, 12),
        );
        y += 50;
    }
    ui.slider(
        R::new(b.x, y, b.w, 40),
        "размер дока",
        (s.dock_size as f32 - 24.0) / 40.0,
        &format!("{} px", s.dock_size),
        10,
        Act::SSlider("dock_size", 24.0, 64.0, 10),
    );
    y += 50;
    // вид самой панели: фон, углы, рамка, промежутки, огоньки и подпись
    y = title(ui, b.x, y, b.w, "вид панели");
    let name = |id: &str, ls: &[(&str, &'static str)]| -> &'static str {
        ls.iter()
            .find(|(k, _)| *k == id)
            .map(|(_, v)| *v)
            .unwrap_or(ls[0].1)
    };
    let bg = name(
        &s.dock_bg,
        &[
            ("glass", "стекло темы"),
            ("solid", "сплошной"),
            ("none", "без фона"),
        ],
    );
    let shape = name(
        &s.dock_shape,
        &[
            ("pixel", "пиксельная фаска"),
            ("steps", "ступенями"),
            ("round", "гладкое"),
        ],
    );
    opt_btn(
        ui,
        R::new(b.x, y, half, 26),
        "фон",
        bg,
        Act::Drop("dock_bg"),
    );
    opt_btn(
        ui,
        R::new(b.x + half + 20, y, half, 26),
        "углы",
        shape,
        Act::Drop("dock_shape"),
    );
    y += 32;
    let dots = name(
        &s.dock_dot_style,
        &[
            ("squares", "квадратики"),
            ("dot", "точка"),
            ("line", "черта"),
        ],
    );
    let lab = name(
        &s.dock_label_style,
        &[
            ("box", "плашка"),
            ("round", "скруглённая"),
            ("plain", "текст с тенью"),
        ],
    );
    opt_btn(
        ui,
        R::new(b.x, y, half, 26),
        "огоньки окон",
        dots,
        Act::Drop("dock_dot_style"),
    );
    opt_btn(
        ui,
        R::new(b.x + half + 20, y, half, 26),
        "подпись",
        lab,
        Act::Drop("dock_label_style"),
    );
    y += 34;
    let third = (b.w - 40) / 3;
    ui.toggle(
        R::new(b.x, y, third, 40),
        "размытие",
        "под панелью",
        s.dock_blur,
        Act::SBool("dock_blur"),
    );
    ui.toggle(
        R::new(b.x + third + 20, y, third, 40),
        "рамка",
        "",
        s.dock_border,
        Act::SBool("dock_border"),
    );
    ui.toggle(
        R::new(b.x + 2 * (third + 20), y, third, 40),
        "тень",
        "",
        s.dock_shadow,
        Act::SBool("dock_shadow"),
    );
    y += 46;
    let slider = |ui: &mut Ui,
                  y: i32,
                  x: i32,
                  w: i32,
                  label: &str,
                  v: f32,
                  lo: f32,
                  hi: f32,
                  text: String,
                  key: &'static str| {
        ui.slider(
            R::new(x, y, w, 40),
            label,
            (v - lo) / (hi - lo),
            &text,
            10,
            Act::SSlider(key, lo, hi, 10),
        );
    };
    slider(
        ui,
        y,
        b.x,
        half,
        "непрозрачность",
        s.dock_opacity,
        0.1,
        1.0,
        format!("{}%", (s.dock_opacity * 100.0).round()),
        "dock_opacity",
    );
    slider(
        ui,
        y,
        b.x + half + 20,
        half,
        "радиус углов",
        s.dock_radius as f32,
        0.0,
        32.0,
        format!("{} px", s.dock_radius),
        "dock_radius",
    );
    y += 50;
    slider(
        ui,
        y,
        b.x,
        half,
        "между значками",
        s.dock_gap as f32,
        0.0,
        32.0,
        format!("{} px", s.dock_gap),
        "dock_gap",
    );
    slider(
        ui,
        y,
        b.x + half + 20,
        half,
        "поля",
        s.dock_pad as f32,
        4.0,
        24.0,
        format!("{} px", s.dock_pad),
        "dock_pad",
    );
    y += 50;
    // расстояние от края экрана (снизу, сверху или сбоку — по краю дока)
    let edge = match s.dock_side.as_str() {
        "top" => "расстояние сверху",
        "left" => "расстояние слева",
        "right" => "расстояние справа",
        _ => "расстояние снизу",
    };
    // шаг 1 px: 16 делений на 0–16
    ui.slider(
        R::new(b.x, y, b.w, 40),
        edge,
        s.dock_margin as f32 / 16.0,
        &format!("{} px", s.dock_margin),
        16,
        Act::SSlider("dock_margin", 0.0, 16.0, 16),
    );
    y += 50;
    ui.toggle(
        R::new(b.x, y, half, 40),
        "разделитель",
        "закреплённые | открытые",
        s.dock_sep,
        Act::SBool("dock_sep"),
    );
    ui.toggle(
        R::new(b.x + half + 20, y, half, 40),
        "прыжок при запросе внимания",
        "огонёк окрашивается всегда",
        s.dock_urgent_bounce,
        Act::SBool("dock_urgent_bounce"),
    );
    y += 50;
    y = title(ui, b.x, y, b.w, "закреплённые");
    ui.toggle(
        R::new(b.x, y, half, 40),
        "запретить изменения",
        "закреплённые не двигать и не откреплять",
        s.dock_locked,
        Act::SBool("dock_locked"),
    );
    y += 50;
    let mut x = b.x;
    for id in s.dock_pins.iter() {
        let Some(a) = st.apps.iter().find(|a| &a.id == id) else {
            continue;
        };
        let r = R::new(x, y, 30, 30);
        if x + 30 > b.right() {
            break;
        }
        // запертый док: значки не убираются — и не подсвечиваются, будто убираются
        let hov = ui.hover(r) && !s.dock_locked;
        ui.cv.pxbox(
            r,
            &BoxStyle::new(
                if hov { t.surface_hi } else { t.surface },
                if hov { t.red } else { t.border },
            ),
        );
        ui.app_icon(&a.icon, r.x + 3, r.y + 3, 24, 1.0);
        if !s.dock_locked {
            ui.zone(r, Act::DockPin(id.clone(), 0), Cur::Pointer);
        }
        x += 36;
    }
    ui.text_in(
        PX,
        R::new(b.x, y + 36, b.w, 18),
        if s.dock_locked {
            "док заперт — снимите замок, чтобы менять"
        } else {
            "щелчок — убрать · порядок — перетащи значок в доке, за черту — закрепить"
        },
        t.text_faint,
    );
}

/// плашка плеера в обзоре niri (ovmedia.rs)
pub(crate) fn tab_ovm(ui: &mut Ui, st: &State, b: R) {
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let mut y = title(ui, b.x, b.y, b.w, "плеер в обзоре");
    let (lx, rx) = (b.x, b.x + half + 20);
    ui.toggle(
        R::new(lx, y, half, 40),
        "показывать",
        "плашка плеера, пока открыт обзор",
        s.ovm,
        Act::SBool("ovm"),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "и на паузе",
        "иначе — только пока играет",
        s.ovm_paused,
        Act::SBool("ovm_paused"),
    );
    y += 46;
    ui.toggle(
        R::new(lx, y, half, 40),
        "обложка",
        "щелчок — окно плеера",
        s.ovm_art,
        Act::SBool("ovm_art"),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "перемотка",
        "полоса и время трека",
        s.ovm_seek,
        Act::SBool("ovm_seek"),
    );
    y += 46;
    ui.toggle(
        R::new(lx, y, half, 40),
        "громкость",
        "шкала справа",
        s.ovm_vol,
        Act::SBool("ovm_vol"),
    );
    ui.toggle(
        R::new(rx, y, half, 40),
        "выбор плеера",
        "кнопка «плеер 1/2», если их несколько",
        s.ovm_players,
        Act::SBool("ovm_players"),
    );
    y += 46;
    ui.toggle(
        R::new(lx, y, half, 40),
        "на пустом рабочем столе",
        "окон нет или только плавающие",
        s.ovm_desk,
        Act::SBool("ovm_desk"),
    );
    y += 48;
    let name =
        |l: &[(&str, &'static str)], v: &str| l.iter().find(|x| x.0 == v).map_or(l[0].1, |x| x.1);
    opt_btn(
        ui,
        R::new(b.x, y, b.w, 26),
        "где",
        name(crate::ovmedia::SIDES, &s.ovm_side),
        Act::Drop("ovm_side"),
    );
    y += 32;
    opt_btn(
        ui,
        R::new(b.x, y, b.w, 26),
        "ширина",
        name(crate::ovmedia::WIDTHS, &s.ovm_width),
        Act::Drop("ovm_width"),
    );
    y += 34;
    ui.slider(
        R::new(b.x, y, b.w, 40),
        "отступ от бара или края",
        s.ovm_gap as f32 / 120.0,
        &format!("{} px", s.ovm_gap),
        12,
        Act::SSlider("ovm_gap", 0.0, 120.0, 12),
    );
}

pub(crate) fn tab_about(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = b.y;
    let face = crate::font::px(32);
    ui.text(face, b.x, y, "YAMI-LITE", t.red);
    y += ui.f.line(face) + 4;
    let mods = crate::features::list();
    let mods = if mods.is_empty() {
        crate::i18n::tr("только ядро").to_string()
    } else {
        mods.join(", ")
    };
    ui.text_in(
        PX,
        R::new(b.x, y, b.w, 20),
        &format!("yami-lite {} · {}", env!("CARGO_PKG_VERSION"), mods),
        t.text_dim,
    );
    y += 34;
    let up = st.started.elapsed().as_secs();
    let rows = [
        ("память шелла", crate::tf!("{:.1} МБ", "{:.1} MB", st.rss)),
        (
            "работает",
            crate::tf!("{} ч {} мин", "{} h {} min", up / 3600, up / 60 % 60),
        ),
        ("окон", st.wm.wins.len().to_string()),
        ("уведомлений в истории", st.notifs.history.len().to_string()),
        ("настройки", "~/.config/yami-lite/settings.json".to_string()),
        ("команды", "yami-lite msg power|settings|lock|…".to_string()),
    ];
    for (k, v) in rows {
        ui.text_in(PX, R::new(b.x, y, 200, 22), k, t.text_faint);
        ui.text_in(PX, R::new(b.x + 210, y, b.w - 210, 22), &v, t.text);
        y += 26;
    }
    y += 10;
    // шкала памяти: шелл против бюджета 64 МБ
    ui.cv.gauge(
        R::new(b.x, y, b.w, 12),
        32,
        (st.rss / 64.0).min(1.0),
        t.red,
        t.surface.lerp(t.border, 0.3),
        2,
    );
}

/// значок вида виджета (каталог, миниатюры)
fn kind_icon(kind: &str) -> &'static str {
    match kind {
        "clock" | "wallclock" => "clock",
        "graph" => "chart",
        "net" => "net",
        "media" => "music",
        "vinyl" => "vinyl",
        "plugin" => "grid",
        "cal" => "cal",
        "timer" => "timer",
        "notes" => "pen",
        _ => "grid",
    }
}
