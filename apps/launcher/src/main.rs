//! launcher — the Kindle Touch home screen: one big tile per app.
//!
//! `kindle/touch/launcher.sh` shows this screen, starts the app you tap, and comes back here when that app exits
//! (Home button inside the app). Here, Home gives the device back to the Kindle's own interface.
//!
//! Protocol with launcher.sh: tapping a tile writes the app folder name to `/tmp/kindle-ha-next` and exits; Home
//! exits without writing anything. Tiles: `/mnt/us/kindle-ha/tiles`, one `app|Name|Detail|icon` line per app
//! (icons: note, mic, speaker, headphones, house). `MOCKUP=/path.png launcher` draws the screen and exits.

mod texts;

use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::display;
use kindle_ui::i18n::{self, fill};
use kindle_ui::input;
use kindle_ui::screen::{setting, Model, Screen};
use kindle_ui::widgets::{self as w, icons};
use std::sync::mpsc::channel;
use std::time::Duration;

const BUILD: u32 = 3;
const DIR: &str = i18n::FRAMEWORK_DIR;
const NEXT: &str = "/tmp/kindle-ha-next";

struct App {
    dir: String,
    name: String,
    detail: String,
    icon: String,
}

fn icon(c: &mut Canvas, name: &str, cx: f32, cy: f32, r: f32, ink: u8, bg: u8) {
    match name {
        "mic" => icons::mic(c, cx, cy, r, ink),
        "speaker" => icons::speaker(c, cx, cy, r, ink, bg),
        "headphones" => icons::headphones(c, cx, cy, r, ink),
        "house" => icons::house(c, cx, cy, r, ink),
        _ => icons::note(c, cx, cy, r, ink),
    }
}

/// Draws the screen; `pressed` = tile being touched (black). Returns the tile rectangles.
fn draw(c: &mut Canvas, f: &mut Fonts, s: &Screen, t: &texts::Texts, apps: &[App], pressed: Option<usize>) -> Vec<w::Rect> {
    c.clear(WHITE);
    let (margin, width) = (w::margin(s), c.w as i32 - 2 * w::margin(s));
    w::header(c, f, s, t.title, t.subtitle);
    let h = s.u(150);
    let mut y = s.u(120);
    let mut tiles = vec![];
    for (i, a) in apps.iter().enumerate() {
        let black = pressed == Some(i);
        let (bg, ink) = if black { (BLACK, WHITE) } else { (WHITE, BLACK) };
        c.rect(margin, y, width, h, bg);
        c.frame(margin, y, width, h, 2, BLACK);
        // Icon badge: a black square (white when the tile is black)
        let side = s.u(96);
        let (bx, by) = (margin + s.u(27), y + (h - side) / 2);
        c.rect(bx, by, side, side, ink);
        icon(c, &a.icon, (bx + side / 2) as f32, (by + side / 2) as f32, s.uf(30.0), bg, ink);
        let xt = bx + side + s.u(28);
        c.text(f, Weight::SemiBold, s.uf(30.0), xt, y + h / 2 - s.u(4), &a.name, ink);
        c.text(
            f,
            Weight::Regular,
            s.uf(17.0),
            xt,
            y + h / 2 + s.u(30),
            &w::ellipsize(&a.detail, 34),
            if black { GRAY_LIGHT } else { GRAY_TEXT },
        );
        tiles.push((margin, y, width, h));
        y += h + s.u(24);
    }
    w::footer(c, f, s, &fill(t.footer, &[("build", &BUILD.to_string())]));
    tiles
}

fn read_apps(t: &texts::Texts) -> Vec<App> {
    setting("LAUNCHER_TILES", DIR, "tiles")
        .unwrap_or_else(|| t.default_apps.into())
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let v: Vec<&str> = l.split('|').map(str::trim).collect();
            App {
                dir: v[0].to_string(),
                name: v.get(1).unwrap_or(&v[0]).to_string(),
                detail: v.get(2).unwrap_or(&"").to_string(),
                icon: v.get(3).unwrap_or(&"note").to_string(),
            }
        })
        .collect()
}

