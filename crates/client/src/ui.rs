use crate::canvas::{Canvas, Rect, FONT_HEIGHT};
use crate::palette::{Colour, Shade, TextColour};

pub const CAPTION_H: i32 = 14;
pub const ROW_H: i32 = 12;
pub const BUTTON_H: i32 = 14;
pub const PAD: i32 = 4;
const SPR_CLOSEBOX: usize = 143;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Nothing,
    Close(u32),
    Drag(u32),
    Custom(u32, i32, i32),
}

pub struct Hit {
    pub win: u32,
    pub rect: Rect,
    pub action: Action,
}

pub struct Ui<'c, 'a> {
    pub c: &'c mut Canvas<'a>,
    pub hits: Vec<Hit>,
    pub mouse: (i32, i32),
    pub win: u32,
}

impl<'c, 'a> Ui<'c, 'a> {
    pub fn hit(&mut self, rect: Rect, action: Action) {
        self.hits.push(Hit { win: self.win, rect, action });
    }

    pub fn hovered(&self, r: Rect) -> bool {
        r.contains(self.mouse.0, self.mouse.1)
    }

    pub fn panel(&mut self, r: Rect, colour: Colour) {
        self.c.frame(r, colour, false, false, false);
    }

    pub fn window_frame(&mut self, id: u32, r: Rect, colour: Colour, title: &str) -> Rect {
        self.c.frame(r, colour, false, false, false);
        let cap = Rect::new(r.x, r.y, r.w, CAPTION_H);
        self.c.frame(cap, colour, false, false, true);
        self.c.frame(cap.shrink(1), colour, true, true, false);
        let close = Rect::new(r.x, r.y, 11, CAPTION_H);
        self.c.frame(close, colour, false, false, false);
        let (cw, ch) = self.c.sprite_size(SPR_CLOSEBOX);
        if cw > 0 {
            self.c.sprite(SPR_CLOSEBOX, close.x + (close.w - cw) / 2, close.y + (close.h - ch) / 2);
        } else {
            self.c.text_centred(close, close.y + 2, "x", TextColour::Black);
        }
        let title_rect = Rect::new(close.right(), r.y, r.w - close.w, CAPTION_H);
        self.c.text_centred(title_rect, r.y + 2, title, TextColour::White);
        self.hit(title_rect, Action::Drag(id));
        self.hit(close, Action::Close(id));
        Rect::new(r.x + 1, r.y + CAPTION_H, r.w - 2, r.h - CAPTION_H - 1)
    }

    pub fn button(&mut self, r: Rect, label: &str, colour: Colour, pressed: bool, action: Action) {
        self.c.frame(r, colour, pressed, false, false);
        let dy = if pressed { 1 } else { 0 };
        let w = self.c.text_width(label);
        self.c.text(r.x + (r.w - w) / 2 + dy, r.y + (r.h - FONT_HEIGHT) / 2 + dy, label, TextColour::Black);
        if action != Action::Nothing {
            self.hit(r, action);
        }
    }

    pub fn icon_button(&mut self, r: Rect, sprite: usize, colour: Colour, pressed: bool, action: Action) {
        self.c.frame(r, colour, pressed, false, false);
        let (w, h) = self.c.sprite_size(sprite);
        let dy = if pressed { 1 } else { 0 };
        self.c.sprite(sprite, r.x + (r.w - w) / 2 + dy, r.y + (r.h - h) / 2 + dy);
        if action != Action::Nothing {
            self.hit(r, action);
        }
    }

    pub fn inset(&mut self, r: Rect, colour: Colour) {
        self.c.frame(r, colour, true, true, false);
    }

    pub fn label(&mut self, x: i32, y: i32, text: &str) -> i32 {
        self.c.text(x, y, text, TextColour::Black)
    }

    pub fn label_colour(&mut self, x: i32, y: i32, text: &str, colour: TextColour) -> i32 {
        self.c.text(x, y, text, colour)
    }

