use crate::grf::SpriteSet;
use crate::palette::{Colour, Palette, Shade, TextColour};

pub const FONT_BASE: usize = 2;
pub const FONT_HEIGHT: i32 = 10;
pub const SMALL_FONT_BASE: usize = 226;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && py >= self.y && px < self.x + self.w && py < self.y + self.h
    }

    pub fn intersect(&self, o: Rect) -> Rect {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = (self.x + self.w).min(o.x + o.w);
        let b = (self.y + self.h).min(o.y + o.h);
        Rect { x, y, w: (r - x).max(0), h: (b - y).max(0) }
    }

    pub fn shrink(&self, n: i32) -> Rect {
        Rect { x: self.x + n, y: self.y + n, w: (self.w - 2 * n).max(0), h: (self.h - 2 * n).max(0) }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
}

pub struct Canvas<'a> {
    pub width: i32,
    pub height: i32,
    pub pix: Vec<u32>,
    pub sprites: &'a SpriteSet,
    pub palette: &'a Palette,
    clip: Rect,
}

impl<'a> Canvas<'a> {
    pub fn new(width: i32, height: i32, sprites: &'a SpriteSet, palette: &'a Palette) -> Canvas<'a> {
        Canvas { width, height, pix: vec![0; (width * height) as usize], sprites, palette, clip: Rect::new(0, 0, width, height) }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    pub fn set_clip(&mut self, r: Rect) -> Rect {
        let old = self.clip;
        self.clip = r.intersect(self.bounds());
        old
    }

    pub fn restore_clip(&mut self, r: Rect) {
        self.clip = r;
    }

    pub fn fill_rect(&mut self, r: Rect, pal: u8) {
        let c = self.palette.rgb[pal as usize];
        let r = r.intersect(self.clip);
        for y in r.y..r.bottom() {
            let row = (y * self.width) as usize;
            self.pix[row + r.x as usize..row + r.right() as usize].fill(c);
        }
    }

    pub fn fill_rect_rgb(&mut self, r: Rect, c: u32) {
        let r = r.intersect(self.clip);
        for y in r.y..r.bottom() {
            let row = (y * self.width) as usize;
            self.pix[row + r.x as usize..row + r.right() as usize].fill(c);
        }
    }

    pub fn blend_rect(&mut self, r: Rect, c: u32, alpha: u32) {
        let r = r.intersect(self.clip);
        for y in r.y..r.bottom() {
            let row = (y * self.width) as usize;
            for p in &mut self.pix[row + r.x as usize..row + r.right() as usize] {
                *p = blend(*p, c, alpha);
            }
        }
    }

    pub fn diamond_blend(&mut self, x: i32, y: i32, zoom: u8, c: u32, alpha: u32) {
        let h = 32 >> zoom;
        for row in 0..h {
            let half = if row < h / 2 { row + 1 } else { h - row };
            let w = half * 4;
            self.blend_rect(Rect::new(x - w / 2, y + row, w, 1), c, alpha);
        }
    }

    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            if self.clip.contains(x, y) {
                self.pix[(y * self.width + x) as usize] = c;
            }
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    pub fn darken_rect(&mut self, r: Rect) {
        let r = r.intersect(self.clip);
        for y in r.y..r.bottom() {
            let row = (y * self.width) as usize;
            for p in &mut self.pix[row + r.x as usize..row + r.right() as usize] {
                *p = (*p >> 1) & 0x7F7F7F;
            }
        }
    }

    pub fn frame(&mut self, r: Rect, colour: Colour, lowered: bool, darkened: bool, border_only: bool) {
        let dark = self.palette.gradient(colour, Shade::Dark);
        let medium_dark = self.palette.gradient(colour, Shade::Light);
        let medium_light = self.palette.gradient(colour, Shade::Lighter);
        let light = self.palette.gradient(colour, Shade::Lightest);
        let inner = r.shrink(1);
        if lowered {
            self.fill_rect(Rect::new(r.x, r.y, 1, r.h), dark);
            self.fill_rect(Rect::new(r.x, r.y, r.w, 1), dark);
            self.fill_rect(Rect::new(r.right() - 1, inner.y, 1, inner.h), light);
            self.fill_rect(Rect::new(inner.x, r.bottom() - 1, r.w - 1, 1), light);
            if !border_only {
                self.fill_rect(inner, if darkened { medium_dark } else { medium_light });
            }
        } else {
            self.fill_rect(Rect::new(r.x, r.y, 1, r.h - 1), light);
            self.fill_rect(Rect::new(r.x, r.y, r.w - 1, 1), light);
            self.fill_rect(Rect::new(r.right() - 1, r.y, 1, r.h), dark);
            self.fill_rect(Rect::new(r.x, r.bottom() - 1, r.w, 1), dark);
            if !border_only {
                self.fill_rect(inner, medium_dark);
            }
        }
    }

    pub fn sprite_size(&self, id: usize) -> (i32, i32) {
        self.sprites.get(id).map_or((0, 0), |s| (s.width as i32, s.height as i32))
    }

