// Умная пауза (smart-pause-resume, встроен): играет один плеер MPRIS. Заиграл — остальные на паузу;
// замолк, встал или закрылся — через задержку продолжает тот, кого шелл поставил на паузу последним
// (стек). Поставленных на паузу руками шелл не продолжает, playerctld не трогает (он зеркалит
// активный плеер).
//
// Нить своя, на сигналах шины (NameOwnerChanged имён плееров, PropertiesChanged их статуса) — без
// опроса и без playerctl. Запускается при первом включении; выключили — стек забыт, имя на шине
// отдано, нить спит на сокете. Работает один: имя io.github.SmartPauseResume берётся без очереди,
// занято (второй шелл, отдельный демон) — шелл не вмешивается и пробует снова при событиях.

use crate::app::Msg;
use calloop::channel::Sender;
use std::collections::HashMap;
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MPRIS: &str = "org.mpris.MediaPlayer2.";
const MPRIS_PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER_IFACE: &str = "org.mpris.MediaPlayer2.Player";
const PROPS_IFACE: &str = "org.freedesktop.DBus.Properties";
const OWN_NAME: &str = "io.github.SmartPauseResume";
const IGNORED: &[&str] = &["org.mpris.MediaPlayer2.playerctld"];

/// что видно в настройках
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Run {
    #[default]
    Off,
    /// работает
    On,
    /// имя занято: другой шелл или отдельный smart-pause-resume
    Busy,
    /// шины нет
    NoBus,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cfg {
    pub on: bool,
    pub delay: Duration,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Playing,
    Paused,
    Stopped,
}

impl Status {
    fn parse(s: &str) -> Self {
        match s {
            "Playing" => Status::Playing,
            "Paused" => Status::Paused,
            _ => Status::Stopped,
        }
    }
}

/// логика без шины: call(имя, "Play"/"Pause") → удалось ли
pub struct Core {
    pub cfg: Cfg,
    /// работает ли сейчас (включено и имя наше)
    pub active: bool,
    /// полное имя плеера → статус
    status: HashMap<String, Status>,
    /// кого поставили на паузу сами, последний — в конце
    stack: Vec<String>,
    /// отложенные «замолк» — когда проверить
    timers: Vec<(Instant, String)>,
}

impl Core {
    pub fn new() -> Self {
        Core {
            cfg: Cfg::default(),
            active: false,
            status: HashMap::new(),
            stack: Vec::new(),
            timers: Vec::new(),
        }
    }

    /// перестал работать (выключили, имя ушло) — стек и таймеры забыты
    pub fn set_active(&mut self, on: bool) {
        self.active = on;
        if !on {
            self.stack.clear();
            self.timers.clear();
        }
    }

    /// плеер появился со статусом; заиграл — как старт
    pub fn added(&mut self, name: &str, st: Status, call: &mut impl FnMut(&str, &str) -> bool) {
        self.status.insert(name.to_string(), st);
        if st == Status::Playing {
            self.playing(name, call);
        }
    }

    pub fn removed(&mut self, name: &str, call: &mut impl FnMut(&str, &str) -> bool) {
        if self.status.remove(name).is_none() {
            return;
        }
        self.stack.retain(|n| n != name);
        self.timers.retain(|t| t.1 != name);
        self.resume_next(call);
    }

    pub fn changed(
        &mut self,
        name: &str,
        st: Status,
        now: Instant,
        call: &mut impl FnMut(&str, &str) -> bool,
    ) {
        let old = self.status.insert(name.to_string(), st);
        // статус приходит с каждой сменой метаданных, а свои Play/Pause уже записаны — только переходы
        if old == Some(st) {
            return;
        }
        match st {
            Status::Playing => self.playing(name, call),
            _ => {
                if self.active {
                    self.timers.push((now + self.cfg.delay, name.to_string()));
                }
            }
        }
    }

    /// ближайший отложенный «замолк»
    pub fn next_timer(&self) -> Option<Instant> {
        self.timers.iter().map(|t| t.0).min()
    }

    /// подошедшие таймеры: тот так и не заиграл — продолжить прошлого
    pub fn tick(&mut self, now: Instant, call: &mut impl FnMut(&str, &str) -> bool) {
        let due: Vec<String> = self
            .timers
            .iter()
            .filter(|t| t.0 <= now)
            .map(|t| t.1.clone())
            .collect();
        self.timers.retain(|t| t.0 > now);
        for name in due {
            if self.status.get(&name) == Some(&Status::Playing) {
                continue;
            }
            self.stack.retain(|n| *n != name);
            self.resume_next(call);
        }
    }

    fn playing(&mut self, cur: &str, call: &mut impl FnMut(&str, &str) -> bool) {
        if !self.active {
            return;
        }
        self.stack.retain(|n| n != cur);
        self.timers.retain(|t| t.1 != cur);
        let mut others: Vec<String> = self
            .status
            .iter()
            .filter(|(n, s)| n.as_str() != cur && **s == Status::Playing)
            .map(|(n, _)| n.clone())
            .collect();
        others.sort();
        for name in others {
            if call(&name, "Pause") {
                self.status.insert(name.clone(), Status::Paused);
                self.stack.retain(|n| *n != name);
                self.stack.push(name);
            }
        }
    }

    fn resume_next(&mut self, call: &mut impl FnMut(&str, &str) -> bool) {
        if !self.active {
            return;
        }
        // играет кто-то — продолжать некого
        if self.status.values().any(|s| *s == Status::Playing) {
            return;
        }
        while let Some(name) = self.stack.pop() {
            if !self.status.contains_key(&name) {
                continue;
            }
            if call(&name, "Play") {
                self.status.insert(name, Status::Playing);
                return;
            }
        }
    }
}

enum Ev {
    Cfg(Cfg),
    /// имя, старый владелец, новый ("" — нет)
    Owner(String, String, String),
    /// уникальное имя отправителя, статус
    Status(String, Status),
}

static TX: OnceLock<Mutex<mpsc::Sender<Ev>>> = OnceLock::new();
static LAST: Mutex<Option<Cfg>> = Mutex::new(None);

/// настройки сменились: включили впервые — нить стартует; дальше — только новые настройки
pub fn sync(cfg: Cfg, tx: &Sender<Msg>) {
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_ref() == Some(&cfg) {
            return;
        }
        // выключено и нить не запускалась — нечего будить
        if !cfg.on && TX.get().is_none() {
            *last = Some(cfg);
            return;
        }
        *last = Some(cfg.clone());
    }
    let s = TX.get_or_init(|| {
        let (s, r) = mpsc::channel();
        let tx = tx.clone();
        std::thread::Builder::new()
            .name("smartpause".into())
            .spawn(move || run(r, tx))
            .ok();
        Mutex::new(s)
    });
    let _ = s
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .send(Ev::Cfg(cfg));
}

