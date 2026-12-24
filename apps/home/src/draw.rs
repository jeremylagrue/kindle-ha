//! Drawing of the home panel. Fixed geometry: Paperwhite 2 in landscape (1024 × 758), 8 px grid. On a Kindle
//! Touch the same frame is downscaled by `kindle_ui::display`.

use crate::clock::{epoch, iso_epoch};
use crate::state::{Action, Cta, Icon, State, View};
use crate::{BUILD, SENT_HIGHLIGHT, SUB_SCREEN_TIMEOUT};
use kindle_ui::canvas::{Canvas, Fonts, Weight, BLACK, GRAY, GRAY_BORDER, GRAY_DARK, GRAY_LIGHT, GRAY_TEXT, WHITE};
use kindle_ui::i18n::fill;
use kindle_ui::widgets::Rect;
use serde_json::Value;

thread_local! {
    static PORTRAIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Chooses the canvas: portrait 758 × 1024, else landscape 1024 × 758. Set once at start, before any drawing or touch.
pub fn set_portrait(on: bool) {
    PORTRAIT.with(|p| p.set(on));
}

pub fn is_portrait() -> bool {
    PORTRAIT.with(|p| p.get())
}

/// Width and height of the canvas.
pub fn width() -> i32 {
    if is_portrait() {
        758
    } else {
        1024
    }
}

pub fn height() -> i32 {
    if is_portrait() {
        1024
    } else {
        758
    }
}

pub const MARGIN: i32 = 32;
pub fn right() -> i32 {
    width() - MARGIN
}
pub const Y_BAND: i32 = 100;
pub const H_BAND: i32 = 80;
/// Action button on the right of the band.
pub const W_CTA: i32 = 200;
pub const Y_ROOMS: i32 = 196;
pub const H_ROOM: i32 = 104;
/// Columns of the grid shared by rooms and actions.
fn columns() -> i32 {
    if is_portrait() {
        3
    } else {
        4
    }
}
/// Actions: one grid under the rooms (3 rows of rooms in portrait, 2 in landscape).
pub fn y_actions() -> i32 {
    if is_portrait() {
        570
    } else {
        452
    }
}
/// 80 px tile + 12 px gap.
pub const ACTIONS_STEP: i32 = 92;
/// ≈ 9.6 mm on the Kindle screen.
pub const H_BUTTON: i32 = 80;
/// Tile width of the grid, shared by rooms and actions.
pub fn w_tile() -> i32 {
    (right() - MARGIN - (columns() - 1) * 8) / columns()
}
/// Roof window screen: weather strip, one ▲ / ■ / ▼ row per target, Back. In portrait the window and its name
/// are above the buttons, which take the whole width.
const Y_WINDOWS_WEATHER: i32 = 100;
pub const H_WINDOW_ROW: i32 = 100;
/// Top of the buttons of roof window row i.
pub fn y_window_row(i: usize) -> i32 {
    if is_portrait() {
        [330, 600][i]
    } else {
        [220, 370][i]
    }
}
fn x_window_buttons() -> i32 {
    if is_portrait() {
        MARGIN
    } else {
        MARGIN + 290
    }
}
/// Back button of the sub-screens.
pub fn y_back() -> i32 {
    height() - 102
}
// Fireplace screen
pub const Y_FIRE_BAND: i32 = 100;
pub const W_FIRE_BUTTON: i32 = 250;
pub const H_FIRE_BUTTON: i32 = 56;
/// The advice and its button share the band side by side; in portrait the button goes under the text.
fn h_fire_band() -> i32 {
    if is_portrait() {
        140
    } else {
        80
    }
}
fn y_fire_temps() -> i32 {
    if is_portrait() {
        300
    } else {
        230
    }
}
fn y_bars() -> [i32; 2] {
    if is_portrait() {
        [320, 620]
    } else {
        [248, 478]
    }
}
fn y_sky() -> i32 {
    if is_portrait() {
        670
    } else {
        512
    }
}
fn y_hours() -> i32 {
    if is_portrait() {
        722
    } else {
        564
    }
}
// Set point screen
pub fn y_plus_minus() -> i32 {
    if is_portrait() {
        280
    } else {
        230
    }
}
pub const H_PLUS_MINUS: i32 = 160;
fn w_plus_minus() -> i32 {
    if is_portrait() {
        150
    } else {
        200
    }
}
pub fn y_confirm() -> i32 {
    height() - 158
}

/// Room tile k -> rectangle.
pub fn room_rect(i: usize) -> Rect {
    let n = columns();
    (MARGIN + (i as i32 % n) * (w_tile() + 8), Y_ROOMS + (i as i32 / n) * (H_ROOM + 8), w_tile(), H_ROOM)
}

/// Action tile k -> rectangle.
pub fn action_rect(k: usize) -> Rect {
    let n = columns();
    (MARGIN + (k as i32 % n) * (w_tile() + 8), y_actions() + (k as i32 / n) * ACTIONS_STEP, w_tile(), H_BUTTON)
}

/// Position and width of button b (0 ▲, 1 ■, 2 ▼) of a roof window row; Stop is narrower.
pub fn window_button(b: usize) -> (i32, i32) {
    let x0 = x_window_buttons();
    let w = right() - x0;
    let (wide, narrow) = ((w - 16) * 38 / 100, (w - 16) - 2 * ((w - 16) * 38 / 100));
    match b {
        0 => (x0, wide),
        1 => (x0 + wide + 8, narrow),
        _ => (right() - wide, wide),
    }
}

/// Rectangles of the buttons of roof window row i.
pub fn window_button_rect(i: usize, b: usize) -> Rect {
    let (x, w) = window_button(b);
    (x, y_window_row(i), w, H_WINDOW_ROW)
}

/// The − and + buttons of the set point screen.
pub fn plus_minus_rects() -> (Rect, Rect) {
    let w = w_plus_minus();
    ((MARGIN + 40, y_plus_minus(), w, H_PLUS_MINUS), (right() - 40 - w, y_plus_minus(), w, H_PLUS_MINUS))
}

/// Cancel / confirm buttons of the confirmation screens: (cancel rect, confirm rect).
pub fn confirm_rects() -> (Rect, Rect) {
    let w = (right() - MARGIN - 32) / 2;
    ((MARGIN, y_confirm(), w, H_BUTTON), (right() - w, y_confirm(), w, H_BUTTON))
}

pub fn back_rect() -> Rect {
    (MARGIN, y_back(), right() - MARGIN, H_BUTTON)
}

pub fn fire_button_rect() -> Rect {
    let y = if is_portrait() { Y_FIRE_BAND + 74 } else { Y_FIRE_BAND + 12 };
    (right() - 12 - W_FIRE_BUTTON, y, W_FIRE_BUTTON, H_FIRE_BUTTON)
}

pub fn cta_rect() -> Rect {
    (right() - W_CTA, Y_BAND, W_CTA, H_BAND)
}

/// Room tile (one model): name + heating icon, current temperature, set point + humidity or air.
#[allow(clippy::too_many_arguments)]
fn room_tile(c: &mut Canvas, f: &mut Fonts, x: i32, y: i32, w: i32, name: &str, temp: Option<String>, bottom: &str, heating: bool) {
    c.rect(x, y, w, H_ROOM, GRAY);
    c.text(f, Weight::Regular, 16.0, x + 16, y + 28, name, GRAY_TEXT);
    if heating {
        c.icon_heat(x + w - 38, y + 10, 22.0, BLACK);
    }
    c.text(f, Weight::Regular, 32.0, x + 16, y + 68, &temp.unwrap_or_else(|| "–".into()), BLACK);
    c.text(f, Weight::Regular, 14.0, x + 16, y + 92, bottom, GRAY_TEXT);
}

/// Action tile (one room wide): icon, title, detail; black when active.
#[allow(clippy::too_many_arguments)]
fn action_tile(
    c: &mut Canvas,
    f: &mut Fonts,
    k: usize,
    title: &str,
    detail: &str,
    active: bool,
    icon: &dyn Fn(&mut Canvas, f32, f32, u8, u8),
) {
    let (x, y, w, h) = action_rect(k);
    let (bg, ink, sub) = if active { (BLACK, WHITE, GRAY_LIGHT) } else { (WHITE, BLACK, GRAY_TEXT) };
    c.rect(x, y, w, h, bg);
    c.frame(x, y, w, h, 2, BLACK);
    icon(c, (x + 30) as f32, (y + h / 2) as f32, ink, bg);
    c.text(f, Weight::SemiBold, 20.0, x + 58, y + 36, title, ink);
    c.text(f, Weight::Regular, 14.0, x + 58, y + 60, detail, sub);
}

/// Padlock: body with a keyhole, shackle closed or open (right side raised).
fn icon_lock(c: &mut Canvas, cx: f32, cy: f32, ink: u8, bg: u8, open: bool) {
    c.rect((cx - 11.0) as i32, (cy - 2.0) as i32, 22, 16, ink);
    c.disc(cx, cy + 5.0, 2.5, bg);
    let top = cy - 15.0;
    c.line(cx - 7.0, cy - 2.0, cx - 7.0, top + 4.0, 3.0, ink);
    c.line(cx - 7.0, top + 4.0, cx - 3.0, top, 3.0, ink);
    c.line(cx - 3.0, top, cx + 3.0, top, 3.0, ink);
    c.line(cx + 3.0, top, cx + 7.0, top + 4.0, 3.0, ink);
    c.line(cx + 7.0, top + 4.0, cx + 7.0, if open { cy - 7.0 } else { cy - 2.0 }, 3.0, ink);
}

fn icon_cup(c: &mut Canvas, cx: f32, cy: f32, ink: u8) {
    c.line(cx - 11.0, cy - 6.0, cx + 9.0, cy - 6.0, 3.0, ink);
    c.line(cx - 11.0, cy - 6.0, cx - 8.0, cy + 9.0, 3.0, ink);
    c.line(cx + 9.0, cy - 6.0, cx + 6.0, cy + 9.0, 3.0, ink);
    c.line(cx - 8.0, cy + 9.0, cx + 6.0, cy + 9.0, 3.0, ink);
    c.line(cx + 9.0, cy - 2.0, cx + 14.0, cy, 3.0, ink);
    c.line(cx + 14.0, cy, cx + 8.0, cy + 5.0, 3.0, ink);
    c.line(cx - 15.0, cy + 14.0, cx + 13.0, cy + 14.0, 3.0, ink);
    for k in [-5.0, 1.0] {
        c.line(cx + k, cy - 18.0, cx + k + 2.0, cy - 11.0, 2.0, ink); // steam
    }
}

/// Roof window seen in perspective: trapezoid and cross.
fn icon_roof_window(c: &mut Canvas, cx: f32, cy: f32, ink: u8) {
    c.line(cx - 10.0, cy - 14.0, cx + 10.0, cy - 14.0, 3.0, ink);
    c.line(cx + 10.0, cy - 14.0, cx + 14.0, cy + 14.0, 3.0, ink);
    c.line(cx + 14.0, cy + 14.0, cx - 14.0, cy + 14.0, 3.0, ink);
    c.line(cx - 14.0, cy + 14.0, cx - 10.0, cy - 14.0, 3.0, ink);
    c.line(cx, cy - 14.0, cx, cy + 14.0, 2.0, ink);
    c.line(cx - 12.0, cy, cx + 12.0, cy, 2.0, ink);
}

/// Suitcase: rounded body, handle, strap.
fn icon_suitcase(c: &mut Canvas, cx: f32, cy: f32, ink: u8, bg: u8) {
    c.rounded_rect((cx - 13.0) as i32, (cy - 7.0) as i32, 26, 20, 3, ink, None);
    c.frame((cx - 5.0) as i32, (cy - 13.0) as i32, 10, 7, 3, ink);
    c.rect((cx - 13.0) as i32, (cy + 1.0) as i32, 26, 2, bg);
}

/// Filled triangle, pointing up (▲) or down (▼).
fn triangle(c: &mut Canvas, cx: i32, cy: i32, up: bool, size: i32, ink: u8) {
    let h = size * 13 / 10;
    for k in 0..h {
        let half = size * k / h;
        let y = if up { cy - h / 2 + k } else { cy + h / 2 - k };
        c.rect(cx - half, y, 2 * half + 1, 1, ink);
    }
}

/// Large roof window (trapezoid, middle bar), with a blind pulled if `blind`.
fn roof_window(c: &mut Canvas, cx: f32, cy: f32, blind: bool) {
    let (w, h) = (90.0, 64.0);
    let (tl, tr, bl, br) = (
        (cx - w / 2.0 + 12.0, cy - h / 2.0),
        (cx + w / 2.0 - 12.0, cy - h / 2.0),
        (cx - w / 2.0, cy + h / 2.0),
        (cx + w / 2.0, cy + h / 2.0),
    );
    for (a, b) in [(tl, tr), (tr, br), (br, bl), (bl, tl)] {
        c.line(a.0, a.1, b.0, b.1, 4.0, BLACK);
    }
    if blind {
        c.rect((tl.0 - 4.0) as i32, (tl.1 - 8.0) as i32, (tr.0 - tl.0 + 8.0) as i32, 10, BLACK);
        for k in [10.0, 20.0, 30.0] {
            let r = k / h;
            c.line(tl.0 - 12.0 * r + 3.0, tl.1 + k, tr.0 + 12.0 * r - 3.0, tl.1 + k, 2.0, GRAY_TEXT);
        }
    } else {
        c.line(cx, cy - h / 2.0, cx, cy + h / 2.0, 2.0, GRAY_BORDER);
    }
}

/// Cloud outline (three bumps and a base), center (cx, cy), scale k.
fn icon_cloud(c: &mut Canvas, cx: f32, cy: f32, k: f32, ink: u8, bg: u8) {
    let bumps = [(-11.0, 4.0, 9.0), (0.0, -3.0, 12.0), (12.0, 4.0, 9.0)];
    for (x, y, r) in bumps {
        c.disc(cx + x * k, cy + y * k, r * k, ink);
    }
    c.rect((cx - 11.0 * k) as i32, (cy + 4.0 * k) as i32, (23.0 * k) as i32, (9.0 * k) as i32, ink);
    for (x, y, r) in bumps {
        c.disc(cx + x * k, cy + y * k, (r - 3.0) * k, bg);
    }
    c.rect((cx - 11.0 * k) as i32, (cy + 4.0 * k) as i32, (23.0 * k) as i32, (6.0 * k) as i32, bg);
}

/// Sky symbol for one forecast hour (`weather.*` conditions).
fn icon_sky(c: &mut Canvas, cx: f32, cy: f32, condition: &str, bg: u8) {
    match condition {
        "sunny" => c.icon_sun(cx, cy, 16.0, BLACK, bg),
        "clear-night" => c.icon_moon(cx, cy, 14.0, GRAY_TEXT, bg),
        "partlycloudy" => {
            c.icon_sun(cx - 7.0, cy - 7.0, 12.0, BLACK, bg);
            c.disc(cx + 4.0, cy + 6.0, 15.0, bg);
            icon_cloud(c, cx + 4.0, cy + 5.0, 0.8, BLACK, bg);
        }
        "rainy" | "pouring" | "lightning-rainy" | "snowy" | "snowy-rainy" | "hail" => {
            icon_cloud(c, cx, cy - 4.0, 0.9, BLACK, bg);
            for k in [-8.0, 0.0, 8.0] {
                c.line(cx + k, cy + 12.0, cx + k - 3.0, cy + 19.0, 2.5, BLACK);
            }
        }
        _ => icon_cloud(c, cx, cy, 1.0, BLACK, bg),
    }
}

/// Band icon of a suggestion (white on black).
fn band_icon(c: &mut Canvas, icon: Icon, cx: f32, cy: f32) {
    match icon {
        Icon::Flame => c.icon_flame(cx, cy, 13.0, WHITE),
        Icon::Bin => {
            c.line(cx - 11.0, cy - 9.0, cx + 11.0, cy - 9.0, 3.0, WHITE);
            c.line(cx - 4.0, cy - 13.0, cx + 4.0, cy - 13.0, 3.0, WHITE);
            c.line(cx - 9.0, cy - 6.0, cx - 7.0, cy + 13.0, 3.0, WHITE);
            c.line(cx + 9.0, cy - 6.0, cx + 7.0, cy + 13.0, 3.0, WHITE);
            c.line(cx - 7.0, cy + 13.0, cx + 7.0, cy + 13.0, 3.0, WHITE);
        }
        Icon::Door => {
            c.frame(cx as i32 - 9, cy as i32 - 14, 18, 28, 3, WHITE);
            c.disc(cx + 4.0, cy, 2.0, WHITE);
        }
        Icon::Air => {
            for k in 0..3 {
                let y = cy - 8.0 + 8.0 * k as f32;
                c.line(cx - 12.0, y, cx + 8.0 - 4.0 * k as f32, y, 3.0, WHITE);
            }
        }
        Icon::Suitcase => icon_suitcase(c, cx, cy, WHITE, BLACK),
        Icon::Bolt => {
            c.line(cx + 4.0, cy - 14.0, cx - 6.0, cy + 1.0, 3.0, WHITE);
            c.line(cx - 6.0, cy + 1.0, cx + 6.0, cy - 1.0, 3.0, WHITE);
            c.line(cx + 6.0, cy - 1.0, cx - 4.0, cy + 14.0, 3.0, WHITE);
        }
    }
}

fn sub_footer(c: &mut Canvas, f: &mut Fonts, s: &State, y: i32) {
    let text = fill(s.t.sub_footer, &[("build", &BUILD.to_string()), ("s", &SUB_SCREEN_TIMEOUT.to_string())]);
    c.text(f, Weight::Regular, 14.0, MARGIN, y, &text, GRAY_TEXT);
}

fn back_button(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let (x, y, w, h) = back_rect();
    c.frame(x, y, w, h, 2, BLACK);
    c.text_center(f, Weight::Regular, 22.0, width() / 2, y + h / 2 + 8, s.t.back, BLACK);
}

fn sub_header(c: &mut Canvas, f: &mut Fonts, s: &State, title: &str, subtitle: &str) {
    c.clear(WHITE);
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, title, BLACK);
    c.text(f, Weight::Regular, 16.0, MARGIN, 80, subtitle, GRAY_TEXT);
    let (time, _) = s.clock();
    c.text_right(f, Weight::Light, 40.0, right(), 70, &time, GRAY_TEXT);
}

