//! intercom — talk to the Kindle Touch, the message plays on a speaker of the house (through Home Assistant).
//!
//! Hold the big button (or the power button) and talk; release to send, slide off the button to cancel. The Kindle
//! records (`audio`), keeps the channel that carries the voice, cleans and raises the level, writes a WAV and serves
//! it itself over HTTP (`server`, port 8099); Home Assistant asks the speaker to play it as an announcement
//! (`media_player.play_media` with `announce`: the music ducks, then resumes). The speaker fetching the file
//! confirms that it played.
//!
//! Settings in the app folder (`/mnt/us/kindle-ha/apps/intercom`): `token`, `ha_host`, `speakers` (one `entity|Name|Detail` per
//! line), `lang`. The last speaker and volume are remembered in `state`. Home: back to the launcher.
//! `MOCKUP=/path.png intercom` draws the states side by side and exits.

mod audio;
mod server;
mod texts;

use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::display;
use kindle_ui::ha;
use kindle_ui::i18n::{self, fill};
use kindle_ui::input;
use kindle_ui::screen::{app_dir, setting, Model, Screen};
use kindle_ui::widgets::{self as w, icons, Rect};
use serde_json::json;
use std::process::Child;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use texts::Texts;

const BUILD: u32 = 3;
const MAX_S: u32 = 30;
const DEFAULT_DIR: &str = "/mnt/us/kindle-ha/apps/intercom";
const DEFAULT_SPEAKERS: &str = "media_player.living_room|Living room|Speaker";

struct Speaker {
    entity: String,
    name: String,
    detail: String,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// Recording, seconds elapsed.
    Talking(u32),
    /// Recorded, waiting for the speaker to fetch it.
    Sending,
    /// Played on the speaker (message length in seconds).
    Played(u32),
    /// Nothing audible (too short or too quiet).
    Empty,
    /// Finger slid off the button.
    Cancelled,
    Error(&'static str),
}

/// Touch zones, for the event loop.
#[derive(Default)]
struct Zones {
    speakers: Vec<Rect>,
    minus: Rect,
    plus: Rect,
    replay: Rect,
    talk: Rect,
}

/// What the screen shows, besides the state.
struct View<'a> {
    speakers: &'a [Speaker],
    choice: usize,
    volume: u32,
    /// Last message: (length in seconds, speaker name).
    last: Option<(u32, String)>,
    connected: bool,
}

