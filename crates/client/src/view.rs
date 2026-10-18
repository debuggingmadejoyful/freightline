use crate::canvas::{Canvas, Rect};
use crate::palette::{Colour, Shade, TextColour};
use freightline_sim::geom::Pos;
use freightline_sim::goods::{COAL, GOODS, GRAIN};
use freightline_sim::industry::IndustryKind;
use freightline_sim::map::{Occupant, Terrain};
use freightline_sim::station::CATCHMENT;
use freightline_sim::World;

pub const OVERLAY_ALPHA: u32 = 120;

pub const TILE_W: i32 = 64;
pub const TILE_H: i32 = 32;
const SPR_GRASS: usize = 3981;
const SPR_ROUGH: [usize; 5] = [4000, 4019, 4020, 4021, 4022];
const SPR_ROCKS: usize = 4023;
const SPR_WATER: usize = 4061;
const SPR_SELECT: usize = 752;
const SPR_TRUCK_STOP_GROUND: usize = 2708;
const SPR_TRUCK_STOP_BUILD_A: usize = 2712;
const SPR_TRUCK_STOP_BUILD_B: usize = 2716;
const SPR_TRUCK_STOP_BUILD_C: usize = 2720;
const ROAD_SPRITES: [usize; 16] = [1333, 0x546, 0x545, 0x53B, 0x544, 0x534, 0x53E, 0x539, 0x543, 0x53C, 0x535, 0x538, 0x53D, 0x537, 0x53A, 0x536];
const HOUSES_SMALL: [(usize, usize); 16] = [
    (1447, 1446),
    (1505, 1506),
    (1491, 1492),
    (1493, 1494),
    (1487, 1488),
    (1489, 1490),
    (1495, 1496),
    (1499, 1500),
    (1511, 1512),
    (1517, 1518),
    (1522, 1523),
    (1528, 1529),
    (1536, 1537),
    (1538, 1539),
    (1566, 1567),
    (1568, 1569),
];
const HOUSES_LARGE: [(usize, usize); 9] = [
    (1429, 1428),
    (1433, 1432),
    (1420, 1460),
    (1420, 1466),
    (1420, 1469),
    (1420, 1478),
    (1534, 1535),
    (1544, 1545),
    (1552, 1553),
];
const CHURCH: (usize, usize) = (1437, 1436);
const OFFICE: (usize, usize) = (1424, 1423);
pub const COMPANY_COLOUR: Colour = Colour::DarkBlue;

pub struct View {
    pub scroll_x: i32,
    pub scroll_y: i32,
    pub zoom: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Nothing,
    Town(usize),
    Industry(usize),
    Station(usize),
    Vehicle(usize),
}

struct Item {
    key: i32,
    sprite: usize,
    x: i32,
    y: i32,
    recolour: Option<usize>,
}

pub fn tile_origin(p: Pos) -> (i32, i32) {
    ((p.y - p.x) * (TILE_W / 2), (p.x + p.y) * (TILE_H / 2))
}

pub fn world_point(fx: f64, fy: f64) -> (i32, i32) {
    (((fy - fx) * (TILE_W / 2) as f64).round() as i32, ((fx + fy) * (TILE_H / 2) as f64).round() as i32)
}

pub fn direction(from: Pos, to: Pos) -> u8 {
    match (to.x - from.x, to.y - from.y) {
        (1, _) => 5,
        (-1, _) => 1,
        (_, 1) => 3,
        (_, -1) => 7,
        _ => 5,
    }
}

impl View {
    pub fn new() -> View {
        View { scroll_x: 0, scroll_y: 0, zoom: 0 }
    }

    pub fn centre_on(&mut self, p: Pos, viewport: Rect) {
        let (wx, wy) = tile_origin(p);
        self.scroll_x = wx - ((viewport.w / 2) << self.zoom);
        self.scroll_y = wy + TILE_H / 2 - ((viewport.h / 2) << self.zoom);
    }

    pub fn to_screen(&self, wx: i32, wy: i32, viewport: Rect) -> (i32, i32) {
        (viewport.x + ((wx - self.scroll_x) >> self.zoom), viewport.y + ((wy - self.scroll_y) >> self.zoom))
    }

