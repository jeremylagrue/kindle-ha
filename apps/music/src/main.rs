//! music — a music remote for a Kindle: albums played on the Kindle itself (squeezelite) or on a speaker, always
//! through Music Assistant via Home Assistant; plus offline albums stored on the Kindle (`offline.rs`).
//!
//! First screen: the album grid. Tap a cover to open the album; tap the album cover (or Play) to play it on the
//! chosen output. Choosing another output moves our album there if it was playing. The remote never touches music
//! it did not start (`ours`). Home: back to the launcher; a 10 s press anywhere also quits. Power button (Kindle
//! Touch): sleep (the Kindle pauses, sleep screen), another press wakes up.
//!
//! Settings in the app folder (`/mnt/us/kindle-ha/apps/music`): `token`, `ha_host`, `lang`, `outputs`, `albums/list` with its
//! covers (8-bit gray, square, raw bytes).
//! - `outputs`: one `entity|Name|Detail|icon` per line (icon: `headphones` = the Kindle itself, or `speaker`).
//! - `albums/list`: one `uri|album or playlist|Title|Artist|cover file` per line (`local://<folder>` = offline).
//!
//! `MOCKUP=/path.png music` draws the album page with fake data and exits.

mod draw;
mod headphones;
mod offline;
mod texts;

use draw::{Layout, Zone};
use kindle_ui::canvas::{Canvas, Fonts};
use kindle_ui::display;
use kindle_ui::ha;
use kindle_ui::i18n;
use kindle_ui::input;
use kindle_ui::screen::{app_dir, setting, Model, Screen};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

pub const BUILD: u32 = 32;
const DEFAULT_DIR: &str = "/mnt/us/kindle-ha/apps/music";
/// Default outputs: the Kindle itself (squeezelite) and one speaker. Adapt in the `outputs` file.
const DEFAULT_OUTPUTS: &str = "media_player.kindle|Here|Headphones|headphones\nmedia_player.living_room|Living room|Speaker|speaker";
/// Volume cap on the Kindle itself: 10/10, the headphones are limited in the mixer instead.
pub const HEADPHONES_CAP: f64 = 1.0;

/// An album (or playlist) from the list.
pub struct Album {
    pub uri: String,
    pub kind: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<(Vec<u8>, usize)>,
}

#[derive(Clone)]
pub struct Output {
    pub entity: String,
    pub name: String,
    pub detail: String,
    /// The Kindle itself (squeezelite), shown with headphones.
    pub here: bool,
}

#[derive(Default, Clone)]
pub struct Player {
    pub state: String,
    pub volume: Option<f64>,
    pub title: Option<String>,
    pub album: Option<String>,
}

pub struct App {
    pub t: &'static texts::Texts,
    pub app_dir: String,
    pub outputs: Vec<Output>,
    pub choice: usize,
    pub players: HashMap<String, Player>,
    pub connected: bool,
    pub pressed: Option<Zone>,
    pub albums: Vec<Album>,
    /// Album shown; None = the grid.
    pub album: Option<usize>,
    /// Players on which the remote started something (it touches no other).
    pub started: HashMap<String, usize>,
    pub sleeping: bool,
    pub offline: offline::Offline,
    /// Album to start on the Kindle once squeezelite is back (after offline playback): entity, uri, kind, when.
    pub pending: Option<(String, String, String, Instant)>,
}

impl App {
    pub fn output(&self) -> &str {
        &self.outputs[self.choice].entity
    }

    fn here(&self) -> bool {
        self.outputs[self.choice].here
    }

    /// Offline folder of an album (`local://folder`).
    fn offline_folder(&self, i: usize) -> Option<String> {
        self.albums[i].uri.strip_prefix("local://").map(|d| format!("{}/local/{}", self.app_dir, d))
    }

    /// Is the album shown an offline one?
    pub fn offline_page(&self) -> bool {
        self.album.map(|i| self.offline_folder(i).is_some()).unwrap_or(false)
    }

