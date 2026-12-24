//! Layout and drawing of the music remote: album grid, album page, sleep screen.

use crate::texts::Texts;
use crate::{App, BUILD, HEADPHONES_CAP};
use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_TEXT, WHITE};
use kindle_ui::i18n::fill;
use kindle_ui::screen::Screen;
use kindle_ui::widgets::{self as w, icons};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone {
    Cover,
    Back,
    Album(usize),
    Output(usize),
    Previous,
    PlayPause,
    Next,
    Minus,
    Plus,
}

/// Layout computed for the screen (Paperwhite 2 sizes through `u()`).
pub struct Layout {
    pub s: Screen,
    pub margin: i32,
    pub right: i32,
    pub bh: i32,
    pub gap: i32,
    pub y_band: i32,
    pub cover: i32,
    pub x_cover: i32,
    pub y_cover: i32,
    pub y_outputs: i32,
    pub y_controls: i32,
    pub y_volume: i32,
    pub third: i32,
}

impl Layout {
    pub fn new(s: Screen) -> Layout {
        let (width, margin, bh, gap) = (s.w as i32, w::margin(&s), w::button_height(&s), s.u(12));
        let y_band = s.u(100);
        let cover = (s.h as i32 - y_band - s.u(80) - 16 - s.u(88) - 3 * (bh + gap) - s.u(60)).min(width - 2 * margin);
        let y_cover = y_band + s.u(80) + 16;
        let y_outputs = y_cover + cover + s.u(88);
        let y_controls = y_outputs + bh + gap;
        Layout {
            s,
            margin,
            right: width - margin,
            bh,
            gap,
            y_band,
            cover,
            x_cover: (width - cover) / 2,
            y_cover,
            y_outputs,
            y_controls,
            y_volume: y_controls + bh + gap,
            third: (width - 2 * margin - 2 * gap) / 3,
        }
    }

    /// Album grid: side of a cover.
    pub fn grid_side(&self) -> i32 {
        (self.right - self.margin - 2 * self.gap) / 3
    }

    /// Position of the i-th cover of the grid.
    pub fn cell(&self, i: usize) -> (i32, i32) {
        let c = self.grid_side();
        (self.margin + (i % 3) as i32 * (c + self.gap), self.s.u(110) + (i / 3) as i32 * (c + self.s.u(44)))
    }

    pub fn grid_zone(&self, x: i32, y: i32, n: usize) -> Option<Zone> {
        let c = self.grid_side();
        (0..n)
            .find(|&i| {
                let (x0, y0) = self.cell(i);
                w::inside((x0, y0, c, c + self.s.u(36)), x, y)
            })
            .map(Zone::Album)
    }

    /// "Albums" button, top right of an album page.
    pub fn back(&self) -> (i32, i32, i32, i32) {
        let bw = self.s.u(150);
        (self.right - bw, self.s.u(22), bw, self.s.u(60))
    }

    /// Width of an output tile when there are n of them.
    pub fn output_width(&self, n: usize) -> i32 {
        let n = n.max(1) as i32;
        (self.right - self.margin - (n - 1) * self.gap) / n
    }

    pub fn page_zone(&self, x: i32, y: i32, n: usize) -> Option<Zone> {
        if w::inside((self.x_cover, self.y_cover, self.cover, self.cover), x, y) {
            return Some(Zone::Cover);
        }
        if w::inside(self.back(), x, y) {
            return Some(Zone::Back);
        }
        let ow = self.output_width(n);
        for i in 0..n {
            if w::inside((self.margin + i as i32 * (ow + self.gap), self.y_outputs, ow, self.bh), x, y) {
                return Some(Zone::Output(i));
            }
        }
        for (i, z) in [Zone::Previous, Zone::PlayPause, Zone::Next].into_iter().enumerate() {
            if w::inside((self.margin + i as i32 * (self.third + self.gap), self.y_controls, self.third, self.bh), x, y) {
                return Some(z);
            }
        }
        if w::inside((self.margin, self.y_volume, self.third, self.bh), x, y) {
            return Some(Zone::Minus);
        }
        if w::inside((self.right - self.third, self.y_volume, self.third, self.bh), x, y) {
            return Some(Zone::Plus);
        }
        None
    }
}