    pub fn tile_at(&self, sx: i32, sy: i32, viewport: Rect, world: &World) -> Option<Pos> {
        let wx = ((sx - viewport.x) << self.zoom) + self.scroll_x;
        let wy = ((sy - viewport.y) << self.zoom) + self.scroll_y;
        let fx = wy as f64 / TILE_H as f64 - wx as f64 / TILE_W as f64;
        let fy = wy as f64 / TILE_H as f64 + wx as f64 / TILE_W as f64;
        let p = Pos::new(fx.floor() as i32, fy.floor() as i32);
        if world.map.in_bounds(p) {
            Some(p)
        } else {
            None
        }
    }

    pub fn zoom_at(&mut self, delta: i8, sx: i32, sy: i32, viewport: Rect) {
        let new = (self.zoom as i8 + delta).clamp(0, 2) as u8;
        if new == self.zoom {
            return;
        }
        let wx = ((sx - viewport.x) << self.zoom) + self.scroll_x;
        let wy = ((sy - viewport.y) << self.zoom) + self.scroll_y;
        self.zoom = new;
        self.scroll_x = wx - ((sx - viewport.x) << self.zoom);
        self.scroll_y = wy - ((sy - viewport.y) << self.zoom);
    }

    pub fn pick(&self, sx: i32, sy: i32, viewport: Rect, world: &World, frac: f64) -> Pick {
        for (vid, v) in world.live_vehicles().collect::<Vec<_>>().into_iter().rev() {
            let (fx, fy, _) = vehicle_position(v, frac);
            let (wx, wy) = world_point(fx + 0.5, fy + 0.5);
            let (x, y) = self.to_screen(wx, wy, viewport);
            if Rect::new(x - (16 >> self.zoom), y - (20 >> self.zoom), 32 >> self.zoom, 28 >> self.zoom).contains(sx, sy) {
                return Pick::Vehicle(vid);
            }
        }
        let Some(p) = self.tile_at(sx, sy, viewport, world) else { return Pick::Nothing };
        let tile = world.map.tile(p);
        if let Some(s) = tile.station {
            return Pick::Station(s);
        }
        match tile.occupant {
            Some(Occupant::Town(t)) => Pick::Town(t),
            Some(Occupant::Industry(i)) => Pick::Industry(i),
            None => match house_town(world, p) {
                Some(tid) => Pick::Town(tid),
                None => Pick::Nothing,
            },
        }
    }