    /// The player shown: the offline one on an offline page, otherwise the chosen output.
    pub fn player(&self) -> Player {
        if self.offline_page() {
            let loaded = self.offline.album.is_some() && self.offline.album == self.album;
            return Player {
                state: if loaded { self.offline.state.to_string() } else { "idle".into() },
                volume: Some(self.offline.volume),
                title: if loaded { self.offline.title() } else { None },
                album: None,
            };
        }
        self.players.get(self.output()).cloned().unwrap_or_default()
    }

    /// Where the music plays, for the subtitles.
    pub fn place(&self) -> String {
        if self.offline_page() {
            self.t.this_device.to_string()
        } else {
            self.output_place()
        }
    }

    pub fn output_place(&self) -> String {
        let d = &self.outputs[self.choice];
        if d.here {
            self.t.this_device.to_string()
        } else {
            format!("{} {}", d.name, d.detail).trim().to_string()
        }
    }

    /// Does this player play something of ours? The remote never touches someone else's music.
    fn ours(&self, entity: &str) -> bool {
        self.loaded_album(entity).is_some()
    }

    /// Index of our album loaded on that player (playing or paused): the one the remote started there, as long as the
    /// player still reports it (a playlist does not report itself: trust it), otherwise an album of the list
    /// recognized by its name.
    pub fn loaded_album(&self, entity: &str) -> Option<usize> {
        let name = self.players.get(entity).and_then(|l| l.album.as_deref());
        if let Some(&i) = self.started.get(entity) {
            let a = &self.albums[i];
            if a.kind == "playlist" || name.is_none() || name == Some(a.title.as_str()) {
                return Some(i);
            }
        }
        self.albums.iter().position(|x| Some(x.title.as_str()) == name)
    }

    /// Is the album shown the one loaded on the output?
    pub fn shown_is_loaded(&self) -> bool {
        if self.offline_page() {
            return self.offline.album.is_some() && self.offline.album == self.album && !self.offline.state.is_empty();
        }
        self.album.is_some() && self.loaded_album(self.output()) == self.album
    }

    /// Album playing right now (to frame it in the grid).
    pub fn playing_album(&self) -> Option<usize> {
        if self.offline.state == "playing" {
            self.offline.album
        } else if self.player().state == "playing" {
            self.loaded_album(self.output())
        } else {
            None
        }
    }

    pub fn current_album(&self) -> &Album {
        &self.albums[self.album.unwrap_or(0).min(self.albums.len() - 1)]
    }
}

fn read_cover(path: &str) -> Option<(Vec<u8>, usize)> {
    std::fs::read(path).ok().and_then(|px| {
        let n = (px.len() as f64).sqrt() as usize;
        (n > 0 && n * n == px.len()).then_some((px, n))
    })
}

fn lines(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('|').map(str::trim).collect())
}

fn read_outputs(dir: &str) -> Vec<Output> {
    let raw = setting("MUSIC_OUTPUTS", dir, "outputs").unwrap_or_else(|| DEFAULT_OUTPUTS.into());
    lines(&raw)
        .map(|v| Output {
            entity: v[0].to_string(),
            name: v.get(1).unwrap_or(&"?").to_string(),
            detail: v.get(2).unwrap_or(&"").to_string(),
            here: v.get(3).map(|i| *i == "headphones").unwrap_or(false),
        })
        .collect()
}

fn read_albums(albums_dir: &str) -> Vec<Album> {
    let raw = setting("MUSIC_ALBUMS", albums_dir, "list").unwrap_or_default();
    lines(&raw)
        .map(|v| {
            let file = v.get(4).copied().unwrap_or("");
            Album {
                uri: v[0].to_string(),
                kind: v.get(1).copied().unwrap_or("album").to_string(),
                title: v.get(2).copied().unwrap_or("?").to_string(),
                artist: v.get(3).copied().unwrap_or("").to_string(),
                cover: if file.is_empty() { None } else { read_cover(&format!("{}/{}", albums_dir, file)) },
            }
        })
        .collect()
}

