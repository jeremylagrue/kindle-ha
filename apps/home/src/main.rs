//! home — Home Assistant wall panel for a Kindle Paperwhite 2, in landscape (1024 × 758).
//!
//! Draws its own interface, receives HA state changes live over the WebSocket, reads the touchscreen and drives
//! scenes, thermostats, roof windows, a door lock… What the panel shows is described by `home.json` in the app
//! folder (see `home.example.json` and `config.rs`); texts are in `texts.rs`.
//!
//! On the Paperwhite it is started by `kindle/app.sh` (folder `/mnt/us/hadash`); on a Kindle Touch by the launcher
//! (`kindle/touch/launcher.sh`, folder `/mnt/us/kindle-ha/apps/home`), where `kindle_ui::display` downscales the frame (0.78) and
//! touches follow.
//!
//! Preview on a computer (`tools/preview.sh`): `HOME_PREVIEW=setpoint:<room>|windows|fireplace|leaving`,
//! `HOME_PREVIEW_PATIO=<minutes open>`, `HOME_PREVIEW_AWAY=<hours>`, `HOME_PREVIEW_PEAK=<hours left>`.

mod clock;
mod config;
mod draw;
mod state;
mod texts;

use clock::{epoch, epoch_iso};
use draw::{action_rect, back_rect, confirm_rects, cta_rect, fire_button_rect, plus_minus_rects, room_rect, window_button_rect};
use kindle_ui::canvas::{Canvas, Fonts};
use kindle_ui::screen::{app_dir, setting, Model, Screen};
use kindle_ui::widgets::inside;
use kindle_ui::{display, ha, i18n, input};
use serde_json::{json, Value};
use state::{Action, Cta, State, View};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

pub const BUILD: u32 = 25;
const DEFAULT_DIR: &str = "/mnt/us/kindle-ha/apps/home";
/// Written on a deliberate exit (3 s press): the Paperwhite scripts do not restart the app until the next boot.
const PAUSE_FILE: &str = "/tmp/kindle-ha-pause";
/// Written when the power button is pressed: the Paperwhite scripts give the Kindle back its UI and real sleep.
const SLEEP_FILE: &str = "/tmp/kindle-ha-sleep";
/// The touched roof window button stays black this long (seconds).
pub const SENT_HIGHLIGHT: i64 = 3;
/// Sub-screens close by themselves (= Cancel) after this many seconds without a touch.
pub const SUB_SCREEN_TIMEOUT: u64 = 30;
/// Set points in whole degrees.
const SET_POINT_STEP: f64 = 1.0;

enum Event {
    Ha(ha::Message),
    Touch(input::Touch),
    Power,
}

