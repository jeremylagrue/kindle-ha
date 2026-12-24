//! What the panel knows (HA states), which screen is open, and the one suggestion of the moment.

use crate::clock::{civil, epoch, iso_epoch};
use crate::config::Config;
use crate::texts::Texts;
use kindle_ui::i18n::fill;
use serde_json::Value;
use std::collections::HashMap;

/// Open screen. Sub-screens close by themselves after `SUB_SCREEN_TIMEOUT` without a touch.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Main,
    RoofWindows,
    Fireplace,
    /// Set point screen: room index, proposed set point.
    SetPoint(usize, f64),
    Leaving,
}

/// Tiles of the action grid, in display order; only configured ones are shown.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Bright,
    Dim,
    Fireplace,
    Door,
    Coffee,
    RoofWindows,
    Away,
}

#[derive(Clone, Copy)]
pub enum Icon {
    Door,
    Air,
    Bolt,
    Bin,
    Flame,
    Suitcase,
}

/// Button of a suggestion: a service call, or the fireplace screen.
#[derive(Clone)]
pub enum Cta {
    /// Label, domain, service, entity.
    Service(String, &'static str, &'static str, String),
    Fireplace,
}

pub struct Suggestion {
    pub icon: Icon,
    pub title: String,
    pub detail: String,
    pub action: Option<Cta>,
}

pub struct State {
    pub cfg: Config,
    pub t: &'static Texts,
    pub values: HashMap<String, String>,
    pub attributes: HashMap<String, Value>,
    /// Last state change of each entity (seconds since the epoch).
    pub changes: HashMap<String, f64>,
    pub connected: bool,
    /// Battery level in %, charging.
    pub battery: Option<(u32, bool)>,
    pub view: View,
    /// Last roof window command: row, button (0 up, 1 stop, 2 down), time (epoch).
    pub window_sent: Option<(usize, usize, i64)>,
    /// Local time when HA was lost ("values from 10:42").
    pub disconnected_at: Option<String>,
}

impl State {
    pub fn new(cfg: Config, t: &'static Texts) -> State {
        State {
            cfg,
            t,
            values: HashMap::new(),
            attributes: HashMap::new(),
            changes: HashMap::new(),
            connected: false,
            battery: None,
            view: View::Main,
            window_sent: None,
            disconnected_at: None,
        }
    }

    pub fn num(&self, e: &str) -> Option<f64> {
        self.values.get(e).and_then(|s| s.parse().ok())
    }

    pub fn attr(&self, e: &str, a: &str) -> Option<&Value> {
        self.attributes.get(e).map(|v| &v[a]).filter(|v| !v.is_null())
    }

    pub fn attr_f64(&self, e: &str, a: &str) -> Option<f64> {
        self.attr(e, a).and_then(Value::as_f64)
    }

    pub fn attr_str(&self, e: &str, a: &str) -> Option<&str> {
        self.attr(e, a).and_then(Value::as_str)
    }

    pub fn is_on(&self, e: &str) -> bool {
        self.values.get(e).map(|s| s == "on").unwrap_or(false)
    }

    fn opt_on(&self, e: Option<&String>) -> bool {
        e.map(|e| self.is_on(e)).unwrap_or(false)
    }

    pub fn alert(&self) -> bool {
        self.opt_on(self.cfg.patio_door.as_ref().map(|p| &p.alert))
    }

    pub fn away(&self) -> bool {
        self.opt_on(self.cfg.away.as_ref().map(|a| &a.switch))
    }

    pub fn fire_lit(&self) -> bool {
        self.opt_on(self.cfg.fireplace.as_ref().map(|f| &f.fire))
    }

    /// Door countdown running.
    pub fn door_timer(&self) -> bool {
        let Some(d) = &self.cfg.door else { return false };
        self.values.get(&d.timer).map(|s| s == "active" || s == "paused").unwrap_or(false)
    }

    /// Active scene, deduced from the lights: Bright (lamps and spots), Dim (lamps only).
    pub fn scene(&self) -> Option<Action> {
        let s = self.cfg.scenes.as_ref()?;
        let all = |v: &[String]| !v.is_empty() && v.iter().all(|e| self.is_on(e));
        let none = |v: &[String]| !v.iter().any(|e| self.is_on(e));
        match (all(&s.lamps), all(&s.spots), none(&s.spots)) {
            (true, true, _) => Some(Action::Bright),
            (true, _, true) => Some(Action::Dim),
            _ => None,
        }
    }