    pub fn row_highlight(&mut self, r: Rect, colour: Colour) {
        let shade = self.c.palette.gradient(colour, Shade::Lighter);
        self.c.fill_rect(r, shade);
    }

    pub fn list<F: FnMut(&mut Ui<'c, 'a>, usize, Rect)>(&mut self, r: Rect, colour: Colour, count: usize, scroll: i32, mut draw_row: F) -> i32 {
        self.inset(r, colour);
        let inner = r.shrink(1);
        let old = self.c.set_clip(inner);
        let visible = (inner.h / ROW_H).max(1) as usize;
        let max_scroll = count.saturating_sub(visible) as i32;
        let scroll = scroll.clamp(0, max_scroll);
        for i in scroll as usize..(scroll as usize + visible).min(count) {
            let row = Rect::new(inner.x, inner.y + (i as i32 - scroll) * ROW_H, inner.w, ROW_H);
            draw_row(self, i, row);
        }
        self.c.restore_clip(old);
        if max_scroll > 0 {
            let bar = Rect::new(inner.right() - 3, inner.y, 3, inner.h);
            let dark = self.c.palette.gradient(colour, Shade::Darker);
            let light = self.c.palette.gradient(colour, Shade::Lightest);
            self.c.fill_rect(bar, dark);
            let thumb_h = (inner.h * visible as i32 / count as i32).max(6);
            let thumb_y = inner.y + (inner.h - thumb_h) * scroll / max_scroll;
            self.c.fill_rect(Rect::new(bar.x, thumb_y, 3, thumb_h), light);
        }
        max_scroll
    }
}

pub const CHART_H: i32 = 56;
pub const SERIES_COLOURS: [u32; 8] = [0xFFD040, 0x40C0FF, 0xFF6060, 0x60E060, 0xFF90FF, 0xFFA040, 0x80FFFF, 0xC0C0C0];

pub struct Series<'s> {
    pub data: &'s [f32],
    pub colour: u32,
}

impl<'c, 'a> Ui<'c, 'a> {
    pub fn chart(&mut self, r: Rect, colour: Colour, series: &[Series], base: f64, samples: usize) {
        self.inset(r, colour);
        let inner = r.shrink(1);
        self.c.fill_rect_rgb(inner, 0x1C2028);
        let samples = samples.max(2);
        let mut lo = base;
        let mut hi = base;
        for s in series {
            let n = s.data.len().min(samples);
            for &v in &s.data[s.data.len() - n..] {
                lo = lo.min(v as f64);
                hi = hi.max(v as f64);
            }
        }
        let pad = ((hi - lo) * 0.08).max(base * 0.05);
        lo -= pad;
        hi += pad;
        let plot = Rect::new(inner.x + 26, inner.y + 2, inner.w - 28, inner.h - 4);
        let y_of = |v: f64| plot.bottom() - 1 - (((v - lo) / (hi - lo)) * (plot.h - 1) as f64).round() as i32;
        let x_of = |i: usize| plot.x + (i as i32 * (plot.w - 1)) / (samples as i32 - 1);
        let by = y_of(base);
        let mut x = plot.x;
        while x < plot.right() {
            self.c.fill_rect_rgb(Rect::new(x, by, 2, 1), 0x606870);
            x += 4;
        }
        for s in series {
            let n = s.data.len().min(samples);
            let data = &s.data[s.data.len() - n..];
            let offset = samples - n;
            let mut prev: Option<(i32, i32)> = None;
            for (i, &v) in data.iter().enumerate() {
                let p = (x_of(offset + i), y_of(v as f64));
                if let Some(q) = prev {
                    self.c.line(q.0, q.1, p.0, p.1, s.colour);
                }
                prev = Some(p);
            }
        }
        self.c.small_text(inner.x + 2, plot.y - 1, &format!("{:.0}", hi), TextColour::White);
        self.c.small_text(inner.x + 2, plot.bottom() - 8, &format!("{:.0}", lo), TextColour::White);
    }
}

pub fn money(v: f64) -> String {
    let neg = v < 0.0;
    let n = v.abs().round() as i64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}
