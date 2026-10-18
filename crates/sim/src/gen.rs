use crate::company::Company;
use crate::geom::Pos;
use crate::goods::default_goods;
use crate::industry::{Industry, IndustryKind};
use crate::map::{Map, Occupant, Terrain};
use crate::names::TOWNS;
use crate::town::Town;
use crate::world::World;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

pub fn generate(seed: u64, width: i32, height: i32, n_towns: usize) -> World {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let goods = default_goods();
    let mut map = Map::new(width, height);
    carve_lakes(&mut map, &mut rng);

    let mut names: Vec<&str> = TOWNS.to_vec();
    let mut towns = Vec::new();
    let mut attempts = 0;
    while towns.len() < n_towns && attempts < 2000 {
        attempts += 1;
        let p = Pos::new(rng.gen_range(4..width - 4), rng.gen_range(4..height - 4));
        if !map.is_buildable(p) {
            continue;
        }
        if towns.iter().any(|t: &Town| t.pos.manhattan(p) < 10) {
            continue;
        }
        let idx = rng.gen_range(0..names.len());
        let name = names.swap_remove(idx).to_string();
        let pop = rng.gen_range(800.0..3000.0_f64).round();
        map.get_mut(p).unwrap().occupant = Some(Occupant::Town(towns.len()));
        towns.push(Town::new(name, p, pop, goods.len()));
    }

    let mut industries: Vec<Industry> = Vec::new();
    let heavy = [IndustryKind::CoalMine, IndustryKind::PowerStation, IndustryKind::Factory];
    let n = towns.len();
    for slot in 0..n * 2 {
        let town = &towns[slot % n];
        let kind = if slot < n { IndustryKind::Farm } else { heavy[(slot - n) % heavy.len()] };
        let mut placed = None;
        for _ in 0..200 {
            let dx = rng.gen_range(-8..=8);
            let dy = rng.gen_range(-8..=8);
            let p = Pos::new(town.pos.x + dx, town.pos.y + dy);
            let dist = p.chebyshev(town.pos);
            if dist < 3 || dist > 8 || !map.is_buildable(p) {
                continue;
            }
            if industries.iter().any(|i| i.pos.chebyshev(p) < 3) || towns.iter().any(|t| t.pos.chebyshev(p) < 3) {
                continue;
            }
            placed = Some(p);
            break;
        }
        let Some(p) = placed else { continue };
        map.get_mut(p).unwrap().occupant = Some(Occupant::Industry(industries.len()));
        let base = format!("{} {}", town.name, kind.label());
        let dupes = industries.iter().filter(|i| i.name.starts_with(&base)).count();
        let name = if dupes == 0 { base } else { format!("{base} No. {}", dupes + 1) };
        industries.push(Industry::new(name, kind, p, goods.len()));
    }

    World {
        seed,
        rng,
        day: 0,
        map,
        goods,
        towns,
        industries,
        stations: Vec::new(),
        vehicles: Vec::new(),
        company: Company::new("Freightline Transport".into()),
        news: Vec::new(),
    }
}

fn carve_lakes(map: &mut Map, rng: &mut ChaCha8Rng) {
    let lakes = ((map.width * map.height) / 500).max(1);
    for _ in 0..lakes {
        let cx = rng.gen_range(0..map.width) as f64;
        let cy = rng.gen_range(0..map.height) as f64;
        let rx = rng.gen_range(2.0..6.0_f64);
        let ry = rng.gen_range(2.0..6.0_f64);
        for y in 0..map.height {
            for x in 0..map.width {
                let dx = (x as f64 - cx) / rx;
                let dy = (y as f64 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    map.get_mut(Pos::new(x, y)).unwrap().terrain = Terrain::Water;
                }
            }
        }
    }
}