    /// Configured action tiles, in display order.
    pub fn actions(&self) -> Vec<Action> {
        let c = &self.cfg;
        let mut v = vec![];
        if c.scenes.is_some() {
            v.extend([Action::Bright, Action::Dim]);
        }
        if c.fireplace.is_some() {
            v.push(Action::Fireplace);
        }
        if c.door.is_some() {
            v.push(Action::Door);
        }
        if c.coffee.is_some() {
            v.push(Action::Coffee);
        }
        if c.roof_windows.is_some() {
            v.push(Action::RoofWindows);
        }
        if c.away.is_some() {
            v.push(Action::Away);
        }
        v
    }

    /// Temperature of a room: the average of its sensors, else its thermostat.
    pub fn room_temperature(&self, i: usize) -> Option<f64> {
        let r = self.cfg.rooms.get(i)?;
        let v: Vec<f64> = r.temperature_sensors.iter().filter_map(|s| self.num(s)).collect();
        if v.is_empty() {
            self.attr_f64(&r.climate, "current_temperature")
        } else {
            Some(v.iter().sum::<f64>() / v.len() as f64)
        }
    }

    pub fn heating(&self, climate: &str) -> bool {
        self.attr_str(climate, "hvac_action") == Some("heating")
    }

    pub fn outside(&self) -> Option<f64> {
        self.attr_f64(self.cfg.weather.as_deref()?, "temperature")
    }

    fn offset(&self) -> i64 {
        self.cfg.utc_offset_sensor.as_deref().and_then(|s| self.num(s)).unwrap_or(0.0) as i64
    }

    /// Local month (1-12).
    pub fn local_month(&self) -> u32 {
        civil((epoch() + self.offset()).div_euclid(86_400)).1
    }

    /// Instant -> local time of day ("9 h 30" / "9:30").
    pub fn time_of(&self, t: i64) -> String {
        let s = (t + self.offset()).rem_euclid(86_400);
        self.t.time(s / 3600, (s % 3600) / 60)
    }

    /// Instant -> "14 h" if today, else "friday 14 h".
    pub fn day_time_of(&self, t: i64) -> String {
        let d = self.offset();
        let day = (t + d).div_euclid(86_400);
        if day == (epoch() + d).div_euclid(86_400) {
            self.time_of(t)
        } else {
            format!("{} {}", self.t.since_days[day.rem_euclid(7) as usize], self.time_of(t))
        }
    }

    /// Local clock ("14:04") and date ("Sunday 13 December").
    pub fn clock(&self) -> (String, String) {
        let t = epoch() + self.offset();
        let (days, s) = (t.div_euclid(86_400), t.rem_euclid(86_400));
        let (_, month, day) = civil(days);
        let date = self.t.date(days.rem_euclid(7) as usize, day, month);
        (format!("{}:{:02}", s / 3600, (s % 3600) / 60), date)
    }

    /// 21.54 -> "21,5°" / "21.5°".
    pub fn degrees(&self, v: f64) -> String {
        self.t.decimal(format!("{:.1}°", v))
    }

    /// Temperature change: "+2,5°", "−1,5°" or "steady" (under 0.3°).
    pub fn change(&self, d: f64) -> String {
        if d.abs() < 0.3 {
            self.t.steady.into()
        } else {
            self.t.decimal(format!("{}{:.1}°", if d > 0.0 { "+" } else { "−" }, d.abs()))
        }
    }

    /// Set point: "22" or "21,5".
    pub fn set_point(&self, v: f64) -> String {
        if (v - v.round()).abs() < 0.05 {
            format!("{:.0}", v)
        } else {
            self.t.decimal(format!("{:.1}", v))
        }
    }

    /// Fireplace advice title: "light around 10 am" -> "Light the fire around 10 am"; other texts capitalized.
    pub fn fire_title(&self, text: &str) -> String {
        let prefix = self.cfg.fireplace.as_ref().map(|f| format!("{} ", f.light_prefix)).unwrap_or_default();
        match text.strip_prefix(prefix.as_str()).filter(|_| !prefix.is_empty()) {
            Some(rest) => fill(self.t.fire_title, &[("rest", rest)]),
            None => text.chars().next().map(|c| c.to_uppercase().collect::<String>() + &text[c.len_utf8()..]).unwrap_or_default(),
        }
    }

