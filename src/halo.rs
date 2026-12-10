// Ореол объекта обоев: мягкое свечение цветом акцента вокруг найденного объекта (маска cutout.rs).
// Запекается один раз на обои, маску, размер и цвет: размытие маски (три прохода коробкой ≈ гаусс),
// и свет — только снаружи объекта, сам он не подкрашивается. Своя поверхность на слое обоев, над
// часами и под снегом; мышь сквозь неё. С музыкой ореол может дышать с басом: меняется только
// яркость уже запечённого света (кадры ~30 в секунду, лишь пока звучит).

use crate::app::{App, SKind, State};
use crate::gfx::{Img, C, R};
use crate::ui::Ui;
use smithay_client_toolkit::compositor::Region;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

pub const SIZES: &[(&str, &str)] = &[("s", "тонкий"), ("m", "средний"), ("l", "широкий")];

#[derive(Default)]
pub struct Halo {
    pub rect: R,
    pub glow: Option<Img>,
    key: String,
    /// бас сейчас (сглаженный) и когда был прошлый кадр дыхания
    pub bass: f32,
    pub at: Option<std::time::Instant>,
}

pub fn on(st: &State) -> bool {
    st.set.halo && st.cut.data.is_some()
}

/// дышит ли под музыку сейчас
pub fn breathing(st: &State) -> bool {
    on(st) && st.set.halo_bass
}

fn radius(st: &State) -> i32 {
    match st.set.halo_size.as_str() {
        "s" => 14,
        "l" => 40,
        _ => 24,
    }
}

/// размытие коробкой радиуса r по строкам и столбцам, на месте (значения 0–255 во float)
fn box_blur(v: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = vec![0f32; w.max(h)];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let row = &mut v[y * w..(y + 1) * w];
        let mut acc: f32 = (0..=r).map(|i| row[i.min(w - 1)]).sum::<f32>() + row[0] * r as f32;
        for x in 0..w {
            tmp[x] = acc * k;
            acc += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
        }
        row.copy_from_slice(&tmp[..w]);
    }
    for x in 0..w {
        let at = |y: usize| y * w + x;
        let mut acc: f32 = (0..=r).map(|i| v[at(i.min(h - 1))]).sum::<f32>() + v[at(0)] * r as f32;
        for y in 0..h {
            tmp[y] = acc * k;
            acc += v[at((y + r + 1).min(h - 1))] - v[at(y.saturating_sub(r))];
        }
        for y in 0..h {
            v[at(y)] = tmp[y];
        }
    }
}

/// свет ореола: прямоугольник вокруг объекта (с запасом под размытие) и картинка света в нём
fn bake(st: &State, ow: i32, oh: i32) -> Option<(R, Img)> {
    let c = st.cut.data.as_ref()?;
    let m = crate::cutout::ScreenMap::new(st, ow, oh)?;
    // маска на мониторе — сначала грубо, клетками 4 px: где объект, там и ореол
    let step = 4;
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in (0..oh).step_by(step) {
        for x in (0..ow).step_by(step) {
            let Some((u, v)) = m.uv(x as f32, y as f32) else {
                continue;
            };
            if c.mask[(v as i32 * c.w + u as i32) as usize] > 127 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + step as i32);
                y1 = y1.max(y + step as i32);
            }
        }
    }
    if x0 > x1 {
        return None;
    }
    let rad = radius(st);
    let pad = rad * 2;
    let r = R::new((x0 - pad).max(0), (y0 - pad).max(0), 0, 0);
    let r = R::new(r.x, r.y, (x1 + pad).min(ow) - r.x, (y1 + pad).min(oh) - r.y);
    let (w, h) = (r.w as usize, r.h as usize);
    let mut mask = vec![0f32; w * h];
    for j in 0..h {
        for i in 0..w {
            if let Some((u, v)) = m.uv((r.x + i as i32) as f32 + 0.5, (r.y + j as i32) as f32 + 0.5)
            {
                mask[j * w + i] = crate::cutout::mask_at(c, u, v) as f32;
            }
        }
    }
    let mut glow = mask.clone();
    // три прохода коробкой ≈ гаусс с разбросом ~rad
    let br = (rad as usize / 2).max(1);
    for _ in 0..3 {
        box_blur(&mut glow, w, h, br);
    }
    let acc = st.t.red.0 & 0xff_ffff;
    let (ar, ag, ab) = ((acc >> 16) & 255, (acc >> 8) & 255, acc & 255);
    let px = glow
        .iter()
        .zip(&mask)
        .map(|(&g, &m)| {
            // свет снаружи объекта, к кромке — ярче; внутри — ничего
            let a = (g / 255.0 * 1.6).min(1.0) * (1.0 - m / 255.0);
            let a = (a * 0.85 * 255.0) as u32;
            if a < 3 {
                0
            } else {
                a << 24 | (ar * a / 255) << 16 | (ag * a / 255) << 8 | ab * a / 255
            }
        })
        .collect();
    Some((r, Img { w: r.w, h: r.h, px }))
}