fn value_str<'a>(v: &'a zbus::zvariant::Value<'a>) -> Option<&'a str> {
    match v {
        zbus::zvariant::Value::Str(s) => Some(s.as_str()),
        zbus::zvariant::Value::Value(inner) => value_str(inner),
        _ => None,
    }
}

fn run(rx: mpsc::Receiver<Ev>, ui: Sender<Msg>) {
    use zbus::blocking::{fdo::DBusProxy, MessageIterator};
    use zbus::fdo::{RequestNameFlags, RequestNameReply};
    let report = |r: Run| {
        let _ = ui.send(Msg::SmartPause(r));
    };
    let conn = match zbus::blocking::connection::Builder::session()
        .map(|b| b.method_timeout(Duration::from_secs(2)))
        .and_then(|b| b.build())
    {
        Ok(c) => c,
        Err(_) => {
            report(Run::NoBus);
            return;
        }
    };
    let (ev_tx, ev_rx) = mpsc::channel::<Ev>();
    // настройки — в тот же поток событий
    {
        let t = ev_tx.clone();
        std::thread::Builder::new()
            .name("smartpause-cfg".into())
            .spawn(move || {
                for e in rx {
                    if t.send(e).is_err() {
                        return;
                    }
                }
            })
            .ok();
    }
    // подписка до обхода имён: между ними ничего не проскочит
    let owners_rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")
        .and_then(|b| b.interface("org.freedesktop.DBus"))
        .and_then(|b| b.member("NameOwnerChanged"))
        .and_then(|b| b.arg0ns(MPRIS.trim_end_matches('.')))
        .map(|b| b.build());
    let props_rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(PROPS_IFACE)
        .and_then(|b| b.member("PropertiesChanged"))
        .and_then(|b| b.path(MPRIS_PATH))
        .map(|b| b.build());
    let (Ok(owners_rule), Ok(props_rule)) = (owners_rule, props_rule) else {
        report(Run::NoBus);
        return;
    };
    let (Ok(owners_it), Ok(props_it)) = (
        MessageIterator::for_match_rule(owners_rule, &conn, Some(64)),
        MessageIterator::for_match_rule(props_rule, &conn, Some(64)),
    ) else {
        report(Run::NoBus);
        return;
    };
    {
        let t = ev_tx.clone();
        std::thread::Builder::new()
            .name("smartpause-own".into())
            .spawn(move || {
                for m in owners_it.flatten() {
                    if let Ok((n, o, w)) = m.body().deserialize::<(String, String, String)>() {
                        if t.send(Ev::Owner(n, o, w)).is_err() {
                            return;
                        }
                    }
                }
            })
            .ok();
    }
    {
        let t = ev_tx.clone();
        std::thread::Builder::new()
            .name("smartpause-prop".into())
            .spawn(move || {
                for m in props_it.flatten() {
                    let h = m.header();
                    let Some(sender) = h.sender() else { continue };
                    let Ok((iface, changed, _)) = m.body().deserialize::<(
                        String,
                        HashMap<String, zbus::zvariant::OwnedValue>,
                        Vec<String>,
                    )>() else {
                        continue;
                    };
                    if iface != PLAYER_IFACE {
                        continue;
                    }
                    let Some(st) = changed.get("PlaybackStatus").and_then(|v| value_str(v)) else {
                        continue;
                    };
                    if t.send(Ev::Status(sender.to_string(), Status::parse(st)))
                        .is_err()
                    {
                        return;
                    }
                }
            })
            .ok();
    }
    drop(ev_tx);

    let mut core = Core::new();
    // полное имя → уникальное имя владельца
    let mut owners: HashMap<String, String> = HashMap::new();
    let mut want = false;
    let mut call = |name: &str, method: &str| {
        conn.call_method(Some(name), MPRIS_PATH, Some(PLAYER_IFACE), method, &())
            .is_ok()
    };
    let fetch = |name: &str| -> Status {
        let Ok(reply) = conn.call_method(
            Some(name),
            MPRIS_PATH,
            Some(PROPS_IFACE),
            "Get",
            &(PLAYER_IFACE, "PlaybackStatus"),
        ) else {
            return Status::Stopped;
        };
        match reply.body().deserialize::<zbus::zvariant::OwnedValue>() {
            Ok(v) => value_str(&v).map_or(Status::Stopped, Status::parse),
            Err(_) => Status::Stopped,
        }
    };
    // обход живых плееров
    if let Ok(p) = DBusProxy::new(&conn) {
        for n in p.list_names().unwrap_or_default() {
            let n = n.to_string();
            if !n.starts_with(MPRIS) || IGNORED.contains(&n.as_str()) {
                continue;
            }
            let Ok(bn) = zbus::names::BusName::try_from(n.as_str()) else {
                continue;
            };
            if let Ok(o) = p.get_name_owner(bn) {
                owners.insert(n.clone(), o.to_string());
                let st = fetch(&n);
                core.added(&n, st, &mut call);
            }
        }
    }
    // взять имя: наше — работаем; занято — ждём событий и пробуем снова
    let try_own = |core: &mut Core| -> Run {
        let r = conn.request_name_with_flags(OWN_NAME, RequestNameFlags::DoNotQueue.into());
        let ok = matches!(
            r,
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner)
        );
        core.set_active(ok);
        if ok {
            Run::On
        } else {
            Run::Busy
        }
    };
    loop {
        let ev = match core.next_timer() {
            Some(t) => match recv_until(&ev_rx, t) {
                Some(e) => Some(e),
                None => {
                    core.tick(Instant::now(), &mut call);
                    continue;
                }
            },
            None => match ev_rx.recv() {
                Ok(e) => Some(e),
                Err(_) => return,
            },
        };
        let Some(ev) = ev else { continue };
        // имя было занято — может, освободилось
        if want && !core.active && !matches!(ev, Ev::Cfg(_)) && try_own(&mut core) == Run::On {
            report(Run::On);
        }
        match ev {
            Ev::Cfg(c) => {
                let was = want;
                want = c.on;
                core.cfg = c;
                if want && !was {
                    report(try_own(&mut core));
                } else if !want && was {
                    let _ = conn.release_name(OWN_NAME);
                    core.set_active(false);
                    report(Run::Off);
                }
            }
            Ev::Owner(n, old, new) => {
                if IGNORED.contains(&n.as_str()) || !n.starts_with(MPRIS) || old == new {
                    continue;
                }
                if !old.is_empty() {
                    owners.remove(&n);
                    core.removed(&n, &mut call);
                }
                if !new.is_empty() {
                    owners.insert(n.clone(), new);
                    let st = fetch(&n);
                    core.added(&n, st, &mut call);
                }
            }
            Ev::Status(sender, st) => {
                let names: Vec<String> = owners
                    .iter()
                    .filter(|(_, o)| **o == sender)
                    .map(|(n, _)| n.clone())
                    .collect();
                for n in names {
                    core.changed(&n, st, Instant::now(), &mut call);
                }
            }
        }
    }
}