fn draw(c: &mut Canvas, f: &mut Fonts, s: &Screen, t: &Texts, v: &View, state: State) -> Zones {
    c.clear(WHITE);
    let (margin, width) = (w::margin(s), c.w as i32 - 2 * w::margin(s));
    let name = v.speakers.get(v.choice).map(|d| d.name.as_str()).unwrap_or("?");
    let sp = [("speaker", name)];
    w::header(c, f, s, t.title, t.subtitle);
    if !v.connected {
        w::notice(c, f, s, t.ha_disconnected);
    }
    // State band: one at a time
    let yb = s.u(110);
    match state {
        State::Idle => w::band_quiet(c, f, s, yb, t.idle),
        State::Talking(sec) => {
            let detail = fill(t.listening_detail, &[("s", &format!("{:02}", sec)), ("max", &format!("{:02}", MAX_S))]);
            let (cx, cy) = w::band(c, f, s, yb, t.listening, &detail);
            icons::mic(c, cx, cy, s.uf(18.0), WHITE);
            c.rect(margin, yb + s.u(80), width, s.u(8), GRAY);
            c.rect(margin, yb + s.u(80), width * sec.min(MAX_S) as i32 / MAX_S as i32, s.u(8), BLACK);
        }
        State::Sending => {
            let (cx, cy) = w::band(c, f, s, yb, &fill(t.sending, &sp), t.sending_detail);
            icons::speaker(c, cx, cy, s.uf(16.0), WHITE, BLACK);
        }
        State::Played(d) => {
            let (cx, cy) = w::band(c, f, s, yb, &fill(t.played, &sp), &fill(t.played_detail, &[("s", &d.to_string())]));
            icons::speaker(c, cx, cy, s.uf(16.0), WHITE, BLACK);
        }
        State::Empty => w::band_quiet(c, f, s, yb, t.empty),
        State::Cancelled => w::band_quiet(c, f, s, yb, t.cancelled),
        State::Error(m) => {
            let (cx, cy) = w::band(c, f, s, yb, t.not_sent, m);
            c.text_center(f, Weight::SemiBold, s.uf(30.0), cx as i32, cy as i32 + s.u(11), "!", WHITE);
        }
    }
    let mut z = Zones::default();
    // Speakers
    let mut y = s.u(222);
    c.text(f, Weight::Regular, s.uf(16.0), margin, y, t.which_speaker, GRAY_TEXT);
    y += s.u(16);
    let n = v.speakers.len().max(1) as i32;
    let gap = s.u(16);
    let tw = (width - gap * (n - 1)) / n;
    let r = s.uf(14.0);
    for (i, d) in v.speakers.iter().enumerate() {
        let x = margin + i as i32 * (tw + gap);
        w::action_tile(c, f, s, x, y, tw, &d.name, &d.detail, i == v.choice, &|c: &mut Canvas, cx, cy, ink, bg| {
            icons::speaker(c, cx, cy, r, ink, bg)
        });
        z.speakers.push((x, y, tw, w::button_height(s)));
    }
    y += w::button_height(s) + s.u(34);
    // Message volume (out of 10)
    c.text(f, Weight::Regular, s.uf(16.0), margin, y, t.volume, GRAY_TEXT);
    y += s.u(16);
    let bw = (width - 2 * gap) / 3;
    for (k, plus) in [(0, false), (2, true)] {
        let x = margin + k * (bw + gap);
        let (_, ink) = w::button(c, s, x, y, bw, false);
        icons::minus_plus(c, (x + bw / 2) as f32, (y + w::button_height(s) / 2) as f32, s.uf(16.0), plus, ink);
        let rect = (x, y, bw, w::button_height(s));
        if plus {
            z.plus = rect;
        } else {
            z.minus = rect;
        }
    }
    c.text_center(f, Weight::Regular, s.uf(36.0), c.w as i32 / 2, y + s.u(54), &v.volume.to_string(), BLACK);
    c.text_center(f, Weight::Regular, s.uf(14.0), c.w as i32 / 2, y + w::button_height(s) + s.u(18), t.out_of_ten, GRAY_TEXT);
    y += w::button_height(s) + s.u(44);
    // Replay the last message (only if there is one)
    if let Some((len, spk)) = &v.last {
        let (_, ink) = w::button(c, s, margin, y, width, false);
        icons::play(c, (margin + s.u(36)) as f32, (y + w::button_height(s) / 2) as f32, s.uf(14.0), ink);
        c.text(f, Weight::SemiBold, s.uf(20.0), margin + s.u(72), y + s.u(36), t.replay, ink);
        let detail = fill(t.replay_detail, &[("s", &len.to_string()), ("speaker", spk)]);
        c.text(f, Weight::Regular, s.uf(14.0), margin + s.u(72), y + s.u(60), &detail, GRAY_TEXT);
        z.replay = (margin, y, width, w::button_height(s));
    }
    // The big button
    let hp = s.u(240);
    let yp = c.h as i32 - s.u(46) - hp;
    let talking = matches!(state, State::Talking(_));
    let busy = state == State::Sending;
    let bg = if talking {
        WHITE
    } else if busy {
        GRAY
    } else {
        BLACK
    };
    c.rect(margin, yp, width, hp, bg);
    c.frame(margin, yp, width, hp, if talking { 6 } else { 2 }, BLACK);
    let ink = if bg == BLACK { WHITE } else { BLACK };
    icons::mic(c, (c.w / 2) as f32, (yp + s.u(72)) as f32, s.uf(34.0), ink);
    let (title, sub) = if talking {
        (t.release_to_send.to_string(), t.slide_to_cancel.to_string())
    } else if busy {
        (t.sending_button.to_string(), fill(t.on_speaker, &sp))
    } else {
        (t.hold_to_talk.to_string(), fill(t.hold_detail, &sp))
    };
    c.text_center(f, Weight::SemiBold, s.uf(26.0), c.w as i32 / 2, yp + s.u(152), &title, ink);
    c.text_center(f, Weight::Regular, s.uf(15.0), c.w as i32 / 2, yp + s.u(182), &sub, if bg == BLACK { GRAY_LIGHT } else { GRAY_TEXT });
    z.talk = (margin, yp, width, hp);
    w::footer(c, f, s, &fill(t.footer, &[("build", &BUILD.to_string()), ("max", &MAX_S.to_string())]));
    z
}

