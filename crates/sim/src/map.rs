use crate::geom::Pos;
use crate::industry::IndustryId;
use crate::station::StationId;
use crate::town::TownId;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

pub const ROAD_COST: f64 = 80.0;
pub const ROAD_CLEAR_COST: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Terrain {
    Grass,
    Water,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Occupant {
    Town(TownId),
    Industry(IndustryId),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tile {
    pub terrain: Terrain,
    pub road: bool,
    pub station: Option<StationId>,
    pub occupant: Option<Occupant>,
}

impl Tile {
    pub fn is_buildable(&self) -> bool {
        self.terrain == Terrain::Grass && self.occupant.is_none()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub width: i32,
    pub height: i32,
    tiles: Vec<Tile>,
}

impl Map {
    pub fn new(width: i32, height: i32) -> Self {
        let blank = Tile { terrain: Terrain::Grass, road: false, station: None, occupant: None };
        Map { width, height, tiles: vec![blank; (width * height) as usize] }
    }

    pub fn in_bounds(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.width && p.y < self.height
    }

    fn idx(&self, p: Pos) -> usize {
        (p.y * self.width + p.x) as usize
    }

    pub fn get(&self, p: Pos) -> Option<&Tile> {
        if self.in_bounds(p) {
            Some(&self.tiles[self.idx(p)])
        } else {
            None
        }
    }

    pub fn get_mut(&mut self, p: Pos) -> Option<&mut Tile> {
        if self.in_bounds(p) {
            let i = self.idx(p);
            Some(&mut self.tiles[i])
        } else {
            None
        }
    }

    pub fn tile(&self, p: Pos) -> &Tile {
        &self.tiles[self.idx(p)]
    }

    pub fn is_buildable(&self, p: Pos) -> bool {
        self.get(p).map_or(false, Tile::is_buildable)
    }

    pub fn route<F: Fn(&Tile) -> bool>(&self, from: Pos, to: Pos, passable: F) -> Option<Vec<Pos>> {
        if !self.in_bounds(from) || !self.in_bounds(to) || !passable(self.tile(to)) {
            return None;
        }
        let mut open = BinaryHeap::new();
        let mut best: BTreeMap<Pos, i32> = BTreeMap::new();
        let mut came: BTreeMap<Pos, Pos> = BTreeMap::new();
        open.push(Reverse((from.manhattan(to), 0, from)));
        best.insert(from, 0);
        while let Some(Reverse((_, g, p))) = open.pop() {
            if p == to {
                let mut path = vec![to];
                let mut cur = to;
                while let Some(&prev) = came.get(&cur) {
                    path.push(prev);
                    cur = prev;
                }
                path.reverse();
                return Some(path);
            }
            if g > best[&p] {
                continue;
            }
            for n in p.neighbours() {
                let Some(tile) = self.get(n) else { continue };
                if !passable(tile) {
                    continue;
                }
                let ng = g + 1;
                if best.get(&n).map_or(true, |&b| ng < b) {
                    best.insert(n, ng);
                    came.insert(n, p);
                    open.push(Reverse((ng + n.manhattan(to), ng, n)));
                }
            }
        }
        None
    }

    pub fn road_route(&self, from: Pos, to: Pos) -> Option<Vec<Pos>> {
        self.route(from, to, |t| t.road)
    }

    pub fn plan_road(&self, from: Pos, to: Pos) -> Option<Vec<Pos>> {
        self.route(from, to, |t| t.road || t.is_buildable())
    }

    pub fn rect_tiles(&self, a: Pos, b: Pos) -> Vec<Pos> {
        let mut out = Vec::new();
        for y in a.y.min(b.y)..=a.y.max(b.y) {
            for x in a.x.min(b.x)..=a.x.max(b.x) {
                let p = Pos::new(x, y);
                if self.in_bounds(p) {
                    out.push(p);
                }
            }
        }
        out
    }

    pub fn nearest_buildable(&self, origin: Pos, max_radius: i32) -> Option<Pos> {
        for r in 1..=max_radius {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let p = Pos::new(origin.x + dx, origin.y + dy);
                    if self.get(p).map_or(false, |t| t.is_buildable() && t.station.is_none()) {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
}