    /// One suggestion at a time, the most useful, by priority.
    pub fn suggestion(&self) -> Option<Suggestion> {
        let (c, t) = (&self.cfg, self.t);
        // 0. Away mode: a reminder of what is in place (seen when coming back)
        if let Some(a) = c.away.as_ref().filter(|a| self.is_on(&a.switch)) {
            let since = self.changes.get(&a.switch).map(|lc| fill(t.since, &[("when", &self.day_time_of(*lc as i64))])).unwrap_or_default();
            return Some(Suggestion {
                icon: Icon::Suitcase,
                title: fill(t.away_title, &[("since", &since)]),
                detail: a.summary.clone(),
                action: None,
            });
        }
        // 1. Patio door open for 5 min or more while it is cool outside: a fact, not an order
        if let Some(p) = c.patio_door.as_ref().filter(|p| self.is_on(&p.sensor)) {
            let minutes = self.changes.get(&p.sensor).map(|lc| ((epoch() as f64 - lc) / 60.0) as i64).unwrap_or(0);
            if minutes >= 5 && self.outside().map(|o| o < 15.0).unwrap_or(true) {
                // Change since the door opened (temperatures kept by HA in the snapshot sensor)
                let before = |a: &str| p.snapshot.as_deref().and_then(|s| self.attr_f64(s, a));
                let changes: Vec<String> = p
                    .compare
                    .iter()
                    .filter_map(|(label, room, attribute)| {
                        let i = c.rooms.iter().position(|r| &r.name == room)?;
                        Some(format!("{} {}", label, self.change(self.room_temperature(i)? - before(attribute)?)))
                    })
                    .collect();
                let duration = if minutes < 60 { format!("{} min", minutes) } else { format!("{} h {:02}", minutes / 60, minutes % 60) };
                let outside = self.outside().map(|o| fill(t.outside_suffix, &[("t", &self.degrees(o))])).unwrap_or_default();
                let mut detail = fill(t.open_for, &[("duration", &duration), ("outside", &outside)]);
                if !changes.is_empty() {
                    detail += &format!(" · {}", changes.join(", "));
                }
                return Some(Suggestion { icon: Icon::Door, title: t.patio_open.into(), detail, action: None });
            }
        }
        // 2. Stale air in a room
        for r in &c.rooms {
            if let Some(co2) = r.co2.as_deref().and_then(|s| self.num(s)).filter(|v| *v > 1200.0) {
                let detail = fill(t.co2_detail, &[("ppm", &format!("{:.0}", co2)), ("room", &r.name)]);
                return Some(Suggestion { icon: Icon::Air, title: t.co2_title.into(), detail, action: None });
            }
        }
        // 3. Electricity peak now, or within 24 h
        if let Some(e) = &c.energy_peak {
            if self.is_on(&e.active) {
                let end = self.attr_str(&e.next, &e.end_attribute).and_then(iso_epoch);
                let title = match end {
                    Some(f) => fill(t.peak_until, &[("name", &e.name), ("time", &self.time_of(f))]),
                    None => fill(t.peak_now, &[("name", &e.name)]),
                };
                return Some(Suggestion { icon: Icon::Bolt, title, detail: t.peak_detail.into(), action: None });
            }
            if let Some(start) = self.values.get(&e.next).and_then(|s| iso_epoch(s)) {
                if start > epoch() && start - epoch() < 24 * 3600 {
                    let when = self.attr_str(&e.next, &e.text_attribute).unwrap_or(t.soon).to_string();
                    let fire = c
                        .fireplace
                        .as_ref()
                        .filter(|_| !self.fire_lit())
                        .map(|f| Cta::Service(t.i_lit_a_fire.into(), "input_boolean", "turn_on", f.fire.clone()));
                    return Some(Suggestion {
                        icon: Icon::Bolt,
                        title: fill(t.peak_next, &[("name", &e.name), ("when", &when)]),
                        detail: if c.fireplace.is_some() { t.peak_fire.into() } else { String::new() },
                        action: fire,
                    });
                }
            }
        }
        // 4. Waste collection reminder (the sensor decides when: e.g. the evening before until 7 am)
        if let Some(w) = &c.waste {
            if self.attr(&w.sensor, &w.reminder_attribute).and_then(Value::as_bool) == Some(true) {
                let types = self.attr_str(&w.sensor, &w.types_attribute).unwrap_or("").to_string();
                let day = self.attr_str(&w.sensor, &w.day_attribute).unwrap_or("").to_string();
                let winter = matches!(self.local_month(), 12 | 1 | 2 | 3);
                let (title, detail) = if w.bulky.as_deref() == Some(types.as_str()) {
                    (t.bulky_title.to_string(), t.bulky_detail.to_string())
                } else {
                    let plural = types.contains('+');
                    (
                        fill(if plural { t.bins_title } else { t.bin_title }, &[("types", &types.to_lowercase())]),
                        fill(t.bin_detail, &[("day", &day), ("snow", if winter { t.bin_snow } else { "" })]),
                    )
                };
                let action = Some(Cta::Service(t.bin_out.into(), "input_boolean", "turn_on", w.taken_out.clone()));
                return Some(Suggestion { icon: Icon::Bin, title, detail, action });
            }
        }
        // 5. A fire is advised today, and none is lit: the button opens the fireplace screen
        if let Some(f) = &c.fireplace {
            if let Some(text) = self.values.get(&f.forecast).filter(|s| s.starts_with(&f.light_prefix) && !s.contains(&f.tomorrow_word)) {
                if !self.fire_lit() {
                    let reason = self.attr_str(&f.forecast, &f.reason_attribute).unwrap_or("").to_string();
                    return Some(Suggestion {
                        icon: Icon::Flame,
                        title: self.fire_title(text),
                        detail: reason,
                        action: Some(Cta::Fireplace),
                    });
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kindle_ui::i18n::Lang;

    fn state() -> State {
        let cfg: Config = serde_json::from_str(include_str!("../home.example.json")).unwrap();
        State::new(cfg, crate::texts::texts(Lang::En))
    }

    #[test]
    fn nothing_to_suggest_when_all_is_quiet() {
        assert!(state().suggestion().is_none());
    }

    #[test]
    fn away_mode_comes_first() {
        let mut s = state();
        s.values.insert("input_boolean.away_mode".into(), "on".into());
        s.values.insert("sensor.living_room_co2".into(), "1500".into());
        let sug = s.suggestion().unwrap();
        assert!(sug.title.starts_with("Away mode"));
    }

    #[test]
    fn stale_air_names_the_room() {
        let mut s = state();
        s.values.insert("sensor.living_room_co2".into(), "1500".into());
        assert_eq!(s.suggestion().unwrap().detail, "CO₂ at 1500 ppm · Living room");
    }

    #[test]
    fn scene_is_deduced_from_lights() {
        let mut s = state();
        for l in ["light.lamp_left", "light.lamp_right"] {
            s.values.insert(l.into(), "on".into());
        }
        assert_eq!(s.scene(), Some(Action::Dim));
        for l in ["light.spot_left", "light.spot_right"] {
            s.values.insert(l.into(), "on".into());
        }
        assert_eq!(s.scene(), Some(Action::Bright));
    }

    #[test]
    fn only_configured_actions_are_shown() {
        assert_eq!(state().actions(), vec![Action::Bright, Action::Dim, Action::Coffee, Action::Away]);
    }

    #[test]
    fn dates_follow_the_language() {
        let date = |lang| crate::texts::texts(lang).date(3, 13, 12);
        assert_eq!(date(Lang::En), "Sunday December 13");
        assert_eq!(date(Lang::Fr), "Dimanche 13 décembre");
        assert_eq!(date(Lang::Lt), "Sekmadienis, gruodžio 13 d.");
        let mut s = state();
        s.t = crate::texts::texts(Lang::Lt);
        s.values.insert("input_boolean.away_mode".into(), "on".into());
        // Sunday 13 December 2026, 9:05 UTC
        s.changes.insert("input_boolean.away_mode".into(), 1_797_152_700.0);
        assert_eq!(s.suggestion().unwrap().title, "Išvykimo režimas nuo sekmadienio 9:05");
    }

    #[test]
    fn numbers_follow_the_language() {
        let mut s = state();
        assert_eq!(s.degrees(21.54), "21.5°");
        assert_eq!(s.change(0.1), "steady");
        s.t = crate::texts::texts(Lang::Fr);
        assert_eq!(s.degrees(21.54), "21,5°");
        assert_eq!(s.set_point(21.5), "21,5");
        assert_eq!(s.change(-1.5), "−1,5°");
        s.t = crate::texts::texts(Lang::Lt);
        assert_eq!(s.degrees(21.54), "21,5°");
        assert_eq!(s.t.hour(17), "17:00");
    }
}