    pub fn sprite(&mut self, id: usize, x: i32, y: i32) {
        self.sprite_ex(id, x, y, None, 0);
    }

    pub fn sprite_recolour(&mut self, id: usize, x: i32, y: i32, map: &[u8; 256]) {
        self.sprite_ex(id, x, y, Some(map), 0);
    }

    pub fn sprite_ex(&mut self, id: usize, x: i32, y: i32, map: Option<&[u8; 256]>, zoom: u8) {
        let Some(s) = self.sprites.get(id) else { return };
        let step = 1i32 << zoom;
        let sw = s.width as i32;
        let sh = s.height as i32;
        let dx = x + (s.x_offs as i32 >> zoom);
        let dy = y + (s.y_offs as i32 >> zoom);
        let dw = (sw + step - 1) >> zoom;
        let dh = (sh + step - 1) >> zoom;
        let dest = Rect::new(dx, dy, dw, dh).intersect(self.clip);
        if dest.w <= 0 || dest.h <= 0 {
            return;
        }
        let pal = &self.palette.rgb;
        for py in dest.y..dest.bottom() {
            let sy = ((py - dy) << zoom) as usize;
            let src_row = &s.pixels[sy * sw as usize..(sy + 1) * sw as usize];
            let row = (py * self.width) as usize;
            for px in dest.x..dest.right() {
                let sx = ((px - dx) << zoom) as usize;
                let mut p = src_row[sx];
                if p == 0 {
                    continue;
                }
                if let Some(m) = map {
                    p = m[p as usize];
                    if p == 0 {
                        continue;
                    }
                }
                self.pix[row + px as usize] = pal[p as usize];
            }
        }
    }

    pub fn sprite_tinted(&mut self, id: usize, x: i32, y: i32, pal: u8) {
        let Some(s) = self.sprites.get(id) else { return };
        let sw = s.width as i32;
        let dx = x + s.x_offs as i32;
        let dy = y + s.y_offs as i32;
        let dest = Rect::new(dx, dy, sw, s.height as i32).intersect(self.clip);
        let c = self.palette.rgb[pal as usize];
        for py in dest.y..dest.bottom() {
            let sy = (py - dy) as usize;
            let row = (py * self.width) as usize;
            for px in dest.x..dest.right() {
                if s.pixels[sy * sw as usize + (px - dx) as usize] != 0 {
                    self.pix[row + px as usize] = c;
                }
            }
        }
    }

    pub fn text_width(&self, text: &str) -> i32 {
        text.chars().map(|c| self.sprite_size(glyph(c, FONT_BASE)).0).sum()
    }

    pub fn text(&mut self, x: i32, y: i32, text: &str, colour: TextColour) -> i32 {
        self.text_font(x, y, text, colour, FONT_BASE, 0, colour != TextColour::Black)
    }

    pub fn text_no_shadow(&mut self, x: i32, y: i32, text: &str, colour: TextColour) -> i32 {
        self.text_font(x, y, text, colour, FONT_BASE, 0, false)
    }

    pub fn small_text(&mut self, x: i32, y: i32, text: &str, colour: TextColour) -> i32 {
        self.text_font(x, y, text, colour, SMALL_FONT_BASE, 1, true)
    }

    fn text_font(&mut self, x: i32, y: i32, text: &str, colour: TextColour, base: usize, spacing: i32, shadow: bool) -> i32 {
        let mut map = [0u8; 256];
        map[1] = colour.index();
        map[2] = if shadow { 1 } else { 0 };
        let mut cx = x;
        for c in text.chars() {
            let id = glyph(c, base);
            self.sprite_recolour(id, cx, y, &map);
            cx += self.sprite_size(id).0 + spacing;
        }
        cx
    }

    pub fn text_centred(&mut self, r: Rect, y: i32, text: &str, colour: TextColour) {
        let w = self.text_width(text);
        self.text(r.x + (r.w - w) / 2, y, text, colour);
    }

    pub fn text_right(&mut self, right: i32, y: i32, text: &str, colour: TextColour) {
        let w = self.text_width(text);
        self.text(right - w, y, text, colour);
    }

    pub fn text_clipped(&mut self, r: Rect, text: &str, colour: TextColour) {
        let old = self.set_clip(r);
        self.text(r.x, r.y, text, colour);
        self.restore_clip(old);
    }
}

pub fn blend(under: u32, over: u32, alpha: u32) -> u32 {
    let mix = |shift: u32| {
        let u = (under >> shift) & 0xFF;
        let o = (over >> shift) & 0xFF;
        (u * (255 - alpha) + o * alpha) / 255
    };
    (mix(16) << 16) | (mix(8) << 8) | mix(0)
}

pub fn glyph(c: char, base: usize) -> usize {
    let code = c as u32;
    if (32..127).contains(&code) {
        base + (code - 32) as usize
    } else {
        base + ('?' as u32 - 32) as usize
    }
}