/// Whatever the state asks for: alert, sub-screen or main screen.
pub fn screen(c: &mut Canvas, f: &mut Fonts, s: &State) {
    if s.alert() {
        return alert(c, f, s);
    }
    match s.view {
        View::SetPoint(room, value) => set_point(c, f, s, room, value),
        View::RoofWindows => roof_windows(c, f, s),
        View::Fireplace => fireplace(c, f, s),
        View::Leaving => leaving(c, f, s),
        View::Main => main(c, f, s),
    }
}

/// Short rain text for the main screen tile.
fn rain_short(s: &State) -> String {
    let Some(w) = &s.cfg.roof_windows else { return String::new() };
    match w.rain.as_deref().and_then(|r| s.values.get(r)) {
        Some(v) if !v.is_empty() && v != "unknown" && v != "unavailable" => match &w.rain_short_strip {
            Some(strip) => v.replace(strip.as_str(), ""),
            None => v.clone(),
        },
        _ => s.t.windows_and_blinds.into(),
    }
}

fn main(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let (cfg, t) = (&s.cfg, s.t);
    c.clear(WHITE);
    let (time, date) = s.clock();

    // Header: title, date; battery and clock on the right
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, cfg.title.as_deref().unwrap_or(t.title), BLACK);
    let mut subtitle = date;
    if let Some(w) = &cfg.waste {
        if let (Some(types), Some(day)) = (s.attr_str(&w.sensor, &w.types_attribute), s.attr_str(&w.sensor, &w.day_attribute)) {
            subtitle += &fill(t.collection_subtitle, &[("day", day), ("types", &types.to_lowercase())]);
        }
    }
    let tw = f.width(Weight::Light, 60.0, &time);
    // The date line stops before the clock (and the battery, when shown): on the portrait canvas it can be too long
    let battery_room = if s.battery.is_some_and(|(n, ch)| !ch || n < 20) { 140 } else { 0 };
    let subtitle = f.fit(Weight::Regular, 16.0, &subtitle, right() - tw - 24 - battery_room - MARGIN);
    c.text(f, Weight::Regular, 16.0, MARGIN, 80, &subtitle, GRAY_TEXT);
    c.text_right(f, Weight::Light, 60.0, right(), 84, &time, BLACK);
    // Battery: the Kindle is always plugged in; shown only when not charging or low
    if let Some((level, charging)) = s.battery.filter(|(n, ch)| !*ch || *n < 20) {
        let text = if charging { fill(t.battery_charging, &[("n", &level.to_string())]) } else { format!("{} %", level) };
        let xt = right() - tw - 24 - f.width(Weight::Regular, 16.0, &text);
        c.text(f, Weight::Regular, 16.0, xt, 78, &text, GRAY_TEXT);
        let xb = xt - 38;
        c.frame(xb, 64, 26, 14, 2, BLACK);
        c.rect(xb + 27, 68, 3, 6, BLACK);
        c.rect(xb + 3, 67, (20 * level.min(100) as i32) / 100, 8, BLACK);
    }

    // Suggestion band: one at a time; nothing to suggest = the space stays empty
    if let Some(sug) = s.suggestion() {
        c.rect(MARGIN, Y_BAND, right() - MARGIN, H_BAND, BLACK);
        c.rect(MARGIN, Y_BAND, 6, H_BAND, WHITE);
        band_icon(c, sug.icon, (MARGIN + 36) as f32, (Y_BAND + H_BAND / 2) as f32);
        let room = right() - MARGIN - 66 - if sug.action.is_some() { W_CTA } else { 0 } - 16;
        let (title, detail) = (f.fit(Weight::SemiBold, 20.0, &sug.title, room), f.fit(Weight::Regular, 16.0, &sug.detail, room));
        c.text(f, Weight::SemiBold, 20.0, MARGIN + 66, Y_BAND + 36, &title, WHITE);
        c.text(f, Weight::Regular, 16.0, MARGIN + 66, Y_BAND + 62, &detail, GRAY_LIGHT);
        if let Some(cta) = sug.action {
            let label = match &cta {
                Cta::Service(l, _, _, _) => l.as_str(),
                Cta::Fireplace => t.see,
            };
            let (xa, ya, wa, ha) = cta_rect();
            c.rect(xa, ya, wa, ha, GRAY_DARK);
            c.text(f, Weight::SemiBold, 18.0, xa + 20, ya + ha / 2 + 6, label, WHITE);
        }
    }

    // Rooms (one model for all) + Outside
    for (i, r) in cfg.rooms.iter().enumerate().take(7) {
        let (x, y, w, _) = room_rect(i);
        let mut bottom = s
            .attr_f64(&r.climate, "temperature")
            .map(|v| fill(t.set_to, &[("v", &s.set_point(v))]))
            .unwrap_or_else(|| t.set_unknown.into());
        if let Some(rt) = r.return_timer.as_ref().filter(|rt| s.values.get(&rt.timer).map(|v| v == "active").unwrap_or(false)) {
            if let Some(end) = s.attr_str(&rt.timer, "finishes_at").and_then(iso_epoch) {
                let m = ((end - epoch()) as f64 / 60.0).ceil().max(1.0);
                bottom += &fill(t.back_to, &[("t", &s.set_point(rt.temperature)), ("m", &m.to_string())]);
            }
        }
        if let Some(co2) = r.co2.as_deref().and_then(|e| s.num(e)) {
            bottom += if co2 > 1200.0 {
                t.air_out
            } else if co2 > 1000.0 {
                t.air_so_so
            } else {
                ""
            };
        } else if let Some(h) = r.humidity.as_deref().and_then(|e| s.num(e)) {
            bottom += &format!(" · {:.0} %", h);
        }
        room_tile(c, f, x, y, w, &r.name, s.room_temperature(i).map(|v| s.degrees(v)), &bottom, s.heating(&r.climate));
    }
    let (x, y, w, h) = room_rect(7);
    c.frame(x, y, w, h, 2, GRAY_BORDER);
    c.text(f, Weight::Regular, 16.0, x + 16, y + 28, t.outside, GRAY_TEXT);
    c.text(f, Weight::Regular, 32.0, x + 16, y + 68, &s.outside().map(|v| s.degrees(v)).unwrap_or_else(|| "–".into()), BLACK);
    // Feels like, only when 1° away or more; tonight's minimum
    let whole = |v: f64| format!("{:.0}°", v.round() + 0.0).replace('-', "−");
    let feels =
        cfg.outside.feels_like.as_deref().and_then(|e| s.num(e)).filter(|r| s.outside().map(|o| (r - o).abs() >= 1.0).unwrap_or(false));
    let night = cfg.outside.night_min.as_deref().and_then(|e| s.num(e));
    let bottom = match (feels, night) {
        (Some(r), Some(n)) => format!("{} · {}", fill(t.feels, &[("t", &whole(r))]), fill(t.tonight_lower, &[("t", &whole(n))])),
        (Some(r), None) => fill(t.feels, &[("t", &whole(r))]),
        (None, Some(n)) => fill(t.tonight, &[("t", &whole(n))]),
        (None, None) => String::new(),
    };
    c.text(f, Weight::Regular, 14.0, x + 16, y + 92, &bottom, GRAY_TEXT);

    // Actions
    let actions = s.actions();
    if !actions.is_empty() {
        c.text(f, Weight::Regular, 16.0, MARGIN, y_actions() - 10, t.actions, GRAY_TEXT);
    }
    let scene = s.scene();
    for (k, a) in actions.iter().enumerate() {
        match a {
            Action::Bright | Action::Dim => {
                let bright = *a == Action::Bright;
                let active = scene == Some(*a);
                let detail = if active {
                    t.tap_off
                } else if bright {
                    t.bright_detail
                } else {
                    t.dim_detail
                };
                action_tile(c, f, k, if bright { t.bright } else { t.dim }, detail, active, &|c, cx, cy, ink, bg| {
                    if bright {
                        c.icon_sun(cx, cy, 12.0, ink, bg)
                    } else {
                        c.icon_candle(cx, cy, 12.0, ink)
                    }
                });
            }
            Action::Coffee => {
                let Some(cf) = &cfg.coffee else { continue };
                // Countdown of the heating, then of the automatic switch-off
                let detail = match (s.is_on(&cf.switch), s.changes.get(&cf.switch)) {
                    (true, Some(lc)) => {
                        let since = epoch() as f64 - lc;
                        if since < cf.heat_minutes * 60.0 {
                            fill(t.coffee_heating, &[("m", &((cf.heat_minutes * 60.0 - since) / 60.0).ceil().max(1.0).to_string())])
                        } else {
                            fill(t.coffee_ready, &[("m", &((cf.off_minutes * 60.0 - since) / 60.0).ceil().max(1.0).to_string())])
                        }
                    }
                    (true, None) => t.coffee_on.into(),
                    _ => t.tap_on.into(),
                };
                action_tile(c, f, k, t.coffee, &detail, s.is_on(&cf.switch), &|c, cx, cy, ink, _| icon_cup(c, cx, cy, ink));
            }
            Action::RoofWindows => {
                let Some(rw) = &cfg.roof_windows else { continue };
                action_tile(c, f, k, &format!("{}  ›", rw.title), &rain_short(s), false, &|c, cx, cy, ink, _| {
                    icon_roof_window(c, cx, cy, ink)
                });
            }
            Action::Fireplace => {
                let Some(fp) = &cfg.fireplace else { continue };
                let detail = if s.fire_lit() {
                    t.fire_lit.to_string()
                } else {
                    s.values
                        .get(&fp.forecast)
                        .filter(|v| *v != "unknown" && *v != "unavailable")
                        .cloned()
                        .unwrap_or_else(|| t.hourly_weather.into())
                };
                action_tile(c, f, k, &format!("{}  ›", t.fireplace), &detail, s.fire_lit(), &|c, cx, cy, ink, _| {
                    c.icon_flame(cx, cy, 13.0, ink)
                });
            }
            Action::Door => {
                let Some(d) = &cfg.door else { continue };
                // Tap = open for `minutes`; during the countdown (black), tap = lock again
                let (detail, active, open) = if s.door_timer() {
                    let end = s
                        .attr_str(&d.timer, "finishes_at")
                        .and_then(iso_epoch)
                        .or_else(|| s.changes.get(&d.timer).map(|lc| *lc as i64 + d.minutes * 60));
                    let left = end.map(|e| ((e - epoch()) as f64 / 60.0).ceil().max(1.0)).unwrap_or(d.minutes as f64);
                    (fill(t.door_open_left, &[("m", &left.to_string())]), true, true)
                } else {
                    match s.values.get(&d.lock).map(|v| v.as_str()) {
                        Some("locked") => (fill(t.door_tap_open, &[("m", &d.minutes.to_string())]), false, false),
                        Some("unlocked") | Some("open") | Some("unlatched") => (t.unlocked.to_string(), false, true),
                        Some("locking") => (t.locking.to_string(), false, false),
                        Some("unlocking") | Some("opening") => (t.unlocking.to_string(), false, true),
                        Some("jammed") => (t.jammed.to_string(), false, false),
                        _ => (t.lock_unreachable.to_string(), false, false),
                    }
                };
                action_tile(c, f, k, t.door, &detail, active, &|c, cx, cy, ink, bg| icon_lock(c, cx, cy, ink, bg, open));
            }
            Action::Away => {
                // Tap = confirmation screen; while away (black), tap = back home
                let away = s.away();
                let (title, detail) = if away { (t.away, t.tap_back) } else { (t.leaving, t.tap_away) };
                action_tile(c, f, k, title, detail, away, &|c, cx, cy, ink, bg| icon_suitcase(c, cx, cy, ink, bg));
            }
        }
    }

    // Footer: nothing when all is well; only the loss of HA
    if !s.connected {
        let text = match &s.disconnected_at {
            Some(h) => fill(t.ha_disconnected_since, &[("time", h)]),
            None => t.ha_disconnected.into(),
        };
        c.text(f, Weight::SemiBold, 16.0, MARGIN, height() - 16, &text, BLACK);
    }
}