fn footer(c: &mut Canvas, f: &mut Fonts, s: &Screen, t: &Texts) {
    w::footer(c, f, s, &fill(t.footer, &[("build", &BUILD.to_string())]));
}

/// The current screen: sleep, grid or album page.
pub fn screen(c: &mut Canvas, f: &mut Fonts, m: &Layout, app: &App) {
    if app.sleeping {
        sleep(c, f, m, app)
    } else if app.album.is_none() {
        grid(c, f, m, app)
    } else {
        page(c, f, m, app)
    }
}

/// Album page: cover, outputs, controls, volume.
pub fn page(c: &mut Canvas, f: &mut Fonts, m: &Layout, app: &App) {
    let (s, t) = (&m.s, app.t);
    c.clear(WHITE);
    let player = app.player();
    let out = &app.outputs[app.choice];
    let offline = app.offline_page();
    let place = app.place();
    let subtitle = if offline { t.subtitle_offline.to_string() } else { fill(t.subtitle, &[("where", &place)]) };
    w::header(c, f, s, t.title, &subtitle);
    // Back to the grid
    if app.albums.len() > 1 {
        let (rx, ry, rw, rh) = m.back();
        let pressed = app.pressed == Some(Zone::Back);
        c.rect(rx, ry, rw, rh, if pressed { BLACK } else { WHITE });
        c.frame(rx, ry, rw, rh, 2, BLACK);
        c.text_center(f, Weight::SemiBold, s.uf(18.0), rx + rw / 2, ry + rh / 2 + s.u(7), t.back, if pressed { WHITE } else { BLACK });
    }
    if !app.connected && !offline {
        // Left of the "Albums" button when there is one
        let right = if app.albums.len() > 1 { m.back().0 - m.gap } else { m.right };
        c.text_right(f, Weight::Regular, s.uf(16.0), right, s.u(54), t.ha_disconnected, BLACK);
    }

    // One band: what plays, otherwise a gray band
    match player.state.as_str() {
        "playing" | "paused" => {
            let title = w::ellipsize(&player.title.clone().unwrap_or_default(), (s.w / 18).max(20));
            let status = if player.state == "playing" { t.playing } else { t.paused };
            let (cx, cy) = w::band(c, f, s, m.y_band, &title, &fill(t.band_detail, &[("status", status), ("where", &place)]));
            if player.state == "playing" {
                icons::play(c, cx, cy, s.uf(13.0), WHITE)
            } else {
                icons::pause(c, cx, cy, s.uf(12.0), WHITE)
            }
        }
        "" | "unavailable" => {
            let msg = if out.here && app.offline.active() {
                t.local_playing
            } else if out.here {
                t.not_a_player
            } else {
                t.speaker_unavailable
            };
            w::band_quiet(c, f, s, m.y_band, msg)
        }
        _ => w::band_quiet(c, f, s, m.y_band, t.tap_cover),
    }

    // The album
    let album = app.current_album();
    match &album.cover {
        Some((px, n)) => c.image_square(m.x_cover, m.y_cover, m.cover as usize, px, *n),
        None => c.rect(m.x_cover, m.y_cover, m.cover, m.cover, GRAY),
    }
    c.frame(m.x_cover, m.y_cover, m.cover, m.cover, 2, BLACK);
    if app.pressed == Some(Zone::Cover) {
        c.frame(m.x_cover - 6, m.y_cover - 6, m.cover + 12, m.cover + 12, 4, BLACK);
    }
    let cx = s.w as i32 / 2;
    c.text_center(f, Weight::SemiBold, s.uf(28.0), cx, m.y_cover + m.cover + s.u(38), &w::ellipsize(&album.title, 30), BLACK);
    c.text_center(f, Weight::Regular, s.uf(16.0), cx, m.y_cover + m.cover + s.u(64), &album.artist, GRAY_TEXT);

    // Where to listen: action tiles, black = chosen
    let r = s.uf(13.0);
    let n = app.outputs.len();
    let ow = m.output_width(n);
    let wide = ow >= s.u(300);
    if offline {
        // Offline album: it only plays on the Kindle, one tile (no choice)
        w::action_tile(
            c,
            f,
            s,
            m.margin,
            m.y_outputs,
            m.right - m.margin,
            t.offline_tile,
            t.offline_tile_detail,
            true,
            &|c: &mut Canvas, x, y, ink, _| icons::headphones(c, x, y, r, ink),
        );
    } else {
        for (i, d) in app.outputs.iter().enumerate() {
            let x = m.margin + i as i32 * (ow + m.gap);
            let active = i == app.choice || app.pressed == Some(Zone::Output(i));
            let here = d.here;
            let icon = move |c: &mut Canvas, x: f32, y: f32, ink: u8, bg: u8| {
                if here {
                    icons::headphones(c, x, y, r, ink)
                } else {
                    icons::speaker(c, x, y, r, ink, bg)
                }
            };
            if wide {
                w::action_tile(c, f, s, x, m.y_outputs, ow, &d.name, &d.detail, active, &icon);
            } else {
                // Narrow tile: icon and name only
                let (bg, ink) = w::button(c, s, x, m.y_outputs, ow, active);
                icon(c, (x + s.u(28)) as f32, (m.y_outputs + m.bh / 2) as f32, ink, bg);
                c.text(f, Weight::SemiBold, s.uf(20.0), x + s.u(52), m.y_outputs + m.bh / 2 + s.u(7), &w::ellipsize(&d.name, 9), ink);
            }
        }
    }

    // Controls: previous, play/pause (main, black), next
    for (i, z) in [Zone::Previous, Zone::PlayPause, Zone::Next].into_iter().enumerate() {
        let x = m.margin + i as i32 * (m.third + m.gap);
        let pressed = app.pressed == Some(z);
        let (_, ink) = w::button(c, s, x, m.y_controls, m.third, if z == Zone::PlayPause { !pressed } else { pressed });
        let (cx, cy) = ((x + m.third / 2) as f32, (m.y_controls + m.bh / 2) as f32);
        match z {
            Zone::Previous => icons::track(c, cx, cy, s.uf(16.0), -1.0, ink),
            Zone::Next => icons::track(c, cx, cy, s.uf(16.0), 1.0, ink),
            _ => {
                if player.state == "playing" && app.shown_is_loaded() {
                    icons::pause(c, cx, cy, s.uf(16.0), ink)
                } else {
                    icons::play(c, cx + 3.0, cy, s.uf(17.0), ink)
                }
            }
        }
    }

    // Volume: − / thin number / +
    for (x, plus) in [(m.margin, false), (m.right - m.third, true)] {
        let pressed = app.pressed == Some(if plus { Zone::Plus } else { Zone::Minus });
        let (_, ink) = w::button(c, s, x, m.y_volume, m.third, pressed);
        icons::minus_plus(c, (x + m.third / 2) as f32, (m.y_volume + m.bh / 2) as f32, s.uf(22.0), plus, ink);
    }
    let v = player.volume.map(|v| (v * 10.0).round() as i32);
    c.text_center(f, Weight::Light, s.uf(52.0), cx, m.y_volume + s.u(56), &v.map(|v| v.to_string()).unwrap_or_else(|| "–".into()), BLACK);
    let at_max = (out.here || offline) && v.map(|v| v >= (HEADPHONES_CAP * 10.0).round() as i32).unwrap_or(false);
    c.text_center(
        f,
        Weight::Regular,
        s.uf(14.0),
        cx,
        m.y_volume + m.bh + s.u(18),
        if at_max { t.max_headphones } else { t.volume },
        GRAY_TEXT,
    );

    footer(c, f, s, t);
}