fn new_app(t: &'static texts::Texts, dir: &str, outputs: Vec<Output>, albums: Vec<Album>) -> App {
    App {
        t,
        app_dir: dir.to_string(),
        outputs,
        choice: 0,
        players: HashMap::new(),
        connected: false,
        pressed: None,
        albums,
        album: None,
        started: HashMap::new(),
        sleeping: false,
        offline: offline::Offline::new(dir),
        pending: None,
    }
}

/// Album page with fake data, written to a PNG.
fn mockup(path: &str, t: &'static texts::Texts) {
    let s = Screen::new(Model::Touch, false);
    let outputs = lines(DEFAULT_OUTPUTS)
        .map(|v| Output { entity: v[0].into(), name: v[1].into(), detail: v[2].into(), here: v[3] == "headphones" })
        .collect();
    let albums = vec![Album {
        uri: "library://album/1".into(),
        kind: "album".into(),
        title: "Example album".into(),
        artist: "Artist".into(),
        cover: None,
    }];
    let mut app = new_app(t, "/tmp", outputs, albums);
    app.album = Some(0);
    app.connected = true;
    let mut c = Canvas::new(&s);
    let mut f = Fonts::load();
    draw::page(&mut c, &mut f, &Layout::new(s), &app);
    std::fs::write(path, display::png_gray(s.w, s.h, &c.px)).expect("cannot write the mockup");
    eprintln!("mockup -> {}", path);
}

