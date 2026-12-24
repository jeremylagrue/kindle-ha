//! Everything specific to one house, read from `home.json` in the app folder (see `home.example.json`).
//!
//! Every block is optional: a missing block removes its tile, screen or suggestion. Entity IDs are Home Assistant
//! entity IDs. Free texts (`summary`, `details`, names) are shown as written, in the language of the house.

use serde::Deserialize;

#[derive(Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    #[default]
    Landscape,
    Portrait,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Screen orientation (default landscape): 1024 × 758, or portrait 758 × 1024 with three columns of tiles.
    pub orientation: Orientation,
    /// Header title (default: the language's "Home").
    pub title: Option<String>,
    /// Sensor holding the local UTC offset in seconds (the Kindle clock runs in UTC).
    pub utc_offset_sensor: Option<String>,
    /// `weather.*` entity: outside temperature and sky.
    pub weather: Option<String>,
    /// Heated rooms, up to 7 tiles (4 columns, 2 rows; 3 columns in portrait; the 8th tile is the outside one).
    pub rooms: Vec<Room>,
    pub outside: Outside,
    pub scenes: Option<Scenes>,
    pub fireplace: Option<Fireplace>,
    pub door: Option<Door>,
    pub coffee: Option<Coffee>,
    pub roof_windows: Option<RoofWindows>,
    pub away: Option<Away>,
    pub patio_door: Option<PatioDoor>,
    pub energy_peak: Option<EnergyPeak>,
    pub waste: Option<Waste>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Room {
    pub name: String,
    /// `climate.*` entity: set point, current temperature, heating.
    pub climate: String,
    /// Average of these sensors instead of the thermostat's own temperature.
    pub temperature_sensors: Vec<String>,
    pub humidity: Option<String>,
    /// CO₂ sensor: "Air quality" hint on the tile, and a suggestion above 1200 ppm.
    pub co2: Option<String>,
    /// Timer after which HA brings the room back to `temperature` (shown as "18 in 12 min").
    pub return_timer: Option<ReturnTimer>,
}

#[derive(Deserialize, Default, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct ReturnTimer {
    pub timer: String,
    pub temperature: f64,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Outside {
    /// Feels-like temperature, shown when it differs by 1° or more.
    pub feels_like: Option<String>,
    /// Tonight's minimum.
    pub night_min: Option<String>,
}

/// Two lighting scenes for the main room; touching the active one runs `off`.
#[derive(Deserialize, Default, Debug)]
#[serde(deny_unknown_fields)]
pub struct Scenes {
    /// Lamps (on in both scenes) and spots (on in the bright scene only): the active scene is deduced from them.
    pub lamps: Vec<String>,
    pub spots: Vec<String>,
    pub bright: String,
    pub dim: String,
    pub off: String,
}

/// Fireplace advice: a sensor computed by HA, and a switch "fire lit" set by hand.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Fireplace {
    /// State: advice text, e.g. "light around 10 am"; attributes: `reason_attribute` (text), `hour_attribute`
    /// (advised hour), `hours_attribute` (next 12 hours: `{h, t, n, c, <day_key>}` = hour, temperature, cloud %,
    /// condition, daylight).
    pub forecast: String,
    pub fire: String,
    /// The state starts with this word when a fire is advised.
    #[serde(default = "light")]
    pub light_prefix: String,
    /// ...and contains this word when it is for tomorrow (no suggestion today).
    #[serde(default = "tomorrow")]
    pub tomorrow_word: String,
    #[serde(default = "reason")]
    pub reason_attribute: String,
    #[serde(default = "hour")]
    pub hour_attribute: String,
    #[serde(default = "hours")]
    pub hours_attribute: String,
    #[serde(default = "day")]
    pub day_key: String,
}

/// Front door: the tile runs a script that unlocks for `minutes` (HA timer) or locks again.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Door {
    pub lock: String,
    pub script: String,
    pub timer: String,
    #[serde(default = "fifteen")]
    pub minutes: i64,
}

/// Coffee machine on a smart plug; HA switches it off after `off_minutes`.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Coffee {
    pub switch: String,
    #[serde(default = "fifteen_f")]
    pub heat_minutes: f64,
    #[serde(default = "sixty_f")]
    pub off_minutes: f64,
}

/// Roof windows and blinds driven by scripts (infrared: no state, only the command just sent is shown).
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct RoofWindows {
    pub title: String,
    pub subtitle: String,
    /// Text entity with the next rain ("rain expected around 5 pm").
    pub rain: Option<String>,
    /// Removed from the rain text on the small tile.
    pub rain_short_strip: Option<String>,
    pub rows: Vec<WindowRow>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct WindowRow {
    pub name: String,
    /// Labels of the up and down buttons ("Open", "Close").
    pub up: String,
    pub down: String,
    /// Scripts: up, stop, down. The second row is drawn with a blind.
    pub scripts: [String; 3],
}

/// Away mode: an `input_boolean`; the confirmation screen explains what it does.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Away {
    pub switch: String,
    /// One line, shown in the band while away and under the confirmation title.
    pub summary: String,
    /// What the mode does: (title, text) lines of the confirmation screen.
    pub details: Vec<(String, String)>,
}

