use crate::geom::Pos;
use crate::industry::IndustryKind;
use crate::map::{Occupant, Terrain};
use crate::vehicle::OrderKind;
use crate::world::{Side, World};
use std::fmt::Write;

pub fn map_ascii(w: &World) -> String {
    let mut out = String::new();
    let _ = write!(out, "    ");
    for x in 0..w.map.width {
        let _ = write!(out, "{}", if x % 10 == 0 { ((x / 10) % 10).to_string() } else { " ".into() });
    }
    out.push('\n');
    let _ = write!(out, "    ");
    for x in 0..w.map.width {
        let _ = write!(out, "{}", x % 10);
    }
    out.push('\n');
    for y in 0..w.map.height {
        let _ = write!(out, "{y:>3} ");
        for x in 0..w.map.width {
            let p = Pos::new(x, y);
            let t = w.map.tile(p);
            let c = if w.vehicles.iter().any(|v| v.pos == p) {
                'v'
            } else if t.station.is_some() {
                'S'
            } else {
                match t.occupant {
                    Some(Occupant::Town(_)) => 'T',
                    Some(Occupant::Industry(i)) => match w.industries[i].kind {
                        IndustryKind::CoalMine => 'C',
                        IndustryKind::Farm => 'F',
                        IndustryKind::Factory => 'W',
                        IndustryKind::PowerStation => 'P',
                    },
                    None if t.road => '#',
                    None if t.terrain == Terrain::Water => '~',
                    None => '.',
                }
            };
            out.push(c);
        }
        out.push('\n');
    }
    out.push_str("T town  C colliery  F farm  W works  P power station  S station  # road  ~ water  v vehicle\n");
    out
}

pub fn towns(w: &World) -> String {
    let mut out = String::from("id  name          pos      pop    supplied\n");
    for (i, t) in w.towns.iter().enumerate() {
        let _ = writeln!(out, "T{i:<2} {:<13} {:<8} {:>6.0} {:>5.0}%", t.name, t.pos.to_string(), t.population, t.supply_ratio * 100.0);
    }
    out
}

pub fn industries(w: &World) -> String {
    let mut out = String::from("id  name                       pos      scale  status\n");
    for (i, ind) in w.industries.iter().enumerate() {
        let status = if ind.strike_days > 0 {
            format!("strike ({}d left)", ind.strike_days)
        } else if ind.produced_today {
            "producing".into()
        } else {
            "idle".into()
        };
        let _ = writeln!(out, "I{i:<2} {:<26} {:<8} {:>5.2}  {status}", ind.name, ind.pos.to_string(), ind.scale);
    }
    out
}

pub fn stations(w: &World) -> String {
    let mut out = String::from("id  name          pos      serves\n");
    for (i, s) in w.stations.iter().enumerate() {
        let mut serves: Vec<String> = s.towns.iter().map(|&t| format!("T{t} {}", w.towns[t].name)).collect();
        serves.extend(s.industries.iter().map(|&i| format!("I{i} {}", w.industries[i].name)));
        let _ = writeln!(out, "S{i:<2} {:<13} {:<8} {}", s.name, s.pos.to_string(), serves.join(", "));
    }
    out
}

pub fn vehicles(w: &World) -> String {
    let mut out = String::from("id  name       pos      state       cargo          order                 profit\n");
    for (i, v) in w.vehicles.iter().enumerate() {
        let cargo = match v.cargo {
            Some((g, q)) => format!("{:.0} {}", q, w.goods[g].name),
            None => "empty".into(),
        };
        let order = match v.current_order() {
            Some(o) => match o.kind {
                OrderKind::Load(g) => format!("load {} at S{}", w.goods[g].name, o.station),
                OrderKind::Unload(g) => format!("unload {} at S{}", w.goods[g].name, o.station),
            },
            None => "none".into(),
        };
        let _ = writeln!(
            out,
            "V{i:<2} {:<10} {:<8} {:<11} {:<14} {:<21} {:>8.0}",
            v.name,
            v.pos.to_string(),
            format!("{:?}", v.state),
            cargo,
            order,
            v.profit
        );
    }
    out
}

pub fn prices(w: &World) -> String {
    let mut out = String::from("place                         good    side   price   stock / target\n");
    for r in w.price_table() {
        let side = match r.side {
            Side::Sells => "sells",
            Side::Buys => "buys",
        };
        let _ = writeln!(
            out,
            "{:<29} {:<7} {:<6} {:>6.1}  {:>6.0} / {:<6.0}",
            r.place, w.goods[r.good].name, side, r.price, r.inventory, r.target
        );
    }
    out
}

pub fn finances(w: &World) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}  day {}  {}", w.company.name, w.day, w.date_string());
    let _ = writeln!(out, "cash {:>12.0}", w.company.cash);
    let _ = writeln!(out, "loan {:>12.0}  at {:.1}%", w.company.loan, w.company.interest_rate * 100.0);
    let _ = writeln!(out, "net  {:>12.0}", w.company.net_worth());
    let since = w.day.saturating_sub(360);
    let _ = writeln!(out, "last 360 days:");
    for (cat, amt) in w.company.totals_since(since) {
        let _ = writeln!(out, "  {:<14} {:>12.0}", cat.to_string(), amt);
    }
    out
}

pub fn news(w: &World, since_day: u32) -> String {
    let mut out = String::new();
    for n in w.news.iter().filter(|n| n.day >= since_day) {
        let _ = writeln!(out, "[day {}] {}", n.day, n.text);
    }
    out
}

pub fn series_header(w: &World) -> Vec<String> {
    let mut cols = vec!["day".to_string(), "cash".to_string()];
    for (i, t) in w.towns.iter().enumerate() {
        cols.push(format!("T{i}_{}_pop", t.name.replace(' ', "_")));
    }
    for r in w.price_table() {
        cols.push(format!("{}_{}", r.place.split(' ').next().unwrap_or("?"), w.goods[r.good].name));
    }
    cols
}

pub fn series_row(w: &World) -> Vec<f64> {
    let mut row = vec![w.day as f64, w.company.cash];
    row.extend(w.towns.iter().map(|t| t.population));
    row.extend(w.price_table().iter().map(|r| r.price));
    row
}