    pub fn draw(&self, c: &mut Canvas, viewport: Rect, world: &World, frac: f64, highlight: &[Pos], highlight_bad: bool, overlay: Option<usize>) {
        let old = c.set_clip(viewport);
        c.fill_rect(viewport, 0);
        let z = self.zoom;
        let map = &world.map;
        let prices = overlay.map(|g| overlay_prices(world, g));
        let mut items: Vec<Item> = Vec::new();
        for y in 0..map.height {
            for x in 0..map.width {
                let p = Pos::new(x, y);
                let (wx, wy) = tile_origin(p);
                let (sx, sy) = self.to_screen(wx, wy, viewport);
                if sx + (32 >> z) < viewport.x || sx - (32 >> z) > viewport.right() || sy + (TILE_H >> z) < viewport.y || sy - (120 >> z) > viewport.bottom() {
                    continue;
                }
                let tile = map.tile(p);
                let ground = if tile.terrain == Terrain::Water {
                    SPR_WATER
                } else if let Some(s) = tile.station {
                    SPR_TRUCK_STOP_GROUND + station_facing(world, s) as usize
                } else if tile.road {
                    ROAD_SPRITES[road_bits(world, p)]
                } else {
                    match tile.occupant {
                        Some(Occupant::Industry(i)) => industry_ground(world.industries[i].kind),
                        Some(Occupant::Town(t)) => town_centre(world, t).0,
                        None => house_at(world, p).map_or_else(|| grass_variant(p), |h| h.0),
                    }
                };
                c.sprite_ex(ground, sx, sy, None, z);
                if let (Some(prices), Some(g)) = (&prices, overlay) {
                    if let Some(ratio) = prices[(y * map.width + x) as usize] {
                        let _ = g;
                        c.diamond_blend(sx, sy, z, price_colour(ratio), OVERLAY_ALPHA);
                    }
                }
                let key = (x + y) * 2;
                if let Some(s) = tile.station {
                    let f = station_facing(world, s) as usize;
                    for base in [SPR_TRUCK_STOP_BUILD_A, SPR_TRUCK_STOP_BUILD_B, SPR_TRUCK_STOP_BUILD_C] {
                        items.push(Item { key, sprite: base + f, x: sx, y: sy, recolour: Some(COMPANY_COLOUR as usize) });
                    }
                    continue;
                }
                match tile.occupant {
                    Some(Occupant::Industry(i)) => {
                        let (sprite, recolour) = industry_building(world.industries[i].kind);
                        items.push(Item { key, sprite, x: sx, y: sy, recolour });
                    }
                    Some(Occupant::Town(t)) => {
                        items.push(Item { key, sprite: town_centre(world, t).1, x: sx, y: sy, recolour: None });
                    }
                    None => {
                        if tile.road || tile.terrain == Terrain::Water {
                            continue;
                        }
                        if let Some(h) = house_at(world, p) {
                            items.push(Item { key, sprite: h.1, x: sx, y: sy, recolour: None });
                        }
                    }
                }
            }
        }
        for (_, v) in world.live_vehicles() {
            let (fx, fy, dir) = vehicle_position(v, frac);
            let (wx, wy) = world_point(fx + 0.5, fy + 0.5);
            let (sx, sy) = self.to_screen(wx, wy, viewport);
            let good = v.cargo.map(|(g, _)| g).or_else(|| v.current_order().map(|o| match o.kind {
                freightline_sim::vehicle::OrderKind::Load(g) | freightline_sim::vehicle::OrderKind::Unload(g) => g,
            }));
            let loaded = v.cargo.map_or(false, |(_, q)| q > 0.0);
            let base = match good {
                Some(g) if g == GRAIN => 3340 + if loaded { 48 } else { 0 },
                Some(g) if g == GOODS => 3324,
                Some(g) if g == COAL => 3292 + if loaded { 88 } else { 0 },
                _ => 3292,
            };
            let key = ((fx + fy) * 2.0).floor() as i32 + 1;
            items.push(Item { key, sprite: base + dir as usize, x: sx, y: sy, recolour: Some(COMPANY_COLOUR as usize) });
        }
        items.sort_by_key(|i| (i.key, i.y));
        for it in &items {
            match it.recolour {
                Some(col) => {
                    let map = c.palette.company[col];
                    c.sprite_ex(it.sprite, it.x, it.y, Some(&map), z);
                }
                None => c.sprite_ex(it.sprite, it.x, it.y, None, z),
            }
        }
        for p in highlight {
            let (wx, wy) = tile_origin(*p);
            let (sx, sy) = self.to_screen(wx, wy, viewport);
            if highlight_bad {
                c.sprite_tinted(SPR_SELECT, sx, sy, 180);
            } else {
                c.sprite_ex(SPR_SELECT, sx, sy, None, z);
            }
        }
        if z < 2 {
            self.draw_labels(c, viewport, world);
            if let Some(g) = overlay {
                self.draw_price_labels(c, viewport, world, g);
            }
        }
        c.restore_clip(old);
    }

    fn draw_price_labels(&self, c: &mut Canvas, viewport: Rect, world: &World, g: usize) {
        let good = &world.goods[g];
        let mut labels: Vec<(Pos, i32, String, f64)> = Vec::new();
        for t in &world.towns {
            if let Some(m) = &t.markets[g] {
                labels.push((t.pos, 0, format!("buys {:.0}", m.price(good)), m.price(good) / good.base_price));
            }
        }
        for i in &world.industries {
            if let Some(m) = &i.markets[g] {
                let verb = if i.sells(g) { "sells" } else { "buys" };
                labels.push((i.pos, -(36 >> self.zoom) - 12, format!("{verb} {:.0}", m.price(good)), m.price(good) / good.base_price));
            }
        }
        for (pos, dy, text, ratio) in labels {
            let (wx, wy) = tile_origin(pos);
            let (sx, sy) = self.to_screen(wx, wy + TILE_H / 2, viewport);
            let w = c.text_width(&text);
            let r = Rect::new(sx - w / 2 - 2, sy + dy, w + 4, 12);
            c.fill_rect_rgb(r, 0x101010);
            c.fill_rect_rgb(r.shrink(1), price_colour(ratio));
            c.text_no_shadow(r.x + 2, r.y + 1, &text, TextColour::Black);
        }
    }