/// Roof window screen: the weather to decide, then up / ■ / down per row. No state: the button touched stays
/// black a few seconds and "… sent" is shown below.
fn roof_windows(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(rw) = &s.cfg.roof_windows else { return };
    let t = s.t;
    sub_header(c, f, s, &rw.title, &rw.subtitle);
    // Weather strip: current sky and temperature, next rain
    c.rect(MARGIN, Y_WINDOWS_WEATHER, right() - MARGIN, 70, 0xEE);
    let mut line = t.sky(s.cfg.weather.as_deref().and_then(|w| s.values.get(w)).map(String::as_str).unwrap_or("")).to_string();
    if let Some(v) = s.outside() {
        line = format!("{}, {}", line, s.degrees(v));
    }
    c.text(f, Weight::SemiBold, 22.0, MARGIN + 20, Y_WINDOWS_WEATHER + 32, &line, BLACK);
    if let Some(v) = rw.rain.as_deref().and_then(|r| s.values.get(r)).filter(|v| !v.is_empty() && *v != "unknown" && *v != "unavailable") {
        c.text(f, Weight::Regular, 16.0, MARGIN + 20, Y_WINDOWS_WEATHER + 58, v, GRAY_TEXT);
    }
    let now = epoch();
    for (i, row) in rw.rows.iter().enumerate().take(2) {
        let y = y_window_row(i);
        // Beside the buttons; in portrait above them
        let cy = if is_portrait() { y - 52 } else { y + H_WINDOW_ROW / 2 };
        roof_window(c, (MARGIN + 60) as f32, cy as f32, i == 1);
        c.text(f, Weight::SemiBold, 24.0, MARGIN + 130, cy + 9, &row.name, BLACK);
        for b in 0..3 {
            let (x, w) = window_button(b);
            let pressed = matches!(s.window_sent, Some((r, k, when)) if r == i && k == b && now - when < SENT_HIGHLIGHT);
            let (bg, ink) = if pressed { (BLACK, WHITE) } else { (WHITE, BLACK) };
            c.rect(x, y, w, H_WINDOW_ROW, bg);
            c.frame(x, y, w, H_WINDOW_ROW, 3, BLACK);
            let cy = y + H_WINDOW_ROW / 2;
            if b == 1 {
                c.rect(x + w / 2 - 10, cy - 10, 20, 20, ink);
            } else {
                let label = if b == 0 { &row.up } else { &row.down };
                let lw = f.width(Weight::SemiBold, 22.0, label);
                let start = x + w / 2 - (lw + 32) / 2;
                triangle(c, start + 12, cy, b == 0, 13, ink);
                c.text(f, Weight::SemiBold, 22.0, start + 32, cy + 8, label, ink);
            }
        }
    }
    if let Some((r, b, _)) = s.window_sent {
        if let Some(row) = rw.rows.get(r) {
            let what = match b {
                0 => row.up.as_str(),
                1 => t.stop,
                _ => row.down.as_str(),
            };
            c.text(
                f,
                Weight::SemiBold,
                16.0,
                x_window_buttons(),
                y_window_row(1) + H_WINDOW_ROW + 40,
                &fill(t.sent, &[("what", what)]),
                BLACK,
            );
        }
    }
    back_button(c, f, s);
    sub_footer(c, f, s, height() - 8);
}

