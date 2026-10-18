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