/// Draws the idle and pressed states side by side into a PNG.
fn mockup(path: &str, t: &texts::Texts, apps: &[App]) {
    let s = Screen::new(Model::Touch, false);
    let mut f = Fonts::load();
    let gap = 40;
    let (bw, bh) = (s.w * 2 + gap * 3, s.h + 2 * gap);
    let mut board = vec![0x99u8; bw * bh];
    for (i, pressed) in [None, Some(1)].into_iter().enumerate() {
        let mut c = Canvas::new(&s);
        draw(&mut c, &mut f, &s, t, apps, pressed);
        let x0 = gap + i * (s.w + gap);
        for y in 0..s.h {
            board[(gap + y) * bw + x0..(gap + y) * bw + x0 + s.w].copy_from_slice(&c.px[y * s.w..(y + 1) * s.w]);
        }
    }
    std::fs::write(path, display::png_gray(bw, bh, &board)).expect("cannot write the mockup");
    eprintln!("mockup -> {}", path);
}

fn main() {
    let t = texts::texts(i18n::lang(DIR));
    let apps = read_apps(t);
    if let Ok(path) = std::env::var("MOCKUP") {
        return mockup(&path, t, &apps);
    }
    eprintln!("launcher: build {}, {} apps", BUILD, apps.len());
    let _ = std::fs::remove_file(NEXT);
    let screen = Screen::detect(false);
    let (tx_touch, rx_touch) = channel();
    let (tx_home, rx_home) = channel();
    input::listen_with_down(tx_touch, screen, setting("TOUCH", DIR, "touch").unwrap_or_default());
    input::home_button(tx_home);
    let mut f = Fonts::load();
    let mut c = Canvas::new(&screen);
    let tiles = draw(&mut c, &mut f, &screen, t, &apps, None);
    let _ = display::show(&c, true);
    loop {
        if rx_home.try_recv().is_ok() {
            eprintln!("launcher: Home, back to the Kindle interface");
            return;
        }
        match rx_touch.recv_timeout(Duration::from_millis(200)) {
            // Finger down: the tile turns black at once (A2)
            Ok(to) if to.down => {
                if let Some(i) = tiles.iter().position(|&r| w::inside(r, to.x, to.y)) {
                    draw(&mut c, &mut f, &screen, t, &apps, Some(i));
                    let _ = display::show_with(&c, false, display::Waveform::Fast);
                }
            }
            Ok(to) => {
                if let Some(i) = tiles.iter().position(|&r| w::inside(r, to.x, to.y)) {
                    eprintln!("launcher: start {}", apps[i].dir);
                    let _ = std::fs::write(NEXT, format!("{}\n", apps[i].dir));
                    return;
                }
                // Finger lifted elsewhere: the tile turns white again
                draw(&mut c, &mut f, &screen, t, &apps, None);
                let _ = display::show(&c, false);
            }
            Err(_) => {
                let _ = display::idle();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kindle_ui::i18n::Lang;

    /// These texts are drawn without being shortened: a translation that is too long runs out of the screen.
    #[test]
    fn texts_fit_on_the_screen_in_every_language() {
        let s = Screen::new(Model::Touch, false);
        let mut f = Fonts::load();
        let width = s.w as i32 - 2 * w::margin(&s);
        for lang in [Lang::En, Lang::Fr, Lang::Lt] {
            let t = texts::texts(lang);
            let footer = fill(t.footer, &[("build", "99")]);
            for (weight, size, text) in
                [(Weight::SemiBold, 28.0, t.title), (Weight::Regular, 16.0, t.subtitle), (Weight::Regular, 14.0, &footer)]
            {
                let w = f.width(weight, s.uf(size), text);
                assert!(w <= width, "{lang:?}: {text:?} {w} > {width}");
            }
            let apps = read_apps(t);
            assert_eq!(apps.iter().map(|a| a.dir.as_str()).collect::<Vec<_>>(), ["music", "intercom", "home"]);
            for a in &apps {
                assert!(a.detail.chars().count() <= 34, "{lang:?}: {:?} is shortened", a.detail);
            }
        }
    }
}