/// Fireplace screen: advice and "Fire lit" button in the band, then the next 12 hours (temperature, cloud cover
/// bar, sky). Night on gray; the advised hour is framed.
fn fireplace(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(fp) = &s.cfg.fireplace else { return };
    let t = s.t;
    sub_header(c, f, s, t.fireplace, t.fireplace_subtitle);
    c.rect(MARGIN, Y_FIRE_BAND, right() - MARGIN, h_fire_band(), 0xEE);
    let text =
        s.values.get(&fp.forecast).map(String::as_str).filter(|v| *v != "unknown" && *v != "unavailable").unwrap_or(t.forecast_unavailable);
    // Beside the button; in portrait the button is under the text
    let room = if is_portrait() { right() - 2 * MARGIN - 8 } else { fire_button_rect().0 - MARGIN - 36 };
    let title = f.fit(Weight::SemiBold, 24.0, &s.fire_title(text), room);
    c.text(f, Weight::SemiBold, 24.0, MARGIN + 20, Y_FIRE_BAND + 36, &title, BLACK);
    if let Some(reason) = s.attr_str(&fp.forecast, &fp.reason_attribute) {
        let reason = f.fit(Weight::Regular, 16.0, reason, room);
        c.text(f, Weight::Regular, 16.0, MARGIN + 20, Y_FIRE_BAND + 62, &reason, GRAY_TEXT);
    }
    let (bx, by, bw, bh) = fire_button_rect();
    if s.fire_lit() {
        c.rect(bx, by, bw, bh, BLACK);
        c.icon_flame((bx + 30) as f32, (by + bh / 2) as f32, 12.0, WHITE);
        let since = s
            .changes
            .get(&fp.fire)
            .map(|lc| fill(t.lit_at, &[("time", &s.time_of(*lc as i64))]))
            .unwrap_or_else(|| t.fire_lit_button.into());
        c.text(f, Weight::SemiBold, 20.0, bx + 56, by + 26, &since, WHITE);
        c.text(f, Weight::Regular, 14.0, bx + 56, by + 46, t.tap_cancel, GRAY_LIGHT);
    } else {
        c.rect(bx, by, bw, bh, WHITE);
        c.frame(bx, by, bw, bh, 3, BLACK);
        c.icon_flame((bx + 30) as f32, (by + bh / 2) as f32, 12.0, BLACK);
        c.text(f, Weight::SemiBold, 20.0, bx + 56, by + bh / 2 + 7, t.fire_lit_button, BLACK);
    }

    // The 12 hours
    let advised = s.attr(&fp.forecast, &fp.hour_attribute).and_then(Value::as_i64);
    let hours = s.attr(&fp.forecast, &fp.hours_attribute).and_then(Value::as_array).cloned().unwrap_or_default();
    let w = (right() - MARGIN) as f32 / 12.0;
    let (top, bottom) = (y_bars()[0], y_bars()[1]);
    for (i, h) in hours.iter().take(12).enumerate() {
        let (xa, xb) = ((MARGIN as f32 + i as f32 * w) as i32, (MARGIN as f32 + (i + 1) as f32 * w) as i32);
        let cx = (xa + xb) / 2;
        let night = h[fp.day_key.as_str()].as_bool() == Some(false);
        let bg = if night { 0xEE } else { WHITE };
        if night {
            c.rect(xa, y_fire_temps() - 32, xb - xa, y_hours() + 24 - (y_fire_temps() - 32), bg);
        }
        if let Some(temp) = h["t"].as_i64() {
            c.text_center(f, Weight::SemiBold, 24.0, cx, y_fire_temps(), &format!("{}°", temp), BLACK);
        }
        let n = h["n"].as_i64().unwrap_or(0).clamp(0, 100) as i32;
        c.frame(xa + 14, top, xb - xa - 28, bottom - top, 1, GRAY_LIGHT);
        let hh = (bottom - top) * n / 100;
        c.rect(xa + 14, bottom - hh, xb - xa - 28, hh, if night { 0x99 } else { GRAY_TEXT });
        let pc = format!("{} %", n);
        if n >= 88 {
            c.text_center(f, Weight::Regular, 15.0, cx, bottom - hh + 18, &pc, WHITE);
        } else {
            c.text_center(f, Weight::Regular, 15.0, cx, bottom - hh - 8, &pc, BLACK);
        }
        icon_sky(c, cx as f32, y_sky() as f32, h["c"].as_str().unwrap_or(""), bg);
        if let Some(hour) = h["h"].as_i64() {
            c.text_center(f, Weight::Regular, if is_portrait() { 15.0 } else { 18.0 }, cx, y_hours(), &t.hour(hour), GRAY_TEXT);
            if advised == Some(hour) {
                c.frame(xa + 2, y_fire_temps() - 34, xb - xa - 4, y_hours() + 26 - (y_fire_temps() - 34), 4, BLACK);
            }
        }
    }
    if hours.is_empty() {
        c.text_center(f, Weight::Regular, 20.0, width() / 2, 380, t.forecast_waiting, GRAY_TEXT);
    }
    back_button(c, f, s);
    sub_footer(c, f, s, height() - 8);
}