fn read_speakers(dir: &str) -> Vec<Speaker> {
    setting("INTERCOM_SPEAKERS", dir, "speakers")
        .unwrap_or_else(|| DEFAULT_SPEAKERS.into())
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let v: Vec<&str> = l.split('|').map(str::trim).collect();
            Speaker { entity: v[0].to_string(), name: v.get(1).unwrap_or(&v[0]).to_string(), detail: v.get(2).unwrap_or(&"").to_string() }
        })
        .collect()
}

/// Remembered speaker and volume: `state` file, "choice volume".
fn read_state(dir: &str, speakers: usize) -> (usize, u32) {
    let s = std::fs::read_to_string(format!("{}/state", dir)).unwrap_or_default();
    let mut v = s.split_whitespace().filter_map(|x| x.parse::<u32>().ok());
    let choice = v.next().map(|c| c as usize).filter(|&c| c < speakers).unwrap_or(0);
    let volume = v.next().filter(|v| (1..=10).contains(v)).unwrap_or(5);
    (choice, volume)
}

fn write_state(dir: &str, choice: usize, volume: u32) {
    let _ = std::fs::write(format!("{}/state", dir), format!("{} {}\n", choice, volume));
}

/// Draws the main states side by side into a PNG.
fn mockup(path: &str, t: &Texts) {
    let s = Screen::new(Model::Touch, false);
    let mut f = Fonts::load();
    let speakers = vec![
        Speaker { entity: String::new(), name: "Roam".into(), detail: "Sonos Roam".into() },
        Speaker { entity: String::new(), name: "Move".into(), detail: "Sonos Move".into() },
    ];
    let states = [(State::Idle, None), (State::Talking(9), None), (State::Sending, Some(9)), (State::Played(9), Some(9))];
    let gap = 40;
    let (bw, bh) = (s.w * states.len() + gap * (states.len() + 1), s.h + 2 * gap);
    let mut board = vec![0x99u8; bw * bh];
    for (i, (state, last)) in states.iter().enumerate() {
        let mut c = Canvas::new(&s);
        let view = View { speakers: &speakers, choice: 0, volume: 5, last: last.map(|l| (l, "Roam".to_string())), connected: true };
        draw(&mut c, &mut f, &s, t, &view, *state);
        let x0 = gap + i * (s.w + gap);
        for y in 0..s.h {
            board[(gap + y) * bw + x0..(gap + y) * bw + x0 + s.w].copy_from_slice(&c.px[y * s.w..(y + 1) * s.w]);
        }
    }
    std::fs::write(path, display::png_gray(bw, bh, &board)).expect("cannot write the mockup");
    eprintln!("mockup -> {}", path);
}

#[derive(PartialEq)]
enum Source {
    Finger,
    Button,
}

