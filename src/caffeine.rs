// «Кофеин» действует до повторного щелчка или выхода из шелла.
// Wayland отвечает за простой на экранах, logind — за IdleAction системы.
// Явный сон, закрытие крышки и блокировка вручную остаются доступны.
use crate::app::{App, Msg, SKind};
use crate::shellsurf::Shell;
use wayland_client::QueueHandle;
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};
use zbus::zvariant::OwnedFd;

pub(crate) type Manager = ZwpIdleInhibitManagerV1;
pub(crate) type Inhibitor = ZwpIdleInhibitorV1;
wayland_client::delegate_noop!(App: Manager);
wayland_client::delegate_noop!(App: Inhibitor);

#[derive(Default)]
pub struct Caffeine {
    pub on: bool,
    generation: u64,
    fd: Option<OwnedFd>,
}

impl Caffeine {
    pub(crate) fn bind(
        &self,
        mgr: Option<&Manager>,
        qh: &QueueHandle<App>,
        kind: &SKind,
        layer: &Shell,
    ) -> Option<Inhibitor> {
        // Видимая поверхность каждого монитора, в том числе после горячего подключения.
        if self.on && matches!(kind, SKind::Bar | SKind::Wall) {
            return Some(mgr?.create_inhibitor(layer.wl_surface(), qh, ()));
        }
        None
    }
}

impl App {
    pub fn toggle_caffeine(&mut self) {
        let c = &mut self.st.caffeine;
        c.on = !c.on;
        c.generation = c.generation.wrapping_add(1);
        if c.on {
            let gen = c.generation;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let fd = crate::net::system().and_then(|conn| {
                    crate::sleep::logind_inhibit(&conn, "idle", "кофеин", "block")
                });
                let _ = tx.send(Msg::Caffeine(gen, fd));
            });
        } else {
            c.fd = None;
        }
        for s in self.surfs.values_mut() {
            if let Some(i) = s.inhibitor.take() {
                i.destroy();
            }
            s.inhibitor = c.bind(self.inhibit_mgr.as_ref(), &self.qh, &s.kind, &s.layer);
        }
        self.setup_idle();
        self.dirty_where(|k| matches!(k, SKind::Bar | SKind::Popup));
    }

    pub(crate) fn caffeine_ready(&mut self, gen: u64, fd: Option<OwnedFd>) {
        // Поздний ответ после выключения: fd закроется сразу.
        if self.st.caffeine.generation != gen || !self.st.caffeine.on {
            return;
        }
        if fd.is_none() && self.inhibit_mgr.is_none() {
            self.toggle_caffeine();
            self.toast_note("кофеин", "не удалось отключить сон при простое");
        } else {
            self.st.caffeine.fd = fd;
        }
    }
}