/// First screen: the album grid. The cover of what plays is framed.
pub fn grid(c: &mut Canvas, f: &mut Fonts, m: &Layout, app: &App) {
    let (s, t) = (&m.s, app.t);
    c.clear(WHITE);
    w::header(c, f, s, t.title, &fill(t.grid_subtitle, &[("where", &app.output_place())]));
    if app.albums.is_empty() {
        w::band_quiet(c, f, s, m.y_band, t.no_albums);
    }
    let playing = app.playing_album();
    let side = m.grid_side();
    for (i, a) in app.albums.iter().enumerate().take(9) {
        let (x, y) = m.cell(i);
        match &a.cover {
            Some((px, n)) => c.image_square(x, y, side as usize, px, *n),
            None => c.rect(x, y, side, side, GRAY),
        }
        c.frame(x, y, side, side, 2, BLACK);
        if app.pressed == Some(Zone::Album(i)) || playing == Some(i) {
            c.frame(x - 5, y - 5, side + 10, side + 10, 4, BLACK);
        }
        c.text(f, Weight::SemiBold, s.uf(15.0), x, y + side + s.u(24), &w::ellipsize(&a.title, 17), BLACK);
        if playing == Some(i) {
            c.text(f, Weight::Regular, s.uf(13.0), x, y + side + s.u(42), t.playing, GRAY_TEXT);
        }
    }
    footer(c, f, s, t);
}