/// Full-screen alert (set by HA): the patio door is open while a room heats. Goes away when it is closed.
fn alert(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(p) = &s.cfg.patio_door else { return };
    let t = s.t;
    c.clear(BLACK);
    let minutes = s.changes.get(&p.sensor).map(|lc| ((epoch() as f64 - lc) / 60.0) as i64).unwrap_or(0);
    let rooms: Vec<&str> = p
        .alert_rooms
        .iter()
        .filter(|(_, room)| s.cfg.room(room).map(|r| s.heating(&r.climate)).unwrap_or(false))
        .map(|(label, _)| label.as_str())
        .collect();
    let heating = if rooms.is_empty() { t.heating_on.to_string() } else { fill(t.heating_on_in, &[("rooms", &rooms.join(t.and))]) };
    // Stylized door
    c.frame(width() / 2 - 60, 120, 120, 200, 6, WHITE);
    c.disc((width() / 2 + 33) as f32, 222.0, 8.0, WHITE);
    c.text_center(f, Weight::SemiBold, 56.0, width() / 2, 420, t.patio_open, WHITE);
    // With several rooms the line can be too long, above all in portrait: smaller first, then shortened
    let detail = fill(t.alert_detail, &[("heating", &heating), ("m", &minutes.to_string())]);
    let room = right() - MARGIN;
    let size = [28.0, 24.0, 20.0].into_iter().find(|z| f.width(Weight::Regular, *z, &detail) <= room).unwrap_or(20.0);
    let detail = f.fit(Weight::Regular, size, &detail, room);
    c.text_center(f, Weight::Regular, size, width() / 2, 476, &detail, GRAY_LIGHT);
    c.text_center(f, Weight::Regular, 24.0, width() / 2, 560, t.alert_close, WHITE);
    let (time, _) = s.clock();
    c.text_right(f, Weight::Light, 40.0, right(), 70, &time, GRAY_LIGHT);
}