fn lipc(prop: &str, value: Option<&str>) -> String {
    let mut c = Command::new(if value.is_some() { "lipc-set-prop" } else { "lipc-get-prop" });
    c.args(["com.lab126.powerd", prop]);
    if let Some(v) = value {
        c.arg(v);
    }
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn battery() -> Option<(u32, bool)> {
    let level = lipc("battLevel", None).parse().ok()?;
    Some((level, lipc("isCharging", None) == "1"))
}

/// Acts on a touch. Returns true if the screen should be redrawn at once.
fn touch(s: &mut State, ha: &ha::Ha, x: i32, y: i32) -> bool {
    if s.alert() {
        return false; // during the alert, touches are ignored: the door must be closed
    }
    let (cancel, confirm) = confirm_rects();
    match s.view {
        View::RoofWindows => {
            let Some(rw) = &s.cfg.roof_windows else { return false };
            // up / ■ / down per row, Back; the rest is ignored
            let hit =
                (0..rw.rows.len().min(2)).flat_map(|i| (0..3).map(move |b| (i, b))).find(|(i, b)| inside(window_button_rect(*i, *b), x, y));
            if let Some((i, b)) = hit {
                let script = rw.rows[i].scripts[b].clone();
                eprintln!("home: {} → {}", rw.rows[i].name, script);
                s.window_sent = Some((i, b, epoch()));
                ha.service("script", "turn_on", &script);
            } else if inside(back_rect(), x, y) {
                s.view = View::Main;
            } else {
                return false;
            }
        }
        View::Fireplace => {
            let Some(fire) = s.cfg.fireplace.as_ref().map(|f| f.fire.clone()) else { return false };
            if inside(fire_button_rect(), x, y) {
                let light = !s.fire_lit();
                eprintln!("home: fire → {}", if light { "lit" } else { "cancelled" });
                // Shown at once, HA confirms over the WebSocket
                s.values.insert(fire.clone(), if light { "on" } else { "off" }.into());
                s.changes.insert(fire.clone(), epoch() as f64);
                ha.service("input_boolean", if light { "turn_on" } else { "turn_off" }, &fire);
            } else if inside(back_rect(), x, y) {
                s.view = View::Main;
            } else {
                return false;
            }
        }
        View::Leaving => {
            let Some(switch) = s.cfg.away.as_ref().map(|a| a.switch.clone()) else { return false };
            if inside(cancel, x, y) {
                s.view = View::Main;
            } else if inside(confirm, x, y) {
                eprintln!("home: away mode → on");
                s.view = View::Main;
                s.values.insert(switch.clone(), "on".into());
                s.changes.insert(switch.clone(), epoch() as f64);
                ha.service("input_boolean", "turn_on", &switch);
            } else {
                return false;
            }
        }
        View::SetPoint(room, value) => {
            let climate = s.cfg.rooms[room].climate.clone();
            let min = s.attr_f64(&climate, "min_temp").unwrap_or(5.0);
            let max = s.attr_f64(&climate, "max_temp").unwrap_or(30.0);
            let (minus, plus) = plus_minus_rects();
            if inside(minus, x, y) {
                s.view = View::SetPoint(room, (value - SET_POINT_STEP).max(min));
            } else if inside(plus, x, y) {
                s.view = View::SetPoint(room, (value + SET_POINT_STEP).min(max));
            } else if inside(cancel, x, y) {
                s.view = View::Main;
            } else if inside(confirm, x, y) {
                eprintln!("home: {} → set point {}", s.cfg.rooms[room].name, value);
                ha.service_data("climate", "set_temperature", &climate, json!({"temperature": value}));
                if let Some(a) = s.attributes.get_mut(&climate).and_then(Value::as_object_mut) {
                    a.insert("temperature".into(), json!(value));
                }
                s.view = View::Main;
            } else {
                return false;
            }
        }
        View::Main => return touch_main(s, ha, x, y),
    }
    true
}

fn touch_main(s: &mut State, ha: &ha::Ha, x: i32, y: i32) -> bool {
    if let Some(i) = (0..s.cfg.rooms.len().min(7)).find(|i| inside(room_rect(*i), x, y)) {
        let current = s.attr_f64(&s.cfg.rooms[i].climate, "temperature").unwrap_or(20.0);
        s.view = View::SetPoint(i, (current / SET_POINT_STEP).round() * SET_POINT_STEP);
        return true;
    }
    if inside(cta_rect(), x, y) {
        // Button of the suggestion (e.g. "I lit a fire")
        return match s.suggestion().and_then(|sg| sg.action) {
            Some(Cta::Fireplace) => {
                s.view = View::Fireplace;
                true
            }
            Some(Cta::Service(label, domain, service, entity)) => {
                eprintln!("home: suggestion → {}", label);
                s.values.insert(entity.clone(), "on".into());
                if let Some(w) = &s.cfg.waste {
                    if entity == w.taken_out {
                        let (sensor, attr) = (w.sensor.clone(), w.reminder_attribute.clone());
                        if let Some(a) = s.attributes.get_mut(&sensor).and_then(Value::as_object_mut) {
                            a.insert(attr, json!(false));
                        }
                    }
                }
                ha.service(domain, service, &entity);
                true
            }
            None => false,
        };
    }
    let actions = s.actions();
    let Some(action) = (0..actions.len()).find(|k| inside(action_rect(*k), x, y)).map(|k| actions[k]) else { return false };
    match action {
        Action::Bright | Action::Dim => {
            let Some(sc) = &s.cfg.scenes else { return false };
            // The active scene again: everything off
            let (scene, lamps, spots) = if s.scene() == Some(action) {
                (sc.off.clone(), false, false)
            } else if action == Action::Bright {
                (sc.bright.clone(), true, true)
            } else {
                (sc.dim.clone(), true, false)
            };
            eprintln!("home: scene → {}", scene);
            // Show the expected result at once, HA confirms over the WebSocket
            let (l, sp) = (sc.lamps.clone(), sc.spots.clone());
            for e in l {
                s.values.insert(e, if lamps { "on" } else { "off" }.into());
            }
            for e in sp {
                s.values.insert(e, if spots { "on" } else { "off" }.into());
            }
            ha.service("scene", "turn_on", &scene);
        }
        Action::Coffee => {
            let Some(sw) = s.cfg.coffee.as_ref().map(|c| c.switch.clone()) else { return false };
            let on = !s.is_on(&sw);
            eprintln!("home: coffee → {}", if on { "on" } else { "off" });
            // Shown at once (the countdown starts now)
            s.values.insert(sw.clone(), if on { "on" } else { "off" }.into());
            s.changes.insert(sw.clone(), epoch() as f64);
            ha.service("switch", if on { "turn_on" } else { "turn_off" }, &sw);
        }
        Action::RoofWindows => {
            s.view = View::RoofWindows;
            s.window_sent = None;
        }
        Action::Fireplace => s.view = View::Fireplace,
        Action::Door => {
            let Some((script, timer)) = s.cfg.door.as_ref().map(|d| (d.script.clone(), d.timer.clone())) else { return false };
            // The HA script decides (timer running → lock again, otherwise open for a while)
            let lock_again = s.door_timer();
            eprintln!("home: door → {}", if lock_again { "lock again" } else { "open" });
            s.attributes.remove(&timer);
            if lock_again {
                s.values.insert(timer, "idle".into());
            } else {
                s.values.insert(timer.clone(), "active".into());
                s.changes.insert(timer, epoch() as f64);
            }
            ha.service("script", "turn_on", &script);
        }
        Action::Away => {
            let Some(switch) = s.cfg.away.as_ref().map(|a| a.switch.clone()) else { return false };
            if s.away() {
                // Coming back: one touch, no confirmation (no risk)
                eprintln!("home: away mode → off");
                s.values.insert(switch.clone(), "off".into());
                ha.service("input_boolean", "turn_off", &switch);
            } else {
                s.view = View::Leaving;
            }
        }
    }
    true
}

/// Preview overrides (computer only): fake states injected as HA updates arrive.
struct Preview {
    patio_minutes: Option<f64>,
    away_hours: Option<f64>,
    peak_hours: Option<f64>,
}

impl Preview {
    fn from_env() -> Preview {
        let n = |v: &str| std::env::var(v).ok().and_then(|v| v.parse::<f64>().ok());
        Preview { patio_minutes: n("HOME_PREVIEW_PATIO"), away_hours: n("HOME_PREVIEW_AWAY"), peak_hours: n("HOME_PREVIEW_PEAK") }
    }

    fn apply(&self, s: &mut State, id: &str) {
        let now = epoch() as f64;
        if let Some(m) = self.patio_minutes.filter(|_| s.cfg.patio_door.as_ref().map(|p| p.sensor == id).unwrap_or(false)) {
            s.values.insert(id.into(), "on".into());
            s.changes.insert(id.into(), now - m * 60.0);
        }
        if let Some(h) = self.away_hours.filter(|_| s.cfg.away.as_ref().map(|a| a.switch == id).unwrap_or(false)) {
            s.values.insert(id.into(), "on".into());
            s.changes.insert(id.into(), now - h * 3600.0);
        }
        if let Some((h, next, end)) = self
            .peak_hours
            .and_then(|h| s.cfg.energy_peak.as_ref().filter(|e| e.active == id).map(|e| (h, e.next.clone(), e.end_attribute.clone())))
        {
            s.values.insert(id.into(), "on".into());
            s.attributes.insert(next, json!({ end: epoch_iso(epoch() + (h * 3600.0) as i64) }));
        }
    }
}

fn main() {
    let dir = app_dir(DEFAULT_DIR);
    let t = texts::texts(i18n::lang(&dir));
    eprintln!("home: build {}", BUILD);
    let token = setting("HA_TOKEN", &dir, "token").expect("no Home Assistant token");
    let cfg = config::Config::load(&dir);
    let portrait = cfg.orientation == config::Orientation::Portrait;
    draw::set_portrait(portrait);

    let (tx, rx) = channel();
    let (tx_ha, rx_ha) = channel();
    let (tx_touch, rx_touch) = channel();
    let (tx_power, rx_power) = channel();
    // Fixed layout: Paperwhite 2, landscape (1024 × 758) or portrait (758 × 1024)
    let screen = Screen::new(Model::Paperwhite2, !portrait);
    let ha = ha::connect(&dir, token, cfg.entities(), tx_ha);
    input::listen(tx_touch, screen, setting("TOUCH", &dir, "touch").unwrap_or_default());
    input::home_button(tx_power);
    let t1 = tx.clone();
    std::thread::spawn(move || rx_ha.into_iter().for_each(|m| drop(t1.send(Event::Ha(m)))));
    let t2 = tx.clone();
    std::thread::spawn(move || rx_power.into_iter().for_each(|_| drop(t2.send(Event::Power))));
    std::thread::spawn(move || rx_touch.into_iter().for_each(|m| drop(tx.send(Event::Touch(m)))));

    let mut fonts = Fonts::load();
    let mut canvas = Canvas::new(&screen);
    let mut s = State::new(cfg, t);
    s.battery = battery();
    s.view = match std::env::var("HOME_PREVIEW").ok().as_deref() {
        Some("windows") => View::RoofWindows,
        Some("fireplace") => View::Fireplace,
        Some("leaving") => View::Leaving,
        Some(v) => v
            .strip_prefix("setpoint:")
            .and_then(|i| i.parse::<usize>().ok())
            .filter(|i| *i < s.cfg.rooms.len())
            .map(|i| View::SetPoint(i, 20.0))
            .unwrap_or(View::Main),
        None => View::Main,
    };
    let preview = Preview::from_env();
    let mut last_touch = Instant::now();
    let mut updates = 0u32;
    let mut redraw = true;
    let mut in_alert = false;
    let mut flash_next = false;

    loop {
        // Pending changes: wait for 250 ms of calm to group bursts (a scene switching 4 lights) into one update.
        // Otherwise wake up at the next minute.
        let mut wait = if redraw { Duration::from_millis(250) } else { Duration::from_secs(60 - (epoch() % 60) as u64) };
        if let Some((_, _, when)) = s.window_sent.filter(|_| s.view == View::RoofWindows) {
            let left = when + SENT_HIGHLIGHT - epoch();
            if left >= 0 {
                wait = wait.min(Duration::from_millis(left as u64 * 1000 + 300));
            }
        }
        if s.view != View::Main {
            if last_touch.elapsed().as_secs() >= SUB_SCREEN_TIMEOUT {
                s.view = View::Main;
                redraw = true;
            } else {
                wait = wait.min(Duration::from_secs(SUB_SCREEN_TIMEOUT - last_touch.elapsed().as_secs() + 1));
            }
        }
        match rx.recv_timeout(wait) {
            Ok(Event::Ha(ha::Message::Connected(c))) => {
                // The first frame is drawn before HA's states arrive: flash again once they are in
                if c && !s.connected {
                    flash_next = true;
                }
                if !c && s.connected {
                    s.disconnected_at = Some(s.time_of(epoch()));
                }
                s.connected = c;
                redraw = true;
            }
            Ok(Event::Ha(ha::Message::State(id, state, attrs, lc))) => {
                if !state.is_empty() {
                    s.values.insert(id.clone(), state);
                }
                if let Some(lc) = lc {
                    s.changes.insert(id.clone(), lc);
                }
                preview.apply(&mut s, &id);
                if let Some(obj) = attrs.as_object() {
                    let target = s.attributes.entry(id).or_insert_with(|| Value::Object(Default::default()));
                    if let Some(t) = target.as_object_mut() {
                        for (k, v) in obj {
                            t.insert(k.clone(), v.clone());
                        }
                    }
                }
                redraw = true;
            }
            Ok(Event::Touch(tc)) => {
                last_touch = Instant::now();
                if tc.duration_ms >= 3000 {
                    eprintln!("home: exit requested (paused until the next boot)");
                    let _ = std::fs::write(PAUSE_FILE, "");
                    std::process::exit(0);
                }
                if touch(&mut s, &ha, tc.x, tc.y) {
                    draw::screen(&mut canvas, &mut fonts, &s);
                    let _ = display::show_with(&canvas, false, display::Waveform::Gray);
                }
            }
            Ok(Event::Power) => {
                // Power button (Paperwhite) or Home button (Kindle Touch): the app exits. On the Paperwhite, app.sh
                // gives the Kindle back its UI and real sleep; on the Touch, the launcher shows its home screen.
                eprintln!("home: button → exit");
                let _ = std::fs::write(SLEEP_FILE, "");
                std::process::exit(0);
            }
            Err(RecvTimeoutError::Timeout) if redraw => {
                draw::screen(&mut canvas, &mut fonts, &s);
                updates += 1;
                // Entering or leaving the alert: full refresh for a clean screen
                let alert = s.alert();
                let flash = updates % 30 == 1 || alert != in_alert || std::mem::take(&mut flash_next);
                in_alert = alert;
                // Always GL16: a calm panel, and its frames are full of gray (tiles, and the downscale on a Kindle
                // Touch). DU left the previous texts on the panel when HA's states replaced the first frame.
                if let Err(e) = display::show_with(&canvas, flash, display::Waveform::Gray) {
                    eprintln!("home: display: {}", e);
                }
                redraw = false;
            }
            Err(RecvTimeoutError::Timeout) => {
                // New minute: clock, time-dependent suggestions, restart request
                redraw = true;
                if Path::new(&format!("{}/restart", dir)).exists() {
                    eprintln!("home: restart requested");
                    std::process::exit(0);
                }
                // Never sleep by itself: only the power button puts the Kindle to sleep
                s.battery = battery();
                lipc("preventScreenSaver", Some("1"));
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}