fn main() {
    let dir = app_dir(DEFAULT_DIR);
    let t = texts::texts(i18n::lang(&dir));
    if let Ok(path) = std::env::var("MOCKUP") {
        return mockup(&path, t);
    }
    eprintln!("intercom: build {}", BUILD);
    let screen = Screen::detect(false);
    let token = setting("HA_TOKEN", &dir, "token").expect("no Home Assistant token");
    let speakers = read_speakers(&dir);
    for d in &speakers {
        eprintln!("intercom: speaker {} = {}", d.name, d.entity);
    }
    let _ = std::fs::create_dir_all(server::MESSAGES_DIR);
    server::open_firewall();
    let (tx_http, rx_http) = channel();
    server::serve(tx_http);

    let (tx_ha, rx_ha) = channel();
    let (tx_touch, rx_touch) = channel();
    let (tx_home, rx_home) = channel();
    let (tx_power, rx_power) = channel();
    let ha = ha::connect(&dir, token, speakers.iter().map(|d| d.entity.clone()).collect(), tx_ha);
    input::listen_with_down(tx_touch, screen, setting("TOUCH", &dir, "touch").unwrap_or_default());
    input::home_button(tx_home);
    input::power_button_hold(tx_power);

    let mut f = Fonts::load();
    let mut c = Canvas::new(&screen);
    let (mut choice, mut volume) = read_state(&dir, speakers.len());
    let mut state = State::Idle;
    let mut connected = false;
    let mut recording: Option<(Child, Instant, Source)> = None;
    // Last message: (file, length, speaker name); and the message the speaker has not fetched yet
    let mut last: Option<(String, u32, String)> = None;
    let mut waiting: Option<(String, Instant)> = None;
    let mut count = 0u32;
    let view = |choice, volume, last: &Option<(String, u32, String)>, connected| View {
        speakers: &speakers,
        choice,
        volume,
        last: last.as_ref().map(|(_, d, n)| (*d, n.clone())),
        connected,
    };
    let mut zones = draw(&mut c, &mut f, &screen, t, &view(choice, volume, &last, connected), state);
    let _ = display::show(&c, true);
    let mut redraw = false;

    let ha_host = ha::address().0;
    let send = |file: &str, sp: &Speaker, volume: u32, connected: bool| -> Result<(), &'static str> {
        if !connected {
            return Err(t.err_ha);
        }
        let ip = server::my_address(&ha_host).ok_or(t.err_network)?;
        let url = format!("http://{}:{}/{}", ip, server::PORT, file);
        eprintln!("intercom: {} plays {} (volume {})", sp.entity, url, volume);
        ha.service_data(
            "media_player",
            "play_media",
            &sp.entity,
            json!({"media_content_id": url, "media_content_type": "music", "announce": true, "extra": {"volume": volume as f64 / 10.0}}),
        );
        Ok(())
    };

    loop {
        if redraw {
            zones = draw(&mut c, &mut f, &screen, t, &view(choice, volume, &last, connected), state);
            let _ = display::show(&c, false);
            redraw = false;
        }
        while let Ok(m) = rx_ha.try_recv() {
            if let ha::Message::Connected(ok) = m {
                if ok != connected {
                    connected = ok;
                    redraw = true;
                }
            }
        }
        if rx_home.try_recv().is_ok() {
            eprintln!("intercom: Home, back to the launcher");
            if let Some((mut ch, _, _)) = recording.take() {
                audio::stop(&mut ch);
            }
            return;
        }
        // Start or end of a recording (finger or button); Some(true) = send, Some(false) = cancel
        let mut end: Option<bool> = None;
        let mut begin: Option<Source> = None;
        let busy = state == State::Sending;
        while let Ok(pressed) = rx_power.try_recv() {
            if pressed && recording.is_none() && !busy {
                begin = Some(Source::Button);
            }
            if !pressed && recording.as_ref().map(|r| r.2 == Source::Button).unwrap_or(false) {
                end = Some(true);
            }
        }
        match rx_touch.recv_timeout(Duration::from_millis(100)) {
            Ok(to) if to.down => {
                if recording.is_none() && !busy && w::inside(zones.talk, to.x, to.y) {
                    begin = Some(Source::Finger);
                }
            }
            Ok(to) => {
                if recording.as_ref().map(|r| r.2 == Source::Finger).unwrap_or(false) {
                    end = Some(w::inside(zones.talk, to.x, to.y));
                } else if recording.is_none() && !busy {
                    if let Some(i) = zones.speakers.iter().position(|&r| w::inside(r, to.x, to.y)) {
                        choice = i;
                        write_state(&dir, choice, volume);
                        redraw = true;
                    } else if w::inside(zones.minus, to.x, to.y) {
                        volume = volume.saturating_sub(1).max(1);
                        write_state(&dir, choice, volume);
                        redraw = true;
                    } else if w::inside(zones.plus, to.x, to.y) {
                        volume = (volume + 1).min(10);
                        write_state(&dir, choice, volume);
                        redraw = true;
                    } else if last.is_some() && w::inside(zones.replay, to.x, to.y) {
                        let file = last.as_ref().map(|l| l.0.clone()).unwrap_or_default();
                        state = match send(&file, &speakers[choice], volume, connected) {
                            Ok(()) => {
                                waiting = Some((file, Instant::now()));
                                State::Sending
                            }
                            Err(m) => State::Error(m),
                        };
                        redraw = true;
                    }
                }
            }
            Err(_) => {
                let _ = display::idle();
            }
        }
        if let Some(src) = begin {
            if let Some(ch) = audio::start() {
                eprintln!("intercom: listening");
                recording = Some((ch, Instant::now(), src));
                state = State::Talking(0);
                redraw = true;
            }
        }
        // Counter, and automatic stop after MAX_S
        if let Some((_, started, _)) = &recording {
            let sec = (started.elapsed().as_secs() as u32).min(MAX_S);
            if sec >= MAX_S {
                end = Some(true);
            }
            if state != State::Talking(sec) {
                state = State::Talking(sec);
                redraw = true;
            }
        }
        if let Some(keep) = end {
            if let Some((mut ch, _, _)) = recording.take() {
                audio::stop(&mut ch);
                let raw = std::fs::read(audio::RAW_FILE).unwrap_or_default();
                let _ = std::fs::remove_file(audio::RAW_FILE);
                state = if !keep {
                    State::Cancelled
                } else {
                    match audio::prepare(&raw) {
                        None => State::Empty,
                        Some((wav, secs)) => {
                            // A new name for every message (a speaker could cache the previous one); the previous
                            // file is removed by name
                            if let Some((old, _, _)) = &last {
                                let _ = std::fs::remove_file(format!("{}/{}", server::MESSAGES_DIR, old));
                            }
                            count += 1;
                            let file = format!("msg-{}-{}.wav", std::process::id(), count);
                            match std::fs::write(format!("{}/{}", server::MESSAGES_DIR, file), &wav) {
                                Err(_) => State::Error(t.err_write),
                                Ok(()) => {
                                    last = Some((file.clone(), secs, speakers[choice].name.clone()));
                                    match send(&file, &speakers[choice], volume, connected) {
                                        Ok(()) => {
                                            waiting = Some((file, Instant::now()));
                                            State::Sending
                                        }
                                        Err(m) => State::Error(m),
                                    }
                                }
                            }
                        }
                    }
                };
                redraw = true;
            }
        }
        // The speaker fetched the message: it is playing
        while let Ok(name) = rx_http.try_recv() {
            if waiting.as_ref().map(|(f, _)| *f == name).unwrap_or(false) {
                waiting = None;
                state = State::Played(last.as_ref().map(|l| l.1).unwrap_or(0));
                redraw = true;
            }
        }
        if waiting.as_ref().map(|(_, at)| at.elapsed() > Duration::from_secs(15)).unwrap_or(false) {
            waiting = None;
            state = State::Error(t.err_not_fetched);
            redraw = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_file_is_validated() {
        let dir = std::env::temp_dir().join(format!("intercom-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_str().unwrap();
        assert_eq!(read_state(d, 2), (0, 5));
        write_state(d, 1, 8);
        assert_eq!(read_state(d, 2), (1, 8));
        assert_eq!(read_state(d, 1), (0, 8), "choice out of range falls back to 0");
        std::fs::remove_file(dir.join("state")).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    /// These texts are drawn without being shortened: a translation that is too long runs out of its place.
    #[test]
    fn texts_fit_in_their_places_in_every_language() {
        use kindle_ui::i18n::Lang;
        let s = Screen::new(Model::Touch, false);
        let mut f = Fonts::load();
        let width = s.w as i32 - 2 * w::margin(&s);
        let mut too_long = vec![];
        for lang in [Lang::En, Lang::Fr, Lang::Lt] {
            let t = texts::texts(lang);
            let mut check = |weight, size, room: i32, texts: &[&str]| {
                for text in texts {
                    let text = fill(text, &[("speaker", "Living room"), ("s", "30"), ("max", "30"), ("build", "99")]);
                    let w = f.width(weight, s.uf(size), &text);
                    if w > room {
                        too_long.push(format!("{lang:?}: {text:?} {w} > {room}"));
                    }
                }
            };
            // Header, then the band: quiet, title, detail
            check(Weight::Regular, 16.0, width, &[t.subtitle, t.which_speaker, t.volume]);
            check(Weight::Regular, 18.0, width - 20 - 6, &[t.idle, t.empty, t.cancelled]);
            check(Weight::SemiBold, 20.0, width - s.u(66) - 6, &[t.listening, t.sending, t.played, t.not_sent]);
            let details = [t.listening_detail, t.sending_detail, t.played_detail, t.err_ha, t.err_network, t.err_write, t.err_not_fetched];
            check(Weight::Regular, 16.0, width - s.u(66) - 6, &details);
            check(Weight::SemiBold, 20.0, width - s.u(72) - 6, &[t.replay]);
            check(Weight::Regular, 14.0, width - s.u(72) - 6, &[t.replay_detail]);
            // The big button, then the footer
            check(Weight::SemiBold, 26.0, width - 12, &[t.release_to_send, t.sending_button, t.hold_to_talk]);
            check(Weight::Regular, 15.0, width - 12, &[t.slide_to_cancel, t.on_speaker, t.hold_detail]);
            check(Weight::Regular, 14.0, width, &[t.footer]);
        }
        assert!(too_long.is_empty(), "{}", too_long.join("\n"));
    }
}