fn confirm_buttons(c: &mut Canvas, f: &mut Fonts, cancel: &str, confirm: &str) {
    let ((x, y, w, h), (x2, _, _, _)) = confirm_rects();
    c.rect(x, y, w, h, WHITE);
    c.frame(x, y, w, h, 2, BLACK);
    c.text_center(f, Weight::Regular, 22.0, x + w / 2, y + h / 2 + 8, cancel, BLACK);
    c.rect(x2, y, w, h, BLACK);
    c.text_center(f, Weight::SemiBold, 22.0, x2 + w / 2, y + h / 2 + 8, confirm, WHITE);
}

/// Set point screen of a room: − / + by 1 °C, Cancel / OK.
fn set_point(c: &mut Canvas, f: &mut Fonts, s: &State, room: usize, value: f64) {
    let Some(r) = s.cfg.rooms.get(room) else { return };
    let t = s.t;
    c.clear(WHITE);
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, &r.name, BLACK);
    let current = s.attr_f64(&r.climate, "temperature");
    c.text(
        f,
        Weight::Regular,
        16.0,
        MARGIN,
        80,
        &current.map(|v| fill(t.currently_set, &[("v", &s.set_point(v))])).unwrap_or_default(),
        GRAY_TEXT,
    );
    if let Some(temp) = s.room_temperature(room) {
        c.text_right(f, Weight::Regular, 20.0, right(), 54, &fill(t.it_is, &[("t", &s.degrees(temp))]), GRAY_TEXT);
    }
    if s.heating(&r.climate) {
        c.icon_heat(right() - 24, 64, 22.0, BLACK);
    }
    // − and + on both sides of the new set point
    let (minus, plus_button) = plus_minus_rects();
    for ((x, y, w, h), plus) in [(minus, false), (plus_button, true)] {
        c.rect(x, y, w, h, WHITE);
        c.frame(x, y, w, h, 2, BLACK);
        let (cx, cy) = ((x + w / 2) as f32, (y + h / 2) as f32);
        c.line(cx - 30.0, cy, cx + 30.0, cy, 6.0, BLACK);
        if plus {
            c.line(cx, cy - 30.0, cx, cy + 30.0, 6.0, BLACK);
        }
    }
    c.text_center(f, Weight::Light, 104.0, width() / 2, y_plus_minus() + 116, &format!("{}°", s.set_point(value)), BLACK);
    let changed = current.map(|v| (v - value).abs() >= 0.05).unwrap_or(true);
    c.text_center(
        f,
        Weight::Regular,
        18.0,
        width() / 2,
        y_plus_minus() + H_PLUS_MINUS + 40,
        if changed { t.new_set_point } else { t.current_set_point },
        GRAY_TEXT,
    );
    confirm_buttons(c, f, t.cancel, t.ok);
    sub_footer(c, f, s, height() - 16);
}