pub fn draw(ui: &mut Ui, st: &State, _w: i32, _h: i32) {
    ui.cv.clear(C(0));
    let Some(g) = &st.halo.glow else { return };
    // с басом: от приглушённого к полному; без музыки — ровный
    let k = if breathing(st) {
        0.45 + 0.55 * st.halo.bass
    } else {
        1.0
    };
    ui.cv.image(g, 0, 0, k);
}

impl App {
    pub fn sync_halo(&mut self) {
        let have = self.find(&SKind::Halo);
        if !on(&self.st) {
            for id in have {
                self.destroy(id);
            }
            self.st.halo = Halo::default();
            self.viz_sync();
            return;
        }
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        let (ow, oh) = self.output_size(&out);
        let s = &self.st.set;
        let key = format!(
            "{out}|{ow}x{oh}|{}|{}|{}|{:x}|{}",
            self.st.wall_stamp, self.st.cut.job, s.halo_size, self.st.t.red.0, s.wall_fit
        );
        let fresh = key != self.st.halo.key;
        if fresh {
            self.st.halo.key = key;
            match bake(&self.st, ow, oh) {
                Some((r, g)) => {
                    self.st.halo.rect = r;
                    self.st.halo.glow = Some(g);
                }
                None => {
                    self.st.halo.glow = None;
                    for id in have {
                        self.destroy(id);
                    }
                    return;
                }
            }
        }
        let r = self.st.halo.rect;
        let cur = have
            .iter()
            .copied()
            .find(|id| self.surfs.get(id).is_some_and(|s| s.output == out));
        for id in have.iter().copied().filter(|id| Some(*id) != cur) {
            self.destroy(id);
        }
        match cur {
            Some(id) => {
                if fresh {
                    self.move_surface(id, r.x, r.y);
                    if let Some(s) = self.surfs.get_mut(&id) {
                        if s.w != r.w || s.h != r.h {
                            s.layer.set_size(r.w as u32, r.h as u32);
                        }
                        s.layer.commit();
                    }
                }
                self.dirty(&SKind::Halo);
            }
            None => {
                let id = self.mk(
                    SKind::Halo,
                    &out,
                    Layer::Background,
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
                    if let Ok(reg) = Region::new(&self.compositor) {
                        s.layer.wl_surface().set_input_region(Some(reg.wl_region()));
                    }
                    s.input = Some(vec![]);
                    s.input_set = s.input.clone();
                    s.layer.commit();
                }
                self.restack_above(&SKind::Halo);
            }
        }
        self.viz_sync();
    }

    /// спектр пришёл: бас — среднее нижних полос, быстро вверх и плавно вниз; кадр ~30 в секунду
    pub fn halo_viz(&mut self, bands: &[f32]) {
        if !breathing(&self.st) {
            return;
        }
        let bass = if bands.is_empty() {
            0.0
        } else {
            bands.iter().take(3).sum::<f32>() / bands.len().min(3) as f32
        };
        let h = &mut self.st.halo;
        h.bass = if bass > h.bass {
            bass
        } else {
            h.bass * 0.85 + bass * 0.15
        };
        if h.at.is_some_and(|t| t.elapsed().as_millis() < 33) {
            return;
        }
        h.at = Some(std::time::Instant::now());
        self.dirty(&SKind::Halo);
    }
}

/// вкладка: раздел «ореол»; возвращает низ
pub fn tab(ui: &mut Ui, st: &State, b: R) -> i32 {
    use crate::settings::opt_btn;
    use crate::ui::Act;
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let (lx, rx) = (b.x, b.x + half + 20);
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, "ореол");
    let sub = if st.cut.data.is_some() {
        "мягкое свечение цветом акцента вокруг объекта"
    } else {
        "нужны найденные объекты (выше)"
    };
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "ореол вокруг объекта",
        sub,
        s.halo,
        Act::SBool("halo"),
    );
    y += 50;
    opt_btn(
        ui,
        R::new(lx, y, half, 26),
        "ширина",
        crate::i18n::tr(
            SIZES
                .iter()
                .find(|x| x.0 == s.halo_size)
                .map(|x| x.1)
                .unwrap_or("средний"),
        ),
        Act::Drop("halo_size"),
    );
    y += 38;
    ui.toggle(
        R::new(b.x, y, b.w, 40),
        "дышит с басом",
        "яркость ореола идёт за низкими частотами любого звука",
        s.halo_bass,
        Act::SBool("halo_bass"),
    );
    let _ = rx;
    y + 40
}
