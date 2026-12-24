//! 8-bit gray canvas sized from the screen profile (see `screen.rs`): shapes, icons, text (fontdue, IBM Plex Sans).

use fontdue::{Font, FontSettings, Metrics};
use std::collections::HashMap;

// Grays inspired by IBM Carbon, snapped to the 16 ink levels of the Kindle (multiples of 0x11): Carbon's Gray 10
// (#F4F4F4) came out as white, and gray text lacked contrast.
pub const BLACK: u8 = 0x00;
pub const WHITE: u8 = 0xFF;
/// Tile background.
pub const GRAY: u8 = 0xDD;
pub const GRAY_BORDER: u8 = 0x66;
/// Secondary text on black.
pub const GRAY_LIGHT: u8 = 0xBB;
/// Action button on black.
pub const GRAY_DARK: u8 = 0x44;
/// Secondary text on white.
pub const GRAY_TEXT: u8 = 0x33;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Light,
    Regular,
    SemiBold,
}

/// The three embedded IBM Plex Sans weights (OFL), with a glyph cache.
pub struct Fonts {
    light: Font,
    regular: Font,
    semibold: Font,
    cache: HashMap<(Weight, char, u32), (Metrics, Vec<u8>)>,
}

impl Fonts {
    pub fn load() -> Fonts {
        let f = |bytes: &[u8]| Font::from_bytes(bytes, FontSettings::default()).expect("invalid font");
        Fonts {
            light: f(include_bytes!("../fonts/IBMPlexSans-Light.ttf")),
            regular: f(include_bytes!("../fonts/IBMPlexSans-Regular.ttf")),
            semibold: f(include_bytes!("../fonts/IBMPlexSans-SemiBold.ttf")),
            cache: HashMap::new(),
        }
    }

    fn font(&self, w: Weight) -> &Font {
        match w {
            Weight::Light => &self.light,
            Weight::Regular => &self.regular,
            Weight::SemiBold => &self.semibold,
        }
    }

    fn glyph(&mut self, w: Weight, c: char, size: f32) -> &(Metrics, Vec<u8>) {
        let key = (w, c, size.to_bits());
        if !self.cache.contains_key(&key) {
            let r = self.font(w).rasterize(c, size);
            self.cache.insert(key, r);
        }
        &self.cache[&key]
    }

    /// Width of a text in pixels.
    pub fn width(&mut self, w: Weight, size: f32, text: &str) -> i32 {
        text.chars().map(|c| self.glyph(w, c, size).0.advance_width).sum::<f32>().round() as i32
    }

    /// The text, shortened with "…" to fit `max` pixels.
    pub fn fit(&mut self, w: Weight, size: f32, text: &str, max: i32) -> String {
        if self.width(w, size, text) <= max {
            return text.to_string();
        }
        let mut chars: Vec<char> = text.chars().collect();
        while chars.pop().is_some() {
            let t = format!("{}…", chars.iter().collect::<String>().trim_end());
            if self.width(w, size, &t) <= max {
                return t;
            }
        }
        String::new()
    }
}

pub struct Canvas {
    pub px: Vec<u8>,
    /// Width and height of the canvas (what the app draws).
    pub w: usize,
    pub h: usize,
    /// The canvas is landscape and is rotated to the portrait panel when displayed.
    pub rotate: bool,
}

impl Canvas {
    pub fn new(s: &crate::screen::Screen) -> Canvas {
        Canvas { px: vec![WHITE; s.w * s.h], w: s.w, h: s.h, rotate: s.rotate }
    }

    pub fn clear(&mut self, c: u8) {
        self.px.fill(c);
    }

    fn point(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y.max(0)..(y + h).min(self.h as i32) {
            for xx in x.max(0)..(x + w).min(self.w as i32) {
                self.px[yy as usize * self.w + xx as usize] = c;
            }
        }
    }