/// A door to the outside that should not stay open while heating.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct PatioDoor {
    pub sensor: String,
    /// `input_boolean` set by HA: full-screen alert until the door is closed.
    pub alert: String,
    /// Sensor whose attributes hold temperatures taken when the door opened (to show the drop).
    pub snapshot: Option<String>,
    /// Temperatures compared with the snapshot: (label, room name, snapshot attribute).
    #[serde(default)]
    pub compare: Vec<(String, String, String)>,
    /// Rooms named in the alert when they heat: (label, room name).
    #[serde(default)]
    pub alert_rooms: Vec<(String, String)>,
}

/// Electricity peak events: a binary sensor (peak now) and a sensor (next start, ISO date; attributes `end` and a
/// human `text_attribute`).
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct EnergyPeak {
    /// Short name of the utility ("Hydro"), shown in the titles.
    pub name: String,
    pub active: String,
    pub next: String,
    #[serde(default = "end")]
    pub end_attribute: String,
    #[serde(default = "text")]
    pub text_attribute: String,
}

/// Waste collection: a sensor with a reminder flag, the bin types and the day; a switch "bins taken out".
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Waste {
    pub sensor: String,
    pub taken_out: String,
    #[serde(default = "reminder")]
    pub reminder_attribute: String,
    #[serde(default = "types")]
    pub types_attribute: String,
    #[serde(default = "day")]
    pub day_attribute: String,
    /// Value of the types attribute for bulky items (a different message).
    pub bulky: Option<String>,
}

fn light() -> String {
    "light".into()
}
fn tomorrow() -> String {
    "tomorrow".into()
}
fn reason() -> String {
    "reason".into()
}
fn hour() -> String {
    "hour".into()
}
fn hours() -> String {
    "hours".into()
}
fn day() -> String {
    "day".into()
}
fn end() -> String {
    "end".into()
}
fn text() -> String {
    "text".into()
}
fn reminder() -> String {
    "reminder".into()
}
fn types() -> String {
    "types".into()
}
fn fifteen() -> i64 {
    15
}
fn fifteen_f() -> f64 {
    15.0
}
fn sixty_f() -> f64 {
    60.0
}

impl Config {
    /// Reads `home.json` from `dir`; a missing or invalid file is reported and gives an empty panel.
    pub fn load(dir: &str) -> Config {
        let path = std::env::var("HOME_CONFIG").unwrap_or_else(|_| format!("{}/home.json", dir));
        match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| {
                eprintln!("home: {}: {}", path, e);
                Config::default()
            }),
            Err(e) => {
                eprintln!("home: {}: {}", path, e);
                Config::default()
            }
        }
    }

    /// Every entity the panel needs, for the HA subscription.
    pub fn entities(&self) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        let mut add = |e: &Option<String>| v.extend(e.iter().cloned());
        add(&self.utc_offset_sensor);
        add(&self.weather);
        add(&self.outside.feels_like);
        add(&self.outside.night_min);
        for r in &self.rooms {
            v.push(r.climate.clone());
            v.extend(r.temperature_sensors.iter().cloned());
            v.extend(r.humidity.iter().cloned());
            v.extend(r.co2.iter().cloned());
            v.extend(r.return_timer.iter().map(|t| t.timer.clone()));
        }
        if let Some(s) = &self.scenes {
            v.extend(s.lamps.iter().cloned());
            v.extend(s.spots.iter().cloned());
        }
        if let Some(f) = &self.fireplace {
            v.extend([f.forecast.clone(), f.fire.clone()]);
        }
        if let Some(d) = &self.door {
            v.extend([d.lock.clone(), d.timer.clone()]);
        }
        if let Some(c) = &self.coffee {
            v.push(c.switch.clone());
        }
        if let Some(w) = &self.roof_windows {
            v.extend(w.rain.iter().cloned());
        }
        if let Some(a) = &self.away {
            v.push(a.switch.clone());
        }
        if let Some(p) = &self.patio_door {
            v.extend([p.sensor.clone(), p.alert.clone()]);
            v.extend(p.snapshot.iter().cloned());
        }
        if let Some(e) = &self.energy_peak {
            v.extend([e.active.clone(), e.next.clone()]);
        }
        if let Some(w) = &self.waste {
            v.push(w.sensor.clone());
        }
        v.sort();
        v.dedup();
        v
    }

    pub fn room(&self, name: &str) -> Option<&Room> {
        self.rooms.iter().find(|r| r.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_config_parses() {
        let s = include_str!("../home.example.json");
        let c: Config = serde_json::from_str(s).expect("home.example.json must parse");
        assert!(!c.rooms.is_empty());
        assert!(c.entities().iter().all(|e| e.contains('.')));
    }

    #[test]
    fn orientation_defaults_to_landscape() {
        let parse = |s: &str| serde_json::from_str::<Config>(s);
        assert_eq!(parse("{}").unwrap().orientation, Orientation::Landscape);
        assert_eq!(parse(r#"{"orientation": "portrait"}"#).unwrap().orientation, Orientation::Portrait);
        assert!(parse(r#"{"orientation": "sideways"}"#).is_err());
    }

    #[test]
    fn empty_config_is_valid() {
        let c: Config = serde_json::from_str("{}").unwrap();
        assert!(c.rooms.is_empty() && c.entities().is_empty());
    }
}