    fn draw_labels(&self, c: &mut Canvas, viewport: Rect, world: &World) {
        for t in &world.towns {
            let (wx, wy) = tile_origin(t.pos);
            let (sx, sy) = self.to_screen(wx, wy + TILE_H / 2, viewport);
            let text = format!("{} ({})", t.name, t.population.round() as i64);
            let w = c.text_width(&text);
            let r = Rect::new(sx - w / 2 - 2, sy - (36 >> self.zoom) - 12, w + 4, 12);
            c.darken_rect(r);
            c.text(r.x + 2, r.y + 1, &text, TextColour::White);
        }
        let colour = c.palette.gradient(COMPANY_COLOUR, Shade::Normal);
        let border = c.palette.gradient(COMPANY_COLOUR, Shade::Darkest);
        for s in &world.stations {
            let (wx, wy) = tile_origin(s.pos);
            let (sx, sy) = self.to_screen(wx, wy + TILE_H / 2, viewport);
            let w = c.text_width(&s.name);
            let r = Rect::new(sx - w / 2 - 3, sy - (22 >> self.zoom) - 13, w + 6, 12);
            c.fill_rect(r, border);
            c.fill_rect(r.shrink(1), colour);
            c.text_no_shadow(r.x + 3, r.y + 1, &s.name, TextColour::White);
        }
    }
}

pub fn overlay_prices(world: &World, g: usize) -> Vec<Option<f64>> {
    let map = &world.map;
    let mut out = vec![None; (map.width * map.height) as usize];
    let good = &world.goods[g];
    let places = world
        .towns
        .iter()
        .filter_map(|t| t.markets[g].as_ref().map(|m| (t.pos, m)))
        .chain(world.industries.iter().filter_map(|i| i.markets[g].as_ref().map(|m| (i.pos, m))));
    for (pos, m) in places {
        let ratio = m.price(good) / good.base_price;
        for dy in -CATCHMENT..=CATCHMENT {
            for dx in -CATCHMENT..=CATCHMENT {
                let p = Pos::new(pos.x + dx, pos.y + dy);
                if !map.in_bounds(p) {
                    continue;
                }
                let slot = &mut out[(p.y * map.width + p.x) as usize];
                *slot = Some(slot.map_or(ratio, |r: f64| r.max(ratio)));
            }
        }
    }
    out
}

pub fn price_colour(ratio: f64) -> u32 {
    let t = (ratio.max(0.01).ln() / 4f64.ln()).clamp(-1.0, 1.0);
    let (a, b, f) = if t < 0.0 { ((20u32, 80u32, 255u32), (250u32, 230u32, 60u32), t + 1.0) } else { ((250, 230, 60), (255, 30, 30), t) };
    let mix = |x: u32, y: u32| ((x as f64 + (y as f64 - x as f64) * f).round() as u32).min(255);
    (mix(a.0, b.0) << 16) | (mix(a.1, b.1) << 8) | mix(a.2, b.2)
}

pub fn vehicle_position(v: &freightline_sim::vehicle::Vehicle, frac: f64) -> (f64, f64, u8) {
    let trail = &v.trail;
    if trail.len() < 2 {
        let dir = v.path.get(v.path_idx + 1).map_or_else(|| v.path.get(v.path_idx.wrapping_sub(1)).map_or(5, |prev| direction(*prev, v.pos)), |next| direction(v.pos, *next));
        return (v.pos.x as f64, v.pos.y as f64, dir);
    }
    let segs = (trail.len() - 1) as f64;
    let t = (frac.clamp(0.0, 0.9999)) * segs;
    let i = t.floor() as usize;
    let f = t - i as f64;
    let a = trail[i];
    let b = trail[i + 1];
    let fx = a.x as f64 + (b.x - a.x) as f64 * f;
    let fy = a.y as f64 + (b.y - a.y) as f64 * f;
    (fx, fy, direction(a, b))
}