/// "Leaving?" screen: what away mode does, then Cancel / Leave.
fn leaving(c: &mut Canvas, f: &mut Fonts, s: &State) {
    let Some(a) = &s.cfg.away else { return };
    let t = s.t;
    c.clear(WHITE);
    c.text(f, Weight::SemiBold, 28.0, MARGIN, 54, t.leaving_question, BLACK);
    c.text(f, Weight::Regular, 16.0, MARGIN, 80, &a.summary, GRAY_TEXT);
    for (i, (title, text)) in a.details.iter().enumerate().take(6) {
        let y = if is_portrait() { 190 + 96 * i as i32 } else { 170 + 72 * i as i32 };
        c.text(f, Weight::SemiBold, 20.0, MARGIN, y, title, BLACK);
        if is_portrait() {
            // The text does not fit beside the title: it goes under it
            let text = f.fit(Weight::Regular, 20.0, text, right() - MARGIN);
            c.text(f, Weight::Regular, 20.0, MARGIN, y + 30, &text, BLACK);
            c.rect(MARGIN, y + 48, right() - MARGIN, 1, GRAY);
        } else {
            c.text(f, Weight::Regular, 20.0, MARGIN + 170, y, text, BLACK);
            c.rect(MARGIN, y + 24, right() - MARGIN, 1, GRAY);
        }
    }
    confirm_buttons(c, f, t.cancel, t.leave);
    sub_footer(c, f, s, height() - 16);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inside_canvas(r: Rect) -> bool {
        r.0 >= 0 && r.1 >= 0 && r.0 + r.2 <= width() && r.1 + r.3 <= height()
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    #[test]
    fn every_touch_target_is_on_the_canvas_in_both_orientations() {
        for portrait in [false, true] {
            set_portrait(portrait);
            assert_eq!((width(), height()), if portrait { (758, 1024) } else { (1024, 758) });
            let mut rects: Vec<Rect> = (0..8).map(room_rect).chain((0..7).map(action_rect)).collect();
            rects.extend([
                back_rect(),
                cta_rect(),
                fire_button_rect(),
                confirm_rects().0,
                confirm_rects().1,
                plus_minus_rects().0,
                plus_minus_rects().1,
            ]);
            for i in 0..2 {
                rects.extend((0..3).map(|b| window_button_rect(i, b)));
            }
            assert!(rects.iter().all(|r| inside_canvas(*r)), "portrait: {portrait}");
        }
    }

    #[test]
    fn tiles_and_buttons_do_not_overlap_in_portrait() {
        set_portrait(true);
        let tiles: Vec<Rect> = (0..8).map(room_rect).chain((0..7).map(action_rect)).collect();
        for (i, a) in tiles.iter().enumerate() {
            assert!(tiles.iter().skip(i + 1).all(|b| !overlap(*a, *b)), "tile {i}");
        }
        // Rooms end above the actions label, the buttons of the two window rows are apart
        assert!(room_rect(7).1 + H_ROOM < y_actions() - 10);
        assert!(window_button_rect(0, 0).1 + H_WINDOW_ROW < window_button_rect(1, 0).1);
        assert!(window_button_rect(1, 2).1 + H_WINDOW_ROW < back_rect().1);
        let (m, p) = plus_minus_rects();
        assert!(m.0 + m.2 < p.0);
    }

    /// These texts are drawn without being shortened: a translation that is too long runs out of its tile.
    #[test]
    fn texts_fit_in_their_tiles_in_every_language() {
        use kindle_ui::i18n::Lang;
        let mut f = Fonts::load();
        let mut too_long = vec![];
        for lang in [Lang::En, Lang::Fr, Lang::Lt] {
            let t = crate::texts::texts(lang);
            for portrait in [false, true] {
                set_portrait(portrait);
                let mut check = |weight, size, room: i32, text: &str| {
                    let w = f.width(weight, size, text);
                    if w > room {
                        too_long.push(format!("{lang:?} portrait={portrait}: {text:?} {w} > {room}"));
                    }
                };
                let action = w_tile() - 58 - 6;
                for title in [t.bright, t.dim, t.coffee, t.door, t.away, t.leaving, &format!("{}  ›", t.fireplace)] {
                    check(Weight::SemiBold, 20.0, action, title);
                }
                let minutes = |s| fill(s, &[("m", "15")]);
                for detail in [
                    t.tap_off,
                    t.bright_detail,
                    t.dim_detail,
                    &minutes(t.coffee_heating),
                    &minutes(t.coffee_ready),
                    t.coffee_on,
                    t.tap_on,
                    t.windows_and_blinds,
                    t.fire_lit,
                    t.hourly_weather,
                    &minutes(t.door_open_left),
                    &minutes(t.door_tap_open),
                    t.unlocked,
                    t.locking,
                    t.unlocking,
                    t.jammed,
                    t.lock_unreachable,
                    t.tap_back,
                    t.tap_away,
                ] {
                    check(Weight::Regular, 14.0, action, detail);
                }
                let set = fill(t.set_to, &[("v", "21.5")]);
                let back = fill(t.back_to, &[("t", "18"), ("m", "45")]);
                let outside = format!("{} · {}", fill(t.feels, &[("t", "−12°")]), fill(t.tonight_lower, &[("t", "−15°")]));
                for bottom in [format!("{set}{}", t.air_out), format!("{set}{}", t.air_so_so), format!("{set}{back}"), outside] {
                    check(Weight::Regular, 14.0, w_tile() - 16 - 6, &bottom);
                }
                for cta in [t.i_lit_a_fire, t.bin_out, t.see] {
                    check(Weight::SemiBold, 18.0, W_CTA - 20 - 6, cta);
                }
                for button in [t.fire_lit_button, &fill(t.lit_at, &[("time", &t.time(20, 30))])] {
                    check(Weight::SemiBold, 20.0, W_FIRE_BUTTON - 56 - 6, button);
                }
                check(Weight::Regular, 14.0, W_FIRE_BUTTON - 56 - 6, t.tap_cancel);
                check(Weight::SemiBold, 56.0, width() - 2 * MARGIN, t.patio_open);
                check(Weight::Regular, 24.0, width() - 2 * MARGIN, t.alert_close);
                check(Weight::Regular, if portrait { 15.0 } else { 18.0 }, (right() - MARGIN) / 12, &t.hour(23));
            }
        }
        set_portrait(false);
        assert!(too_long.is_empty(), "{}", too_long.join("\n"));
    }
}