/// событие до срока; None — срок вышел
fn recv_until(rx: &mpsc::Receiver<Ev>, t: Instant) -> Option<Ev> {
    let d = t.saturating_duration_since(Instant::now());
    rx.recv_timeout(d).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        log: Vec<String>,
    }

    fn core() -> Core {
        let mut c = Core::new();
        c.cfg = Cfg {
            on: true,
            delay: Duration::from_millis(600),
        };
        c.set_active(true);
        c
    }

    macro_rules! call {
        ($f:expr) => {
            &mut |n: &str, m: &str| {
                $f.log.push(format!("{m} {n}"));
                true
            }
        };
    }

    #[test]
    fn start_pauses_others_and_stop_resumes_after_delay() {
        let mut c = core();
        let mut f = Fake { log: vec![] };
        let t0 = Instant::now();
        c.added("sp", Status::Playing, call!(f));
        c.added("ff", Status::Paused, call!(f));
        c.changed("ff", Status::Playing, t0, call!(f));
        assert_eq!(f.log, ["Pause sp"]);
        // Pause сам пришлёт Paused — не переход
        c.changed("sp", Status::Paused, t0, call!(f));
        c.changed("ff", Status::Paused, t0, call!(f));
        c.tick(t0 + Duration::from_millis(300), call!(f));
        assert_eq!(f.log.len(), 1, "рано");
        c.tick(t0 + Duration::from_millis(700), call!(f));
        assert_eq!(f.log, ["Pause sp", "Play sp"]);
    }

    #[test]
    fn short_pause_does_not_resume() {
        let mut c = core();
        let mut f = Fake { log: vec![] };
        let t0 = Instant::now();
        c.added("sp", Status::Playing, call!(f));
        c.added("ff", Status::Playing, call!(f));
        c.changed("ff", Status::Paused, t0, call!(f));
        c.changed(
            "ff",
            Status::Playing,
            t0 + Duration::from_millis(200),
            call!(f),
        );
        c.tick(t0 + Duration::from_secs(1), call!(f));
        assert_eq!(f.log, ["Pause sp"]);
    }

    #[test]
    fn hand_paused_player_stays_paused() {
        let mut c = core();
        let mut f = Fake { log: vec![] };
        let t0 = Instant::now();
        c.added("sp", Status::Playing, call!(f));
        c.changed("sp", Status::Paused, t0, call!(f));
        c.tick(t0 + Duration::from_secs(1), call!(f));
        assert!(f.log.is_empty());
    }

    #[test]
    fn closing_resumes_last_paused() {
        let mut c = core();
        let mut f = Fake { log: vec![] };
        c.added("a", Status::Playing, call!(f));
        c.added("b", Status::Playing, call!(f));
        c.added("c", Status::Playing, call!(f));
        // a стал на паузу из-за b, b — из-за c
        assert_eq!(f.log, ["Pause a", "Pause b"]);
        c.removed("c", call!(f));
        assert_eq!(f.log.last().unwrap(), "Play b");
    }

    #[test]
    fn off_forgets_the_stack() {
        let mut c = core();
        let mut f = Fake { log: vec![] };
        c.added("a", Status::Playing, call!(f));
        c.added("b", Status::Playing, call!(f));
        c.set_active(false);
        c.set_active(true);
        c.removed("b", call!(f));
        assert_eq!(f.log, ["Pause a"]);
    }
}