fn hash(p: Pos, salt: u32) -> u32 {
    let mut h = (p.x as u32).wrapping_mul(0x9E37_79B9) ^ (p.y as u32).wrapping_mul(0x85EB_CA6B) ^ salt.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h
}

fn grass_variant(p: Pos) -> usize {
    let h = hash(p, 1) % 100;
    if h < 90 {
        SPR_GRASS
    } else if h < 97 {
        SPR_ROUGH[(h - 90) as usize % SPR_ROUGH.len()]
    } else {
        SPR_ROCKS
    }
}

pub fn road_bits(world: &World, p: Pos) -> usize {
    let road = |q: Pos| world.map.get(q).map_or(false, |t| t.road);
    let mut bits = 0;
    if road(Pos::new(p.x, p.y - 1)) {
        bits |= 1;
    }
    if road(Pos::new(p.x + 1, p.y)) {
        bits |= 2;
    }
    if road(Pos::new(p.x, p.y + 1)) {
        bits |= 4;
    }
    if road(Pos::new(p.x - 1, p.y)) {
        bits |= 8;
    }
    bits
}

fn station_facing(world: &World, s: usize) -> u8 {
    let p = world.stations[s].pos;
    let road = |q: Pos| world.map.get(q).map_or(false, |t| t.road);
    if road(Pos::new(p.x - 1, p.y)) {
        0
    } else if road(Pos::new(p.x, p.y + 1)) {
        1
    } else if road(Pos::new(p.x + 1, p.y)) {
        2
    } else {
        3
    }
}

fn industry_ground(kind: IndustryKind) -> usize {
    match kind {
        IndustryKind::CoalMine => 2022,
        IndustryKind::Farm => 2106,
        IndustryKind::Factory => SPR_GRASS,
        IndustryKind::PowerStation => SPR_GRASS,
    }
}

fn industry_building(kind: IndustryKind) -> (usize, Option<usize>) {
    match kind {
        IndustryKind::CoalMine => (2013, None),
        IndustryKind::Farm => (2108, Some(Colour::Brown as usize)),
        IndustryKind::Factory => (2030, None),
        IndustryKind::PowerStation => (2047, None),
    }
}

fn town_centre(world: &World, tid: usize) -> (usize, usize) {
    if world.towns[tid].population > 2000.0 {
        OFFICE
    } else {
        CHURCH
    }
}

pub fn house_town(world: &World, p: Pos) -> Option<usize> {
    let tile = world.map.tile(p);
    if !tile.is_buildable() || tile.road || tile.station.is_some() {
        return None;
    }
    let (tid, t) = world.towns.iter().enumerate().filter(|(_, t)| t.pos.chebyshev(p) <= 2).min_by_key(|(_, t)| t.pos.manhattan(p))?;
    let d = t.pos.chebyshev(p);
    let ring_fill = if d == 1 { (t.population / 2500.0).min(1.0) } else { ((t.population - 1500.0) / 2500.0).clamp(0.0, 1.0) };
    let h = hash(p, 7 + tid as u32);
    if (h % 100) as f64 >= ring_fill * 100.0 + 35.0 {
        return None;
    }
    Some(tid)
}

pub fn house_at(world: &World, p: Pos) -> Option<(usize, usize)> {
    let tid = house_town(world, p)?;
    let t = &world.towns[tid];
    let h = hash(p, 7 + tid as u32);
    let large = t.population > 2200.0 && t.pos.chebyshev(p) == 1 && h % 3 == 0;
    Some(if large { HOUSES_LARGE[(h / 7) as usize % HOUSES_LARGE.len()] } else { HOUSES_SMALL[(h / 7) as usize % HOUSES_SMALL.len()] })
}