/// Sleep screen: the cover, big, and how to wake up.
pub fn sleep(c: &mut Canvas, f: &mut Fonts, m: &Layout, app: &App) {
    let (s, t) = (&m.s, app.t);
    c.clear(WHITE);
    let margin = w::margin(s);
    let side = c.w as i32 - 4 * margin;
    let (x, y) = (2 * margin, s.u(150));
    if let Some(album) = app.offline.album.or(app.loaded_album(app.output())).or(app.album).and_then(|i| app.albums.get(i)) {
        match &album.cover {
            Some((px, n)) => c.image_square(x, y, side as usize, px, *n),
            None => c.rect(x, y, side, side, GRAY),
        }
        c.frame(x, y, side, side, 2, BLACK);
    }
    let cx = c.w as i32 / 2;
    c.text_center(f, Weight::SemiBold, s.uf(30.0), cx, y + side + s.u(80), t.sleeping, BLACK);
    c.text_center(f, Weight::Regular, s.uf(18.0), cx, y + side + s.u(118), t.wake_hint, GRAY_TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use kindle_ui::i18n::Lang;
    use kindle_ui::screen::Model;

    /// These texts are drawn without being shortened: a translation that is too long runs out of its place.
    #[test]
    fn texts_fit_in_their_places_in_every_language() {
        let m = Layout::new(Screen::new(Model::Touch, false));
        let s = &m.s;
        let mut f = Fonts::load();
        let width = m.right - m.margin;
        let mut too_long = vec![];
        for lang in [Lang::En, Lang::Fr, Lang::Lt] {
            let t = crate::texts::texts(lang);
            let mut check = |weight, size, room: i32, texts: &[&str]| {
                for text in texts {
                    let text = fill(text, &[("where", "Living room Speaker"), ("status", t.paused), ("build", "99")]);
                    let w = f.width(weight, s.uf(size), &text);
                    if w > room {
                        too_long.push(format!("{lang:?}: {text:?} {w} > {room}"));
                    }
                }
            };
            // The subtitle of an album page stops at the "Albums" button
            check(Weight::Regular, 16.0, m.back().0 - m.margin - 6, &[t.subtitle, t.subtitle_offline]);
            // Between the title and that button
            check(Weight::Regular, 16.0, m.back().0 - m.gap - m.margin - s.u(130), &[t.ha_disconnected]);
            check(Weight::SemiBold, 28.0, s.u(130) - m.gap, &[t.title]);
            check(Weight::Regular, 16.0, width, &[t.grid_subtitle]);
            check(Weight::SemiBold, 18.0, m.back().2 - 12, &[t.back]);
            let quiet = [t.local_playing, t.not_a_player, t.speaker_unavailable, t.tap_cover, t.no_albums];
            check(Weight::Regular, 18.0, width - 20 - 6, &quiet);
            check(Weight::Regular, 16.0, width - s.u(66) - 6, &[t.band_detail]);
            check(Weight::SemiBold, 20.0, width - s.u(58) - 6, &[t.offline_tile]);
            check(Weight::Regular, 14.0, width - s.u(58) - 6, &[t.offline_tile_detail]);
            check(Weight::Regular, 14.0, width, &[t.max_headphones, t.volume, t.footer]);
            check(Weight::Regular, 13.0, m.grid_side(), &[t.playing]);
            check(Weight::SemiBold, 30.0, width, &[t.sleeping]);
            check(Weight::Regular, 18.0, width, &[t.wake_hint]);
        }
        assert!(too_long.is_empty(), "{}", too_long.join("\n"));
    }
}
