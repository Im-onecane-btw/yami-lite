// power-profiles-daemon и совместимые реализации (например, tuned-ppd).
use crate::app::{App, Msg};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};
use std::collections::HashMap;
use zbus::{blocking::Proxy, zvariant::OwnedValue};

type Mode = (&'static str, &'static str, &'static str);
const MODES: &[Mode] = &[
    ("power-saver", "низкий", "меньше шума и расхода энергии"),
    ("balanced", "стандарт", "баланс мощности и расхода"),
    ("performance", "максимум", "выше мощность и расход энергии"),
];

pub struct Profiles {
    available: Vec<Mode>,
    active: String,
}

impl Profiles {
    fn read(proxy: &Proxy<'_>) -> Option<Self> {
        let rows: Vec<HashMap<String, OwnedValue>> = proxy.get_property("Profiles").ok()?;
        let available: Vec<_> = MODES
            .iter()
            .copied()
            .filter(|(id, _, _)| {
                rows.iter().any(|row| {
                    row.get("Profile").and_then(|s| <&str>::try_from(s).ok()) == Some(*id)
                })
            })
            .collect();
        if available.is_empty() {
            return None;
        }
        Some(Self {
            available,
            active: proxy.get_property("ActiveProfile").ok()?,
        })
    }

    pub fn draw(&self, ui: &mut Ui, r: R, busy: bool) {
        let mut hint = "";
        let n = self.available.len() as i32;
        for (i, &(id, label, desc)) in self.available.iter().enumerate() {
            let col = i as i32;
            let x = r.x + col * (r.w + 6) / n;
            let right = r.x + (col + 1) * (r.w + 6) / n - 6;
            let active = self.active == id;
            let hover = ui.button(
                R::new(x, r.y, right - x, 28),
                label,
                "",
                Tone::Plain,
                active,
                !busy,
                Act::PowerProfile(id),
            );
            if hover || (hint.is_empty() && active) {
                hint = desc;
            }
        }
        ui.text_in(PX, R::new(r.x, r.y + 34, r.w, 22), hint, ui.t.text_dim);
    }
}

// Читаем по запросу. Авторизация смены профиля может занять время, поэтому
// ни чтение, ни запись не должны блокировать цикл Wayland.
fn query(request: Option<&str>) -> Option<Profiles> {
    let bus = crate::net::system()?;
    for (name, path) in [
        (
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
        ),
        ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
    ] {
        let Ok(proxy) = Proxy::new(&bus, name, path, name) else {
            continue;
        };
        let Some(profiles) = Profiles::read(&proxy) else {
            continue;
        };
        if let Some(id) = request
            .filter(|id| profiles.active != *id && profiles.available.iter().any(|m| m.0 == *id))
        {
            if proxy.set_property("ActiveProfile", id).is_err() {
                return Some(profiles);
            }
            // Отобразить фактический режим, в том числе при отказе polkit.
            return Profiles::read(&Proxy::new(&bus, name, path, name).ok()?);
        }
        return Some(profiles);
    }
    None
}

impl App {
    pub fn power_profiles(&mut self, request: Option<&'static str>) {
        if self.st.profiles_busy || self.st.sys.bat.is_none() {
            return;
        }
        let tx = self.tx.clone();
        self.st.profiles_busy = std::thread::Builder::new()
            .name("power-profiles".into())
            .spawn(move || {
                let profiles = query(request);
                let failed =
                    request.is_some_and(|id| profiles.as_ref().is_none_or(|p| p.active != id));
                let _ = tx.send(Msg::Profiles(profiles, failed));
            })
            .is_ok();
    }
}