    /// Filled rounded rectangle, with an optional outline (thickness, color).
    #[allow(clippy::too_many_arguments)]
    pub fn rounded_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, fill: u8, outline: Option<(i32, u8)>) {
        let inside = |xx: i32, yy: i32, inset: i32| -> bool {
            let (x0, y0, x1, y1, rr) = (x + inset, y + inset, x + w - 1 - inset, y + h - 1 - inset, (r - inset).max(0));
            if xx < x0 || xx > x1 || yy < y0 || yy > y1 {
                return false;
            }
            let cx = if xx < x0 + rr {
                x0 + rr
            } else if xx > x1 - rr {
                x1 - rr
            } else {
                xx
            };
            let cy = if yy < y0 + rr {
                y0 + rr
            } else if yy > y1 - rr {
                y1 - rr
            } else {
                yy
            };
            let (dx, dy) = (xx - cx, yy - cy);
            dx * dx + dy * dy <= rr * rr
        };
        for yy in y..y + h {
            for xx in x..x + w {
                if !inside(xx, yy, 0) {
                    continue;
                }
                let c = match outline {
                    Some((t, oc)) if !inside(xx, yy, t) => oc,
                    _ => fill,
                };
                self.point(xx, yy, c);
            }
        }
    }

    /// Rectangle outline of thickness `t`.
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, c: u8) {
        self.rect(x, y, w, t, c);
        self.rect(x, y + h - t, w, t, c);
        self.rect(x, y, t, h, c);
        self.rect(x + w - t, y, t, h, c);
    }

    /// Filled disc.
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: u8) {
        for y in (cy - r).floor() as i32..=(cy + r).ceil() as i32 {
            for x in (cx - r).floor() as i32..=(cx + r).ceil() as i32 {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                if dx * dx + dy * dy <= r * r {
                    self.point(x, y, c);
                }
            }
        }
    }

    /// Thick segment with round caps.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, c: u8) {
        let r = t / 2.0;
        let (minx, maxx) = (x0.min(x1) - r, x0.max(x1) + r);
        let (miny, maxy) = (y0.min(y1) - r, y0.max(y1) + r);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l2 = (dx * dx + dy * dy).max(1e-6);
        for y in miny.floor() as i32..=maxy.ceil() as i32 {
            for x in minx.floor() as i32..=maxx.ceil() as i32 {
                let (px, py) = (x as f32 - x0, y as f32 - y0);
                let k = ((px * dx + py * dy) / l2).clamp(0.0, 1.0);
                let (qx, qy) = (px - k * dx, py - k * dy);
                if qx * qx + qy * qy <= r * r {
                    self.point(x, y, c);
                }
            }
        }
    }

    /// "Heating" icon: three vertical heat waves in a square of side `s`.
    pub fn icon_heat(&mut self, x: i32, y: i32, s: f32, c: u8) {
        for k in 0..3 {
            let cx = x as f32 + s * (0.25 + 0.25 * k as f32);
            let mut prev: Option<(f32, f32)> = None;
            for i in 0..=16 {
                let v = i as f32 / 16.0;
                let px = cx + (v * std::f32::consts::PI * 2.0).sin() * s * 0.07;
                let py = y as f32 + s * (0.1 + 0.8 * v);
                if let Some((ax, ay)) = prev {
                    self.line(ax, ay, px, py, (s / 11.0).max(1.6), c);
                }
                prev = Some((px, py));
            }
        }
    }

    /// Sun icon (center, outer radius `r`).
    pub fn icon_sun(&mut self, cx: f32, cy: f32, r: f32, c: u8, bg: u8) {
        self.disc(cx, cy, r * 0.42, c);
        self.disc(cx, cy, r * 0.42 - r * 0.14, bg);
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let (s, co) = a.sin_cos();
            self.line(cx + co * r * 0.65, cy + s * r * 0.65, cx + co * r, cy + s * r, r * 0.14, c);
        }
    }

    /// Candle icon (center, height about 2r).
    pub fn icon_candle(&mut self, cx: f32, cy: f32, r: f32, c: u8) {
        self.rect((cx - r * 0.3) as i32, (cy - r * 0.1) as i32, (r * 0.6) as i32, (r * 1.1) as i32, c);
        self.disc(cx, cy - r * 0.55, r * 0.22, c);
        self.line(cx, cy - r * 0.95, cx, cy - r * 0.55, r * 0.2, c);
    }

    /// Moon icon (crescent).
    pub fn icon_moon(&mut self, cx: f32, cy: f32, r: f32, c: u8, bg: u8) {
        self.disc(cx, cy, r * 0.8, c);
        self.disc(cx + r * 0.38, cy - r * 0.3, r * 0.68, bg);
    }

    /// Flame icon.
    pub fn icon_flame(&mut self, cx: f32, cy: f32, r: f32, c: u8) {
        self.disc(cx, cy + r * 0.3, r * 0.55, c);
        for i in 0..10 {
            let v = i as f32 / 10.0;
            self.line(cx - r * 0.5 * (1.0 - v), cy + r * 0.25 - v * r * 0.6, cx + r * 0.1 * v, cy - r * 0.95, r * 0.12, c);
            self.line(cx + r * 0.5 * (1.0 - v), cy + r * 0.25 - v * r * 0.6, cx + r * 0.1 * v, cy - r * 0.95, r * 0.12, c);
        }
    }

    /// Draws text; `y` is the baseline. Returns the x where the text ends.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, f: &mut Fonts, w: Weight, size: f32, x: i32, y: i32, text: &str, c: u8) -> i32 {
        let mut pen = x as f32;
        for ch in text.chars() {
            let (m, bitmap) = f.glyph(w, ch, size).clone();
            let gx = pen.round() as i32 + m.xmin;
            let gy = y - m.height as i32 - m.ymin;
            for j in 0..m.height {
                for i in 0..m.width {
                    let a = bitmap[j * m.width + i] as u32;
                    if a == 0 {
                        continue;
                    }
                    let (xx, yy) = (gx + i as i32, gy + j as i32);
                    if xx < 0 || yy < 0 || xx as usize >= self.w || yy as usize >= self.h {
                        continue;
                    }
                    let k = yy as usize * self.w + xx as usize;
                    let bg = self.px[k] as u32;
                    self.px[k] = ((bg * (255 - a) + c as u32 * a) / 255) as u8;
                }
            }
            pen += m.advance_width;
        }
        pen.round() as i32
    }

    /// Text right-aligned on `x_end`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_right(&mut self, f: &mut Fonts, w: Weight, size: f32, x_end: i32, y: i32, text: &str, c: u8) {
        let l = f.width(w, size, text);
        self.text(f, w, size, x_end - l, y, text, c);
    }

    /// Text centered on `cx`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_center(&mut self, f: &mut Fonts, w: Weight, size: f32, cx: i32, y: i32, text: &str, c: u8) {
        let l = f.width(w, size, text);
        self.text(f, w, size, cx - l / 2, y, text, c);
    }

    /// Copies an 8-bit gray image (`w` × `h` bytes, row by row) at (x, y).
    pub fn image(&mut self, x: i32, y: i32, w: usize, h: usize, px: &[u8]) {
        for j in 0..h {
            let yy = y + j as i32;
            if yy < 0 || yy as usize >= self.h {
                continue;
            }
            for i in 0..w {
                let xx = x + i as i32;
                if xx < 0 || xx as usize >= self.w {
                    continue;
                }
                self.px[yy as usize * self.w + xx as usize] = px[j * w + i];
            }
        }
    }

    /// Square gray image (`n` × `n` bytes), bilinear-scaled into a square of side `side`.
    pub fn image_square(&mut self, x: i32, y: i32, side: usize, src: &[u8], n: usize) {
        if side == 0 || n == 0 {
            return;
        }
        let r = n as f32 / side as f32;
        for j in 0..side {
            let yy = y + j as i32;
            if yy < 0 || yy as usize >= self.h {
                continue;
            }
            let sy = ((j as f32 + 0.5) * r - 0.5).clamp(0.0, (n - 1) as f32);
            let (y0, fy) = (sy as usize, sy.fract());
            let y1 = (y0 + 1).min(n - 1);
            for i in 0..side {
                let xx = x + i as i32;
                if xx < 0 || xx as usize >= self.w {
                    continue;
                }
                let sx = ((i as f32 + 0.5) * r - 0.5).clamp(0.0, (n - 1) as f32);
                let (x0, fx) = (sx as usize, sx.fract());
                let x1 = (x0 + 1).min(n - 1);
                let p = |a: usize, b: usize| src[a * n + b] as f32;
                let v = (p(y0, x0) * (1.0 - fx) + p(y0, x1) * fx) * (1.0 - fy) + (p(y1, x0) * (1.0 - fx) + p(y1, x1) * fx) * fy;
                self.px[yy as usize * self.w + xx as usize] = v.round() as u8;
            }
        }
    }
}
