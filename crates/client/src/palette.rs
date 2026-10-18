use crate::grf::SpriteSet;
use crate::palette_data::{DARK_WATER, DOS, FIZZY_DRINK, GLITTER_WATER, LIGHTHOUSE, OIL_REFINERY, TEXT_COLOURS};

pub const RECOLOUR_START: usize = 775;
pub const ANIM_START: usize = 227;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    DarkBlue,
    PaleGreen,
    Pink,
    Yellow,
    Red,
    LightBlue,
    Green,
    DarkGreen,
    Blue,
    Cream,
    Mauve,
    Purple,
    Orange,
    Brown,
    Grey,
    White,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Darkest,
    Darker,
    Dark,
    Normal,
    Light,
    Lighter,
    Lightest,
    White,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextColour {
    Blue,
    Silver,
    Gold,
    Red,
    Purple,
    LightBrown,
    Orange,
    Green,
    Yellow,
    DarkGreen,
    Cream,
    Brown,
    White,
    LightBlue,
    Grey,
    DarkBlue,
    Black,
}

impl TextColour {
    pub fn index(self) -> u8 {
        TEXT_COLOURS[self as usize]
    }
}

pub struct Palette {
    pub rgb: [u32; 256],
    pub gradients: [[u8; 8]; 16],
    pub company: [[u8; 256]; 16],
    counter: u32,
}

impl Palette {
    pub fn new(set: &SpriteSet) -> Palette {
        let mut rgb = [0u32; 256];
        for (i, c) in DOS.iter().enumerate() {
            rgb[i] = pack(*c);
        }
        let mut gradients = [[0u8; 8]; 16];
        let mut company = [[0u8; 256]; 16];
        for c in 0..16 {
            if let Some(map) = set.recolours.get(&(RECOLOUR_START + c)) {
                company[c] = *map;
                for s in 0..8 {
                    gradients[c][s] = map[0xC6 + s];
                }
            }
        }
        let mut p = Palette { rgb, gradients, company, counter: 0 };
        p.animate(0);
        p
    }

    pub fn gradient(&self, colour: Colour, shade: Shade) -> u8 {
        self.gradients[colour as usize][shade as usize]
    }

    pub fn animate(&mut self, counter: u32) {
        self.counter = counter;
        let mut pos = ANIM_START;
        let step = |tbl: &[[u8; 3]], phase: usize, pos: &mut usize, rgb: &mut [u32; 256]| {
            let n = tbl.len();
            for i in 0..n {
                rgb[*pos] = pack(tbl[(phase + i) % n]);
                *pos += 1;
            }
        };
        let c = counter as usize;
        step(&FIZZY_DRINK, c / 2 % FIZZY_DRINK.len(), &mut pos, &mut self.rgb);
        step(&OIL_REFINERY, c / 2 % OIL_REFINERY.len(), &mut pos, &mut self.rgb);
        let blink = if counter & 0x40 != 0 { 255 } else { 128 };
        self.rgb[pos] = pack([blink, 0, 0]);
        pos += 1;
        self.rgb[pos] = pack([blink, 0, 0]);
        pos += 1;
        step(&LIGHTHOUSE, c / 4 % LIGHTHOUSE.len(), &mut pos, &mut self.rgb);
        step(&DARK_WATER, c / 4 % DARK_WATER.len(), &mut pos, &mut self.rgb);
        let n = GLITTER_WATER.len();
        let mut j = (c / 2) % n;
        for _ in 0..n / 3 {
            self.rgb[pos] = pack(GLITTER_WATER[j]);
            pos += 1;
            j = (j + 3) % n;
        }
    }
}

fn pack(c: [u8; 3]) -> u32 {
    (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32
}