fn main() {
    let dir = app_dir(DEFAULT_DIR);
    let t = texts::texts(i18n::lang(&dir));
    if let Ok(path) = std::env::var("MOCKUP") {
        return mockup(&path, t);
    }
    eprintln!("music: build {}", BUILD);
    let screen = Screen::detect(false);
    eprintln!("music: screen {:?} {} × {}", screen.model, screen.w, screen.h);
    let m = Layout::new(screen);
    let token = setting("HA_TOKEN", &dir, "token").expect("no Home Assistant token");
    let outputs = read_outputs(&dir);
    for d in &outputs {
        eprintln!("music: output {} = {}{}", d.name, d.entity, if d.here { " (here)" } else { "" });
    }
    let albums_dir = std::env::var("MUSIC_ALBUMS_DIR").unwrap_or_else(|_| format!("{}/albums", dir));
    let albums = read_albums(&albums_dir);
    for a in &albums {
        eprintln!("music: album {} ({}){}", a.title, a.uri, if a.cover.is_none() { ", no cover" } else { "" });
    }

    let (tx_ha, rx_ha) = channel();
    let (tx_touch, rx_touch) = channel();
    let (tx_home, rx_home) = channel();
    let (tx_jack, rx_jack) = channel();
    let (tx_power, rx_power) = channel();
    let ha = ha::connect(&dir, token, outputs.iter().map(|d| d.entity.clone()).collect(), tx_ha);
    input::listen_with_down(tx_touch, screen, setting("TOUCH", &dir, "touch").unwrap_or_default());
    input::home_button(tx_home);
    input::power_button(tx_power);
    headphones::watch(tx_jack);
    let mut restore_headphones: Option<Instant> = None;
    let mut here_was_playing = false;

    let mut f = Fonts::load();
    let mut c = Canvas::new(&screen);
    let mut app = new_app(t, &dir, outputs, albums);
    app.album =
        std::env::var("MUSIC_ALBUM").ok().and_then(|v| v.parse::<usize>().ok()).or(if app.albums.len() == 1 { Some(0) } else { None });
    app.sleeping = std::env::var("MUSIC_SLEEP").is_ok();
    let mut choice_made = false;
    let mut updates = 0u32;
    let mut redraw = true;
    let mut flash = false;

    loop {
        if redraw {
            draw::screen(&mut c, &mut f, &m, &app);
            // Fast path: only the changed area, in DU or GL16, redone in gray when idle (display::idle below).
            // Full flash (GC16 forced) on page changes and every 20 updates.
            if let Err(e) = display::show(&c, updates % 20 == 0 || flash) {
                eprintln!("music: display: {}", e);
            }
            updates += 1;
            redraw = false;
            flash = false;
        }
        // Offline playback: next track at the end of the previous one; headphones: volume 1.5 s after the sound starts
        if app.offline.poll() {
            redraw = true;
        }
        if let Some(d) = app.offline.started.take() {
            if headphones::plugged() {
                restore_headphones = Some(d + Duration::from_millis(1500));
            }
        }
        // Album waiting for squeezelite to come back (after offline playback)
        if app.pending.as_ref().map(|p| Instant::now() >= p.3).unwrap_or(false) {
            let (d, u, k, _) = app.pending.take().unwrap();
            ha.service_data("music_assistant", "play_media", &d, json!({"media_id": u, "media_type": k, "enqueue": "replace"}));
        }
        if rx_home.try_recv().is_ok() {
            eprintln!("music: Home, back to the launcher");
            return;
        }
        // Headphones on the Kindle output: plugged → one write 1 s later; unplugged → pause, like a phone (the driver
        // switches back to the speaker by itself)
        while let Ok(plugged) = rx_jack.try_recv() {
            if plugged {
                restore_headphones = Some(Instant::now() + Duration::from_millis(1000));
            } else if let Some(d) = app.outputs.iter().find(|d| d.here).map(|d| d.entity.clone()) {
                restore_headphones = None;
                if app.offline.state == "playing" {
                    app.offline.pause();
                    redraw = true;
                    eprintln!("music: headphones unplugged: pause (offline)");
                }
                if app.players.get(&d).map(|l| l.state == "playing").unwrap_or(false) && app.ours(&d) {
                    ha.service("media_player", "media_pause", &d);
                    eprintln!("music: headphones unplugged: pause");
                }
            }
        }
        // Sound (re)starts on the Kindle with headphones: one write 1.5 s later
        let here_playing =
            app.outputs.iter().find(|d| d.here).and_then(|d| app.players.get(&d.entity)).map(|l| l.state == "playing").unwrap_or(false);
        if here_playing && !here_was_playing && headphones::plugged() {
            restore_headphones = Some(Instant::now() + Duration::from_millis(1500));
        }
        here_was_playing = here_playing;
        if restore_headphones.map(|t| Instant::now() >= t).unwrap_or(false) {
            restore_headphones = None;
            if headphones::plugged() {
                headphones::restore_volume();
            }
        }
        // Power button: sleep or wake. Sleeping pauses the Kindle output (speakers keep playing).
        if rx_power.try_recv().is_ok() {
            app.sleeping = !app.sleeping;
            eprintln!("music: {}", if app.sleeping { "sleep" } else { "wake" });
            if app.sleeping {
                app.offline.pause();
                if let Some(d) = app.outputs.iter().find(|d| d.here) {
                    if app.players.get(&d.entity).map(|l| l.state == "playing").unwrap_or(false) && app.ours(&d.entity) {
                        ha.service("media_player", "media_pause", &d.entity);
                    }
                }
            }
            redraw = true;
            flash = true;
        }
        while let Ok(msg) = rx_ha.try_recv() {
            match msg {
                ha::Message::Connected(ok) => app.connected = ok,
                ha::Message::State(id, state, attrs, _) => {
                    let p = app.players.entry(id).or_default();
                    if !state.is_empty() {
                        p.state = state;
                    }
                    if let Some(a) = attrs.as_object() {
                        if let Some(v) = a.get("volume_level").and_then(Value::as_f64) {
                            p.volume = Some(v);
                        }
                        if let Some(s) = a.get("media_title").and_then(Value::as_str) {
                            p.title = Some(s.to_string());
                        }
                        // Partial updates: keep the album name only when present (otherwise pause is refused)
                        if let Some(s) = a.get("media_album_name").and_then(Value::as_str) {
                            p.album = Some(s.to_string());
                        }
                    }
                }
            }
            // At start: take over where our album already plays (never on someone else's music), and open it
            if !choice_made {
                if let Some(i) = (0..app.outputs.len()).find(|&i| {
                    let e = &app.outputs[i].entity;
                    app.players.get(e).map(|l| l.state == "playing").unwrap_or(false) && app.ours(e)
                }) {
                    app.choice = i;
                    if let Some(a) = app.loaded_album(&app.outputs[i].entity.clone()) {
                        app.album = Some(a);
                    }
                }
            }
            if !app.sleeping {
                redraw = true;
            }
        }
        match rx_touch.recv_timeout(Duration::from_millis(200)) {
            Ok(_) if app.sleeping => continue, // asleep, the screen ignores touches
            // Finger down: immediate feedback, in A2 (~180 ms), on the touched zone only
            Ok(touch) if touch.down => {
                let z = if app.album.is_none() {
                    m.grid_zone(touch.x, touch.y, app.albums.len().min(9))
                } else {
                    m.page_zone(touch.x, touch.y, app.outputs.len())
                };
                // No feedback before a page change: the flash follows at once, and a fast update just before it left
                // the grid as a ghost. The flash is the answer.
                if let Some(z) = z.filter(|z| !matches!(z, Zone::Album(_) | Zone::Back)) {
                    app.pressed = Some(z);
                    draw::screen(&mut c, &mut f, &m, &app);
                    let _ = display::show_with(&c, false, display::Waveform::Fast);
                }
            }
            Ok(touch) => {
                // Fallback exit if the button does not answer (a 3 s press closed the app by mistake once)
                if touch.duration_ms >= 10000 {
                    eprintln!("music: 10 s press, quitting");
                    return;
                }
                let z = if app.album.is_none() {
                    m.grid_zone(touch.x, touch.y, app.albums.len().min(9))
                } else {
                    m.page_zone(touch.x, touch.y, app.outputs.len())
                };
                // The feedback was shown when the finger went down; the next drawing clears it
                let pressed = app.pressed.take();
                let Some(z) = z else {
                    if pressed.is_some() {
                        redraw = true;
                    }
                    continue;
                };
                choice_made = true;
                handle(&mut app, &ha, &mut c, &mut f, &m, z);
                redraw = true;
            }
            Err(RecvTimeoutError::Timeout) => {
                // Idle: redo in gray what was shown in a fast waveform (smooth text). Unconditionally: while music
                // plays, HA keeps sending updates that change nothing on screen. idle() has its own delay.
                let _ = display::idle();
            }
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Acts on a completed touch.
fn handle(app: &mut App, ha: &ha::Ha, c: &mut Canvas, f: &mut Fonts, m: &Layout, z: Zone) {
    let player = app.player();
    let (uri, kind) = {
        let a = app.current_album();
        (a.uri.clone(), a.kind.clone())
    };
    // Playing on the Kindle during offline playback: give the output back to squeezelite first, and start the
    // album once it has reconnected to Music Assistant (~5 s)
    let here_entity: Option<String> = app.outputs.iter().find(|d| d.here).map(|d| d.entity.clone());
    let play = |app: &mut App, target: &str, uri: &str, kind: &str| {
        if Some(target) == here_entity.as_deref() && app.offline.active() {
            app.offline.stop();
            app.pending = Some((target.to_string(), uri.to_string(), kind.to_string(), Instant::now() + Duration::from_secs(5)));
        } else {
            ha.service_data("music_assistant", "play_media", target, json!({"media_id": uri, "media_type": kind, "enqueue": "replace"}));
        }
    };
    let offline = app.offline_page();
    let here_ours =
        here_entity.as_ref().map(|d| app.players.get(d).map(|l| l.state == "playing").unwrap_or(false) && app.ours(d)).unwrap_or(false);
    match z {
        // Page changes: full refresh. Neither DU nor a single partial GL16 clears gray covers.
        Zone::Album(i) => {
            app.album = Some(i);
            draw::page(c, f, m, app);
            // Grid → light cover: two flashes sometimes left a trace; INIT + flash did not
            let _ = display::show_page_clean(c);
        }
        Zone::Back => {
            app.album = None;
            draw::grid(c, f, m, app);
            let _ = display::show_page(c);
        }
        // Offline album: everything happens on the Kindle (offline.rs)
        Zone::Cover | Zone::PlayPause if offline => {
            let i = app.album.unwrap_or(0);
            if z == Zone::PlayPause && app.shown_is_loaded() {
                app.offline.toggle_pause();
            } else {
                // Our album on the Kindle output: clean pause before stopping squeezelite
                if here_ours {
                    if let Some(d) = &here_entity {
                        ha.service("media_player", "media_pause", d);
                    }
                }
                let folder = app.offline_folder(i).unwrap_or_default();
                app.offline.play(i, &folder);
            }
        }
        Zone::Previous | Zone::Next if offline => {
            if app.shown_is_loaded() {
                app.offline.skip(if z == Zone::Next { 1 } else { -1 });
            }
        }
        Zone::Minus | Zone::Plus if offline => {
            let n = ((app.offline.volume + if z == Zone::Plus { 0.1 } else { -0.1 }).clamp(0.0, 1.0) * 10.0).round() / 10.0;
            app.offline.set_volume(n);
        }
        Zone::Output(_) if offline => {}
        // Tap the cover: this album, from the start
        Zone::Cover => {
            let d = app.output().to_string();
            play(app, &d, &uri, &kind);
            app.started.insert(d, app.album.unwrap_or(0));
        }
        Zone::Output(i) => {
            if i != app.choice {
                let previous = app.output().to_string();
                app.choice = i;
                // Our album moves from one output to the other; someone else's music stays where it is
                if player.state == "playing" && app.ours(&previous) {
                    ha.service("media_player", "media_pause", &previous);
                    let k = app.loaded_album(&previous).unwrap_or(app.album.unwrap_or(0));
                    let (u, g) = (app.albums[k].uri.clone(), app.albums[k].kind.clone());
                    let d = app.output().to_string();
                    play(app, &d, &u, &g);
                    app.started.insert(d, k);
                }
            }
        }
        Zone::PlayPause => {
            // Like music apps: on an album page, Play starts that album; pause/resume only if it is the one loaded
            if (player.state == "playing" || player.state == "paused") && app.shown_is_loaded() {
                ha.service("media_player", "media_play_pause", app.output());
            } else {
                let d = app.output().to_string();
                play(app, &d, &uri, &kind);
                app.started.insert(d, app.album.unwrap_or(0));
            }
        }
        Zone::Previous if app.ours(app.output()) => ha.service("media_player", "media_previous_track", app.output()),
        Zone::Next if app.ours(app.output()) => ha.service("media_player", "media_next_track", app.output()),
        Zone::Previous | Zone::Next => {}
        Zone::Minus | Zone::Plus => {
            let max = if app.here() { HEADPHONES_CAP } else { 1.0 };
            let v = player.volume.unwrap_or(0.2);
            let n = if z == Zone::Plus { (v + 0.1).min(max) } else { (v - 0.1).max(0.0) };
            let n = (n * 10.0).round() / 10.0;
            let d = app.output().to_string();
            ha.service_data("media_player", "volume_set", &d, json!({"volume_level": n}));
            if let Some(p) = app.players.get_mut(&d) {
                p.volume = Some(n);
            }
        }
    }
}
