use freightline_sim::goods::GoodId;
use freightline_sim::station::StationId;
use freightline_sim::world::{DAYS_PER_YEAR, MIN_MARGIN};
use freightline_sim::World;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Estimate {
    pub good: GoodId,
    pub from: StationId,
    pub to: StationId,
    pub ask: f64,
    pub bid: f64,
    pub qty: f64,
    pub days: u32,
    pub per_trip: f64,
    pub per_year: f64,
}

pub fn estimate(world: &World, from: StationId, to: StationId, good: GoodId, leg_tiles: usize, capacity: f64, speed: f64, running_cost: f64) -> Option<Estimate> {
    let g = &world.goods[good];
    let ask_market = world.best_ask_market(from, good)?;
    let bid_market = world.best_bid_market(to, good)?;
    let ask = ask_market.price(g);
    let bid = bid_market.price(g);
    let limit = bid * (1.0 - MIN_MARGIN);
    let mut buy_side = ask_market.clone();
    let bought = buy_side.take(g, capacity, limit);
    let mut sell_side = bid_market.clone();
    let sold = sell_side.put(g, bought.qty);
    let leg_days = ((leg_tiles.max(1) as f64) / speed).ceil().max(1.0) as u32;
    let days = 2 * leg_days;
    let per_trip = sold.value - bought.value - running_cost * days as f64;
    let per_year = per_trip * DAYS_PER_YEAR as f64 / days as f64;
    Some(Estimate { good, from, to, ask, bid, qty: bought.qty, days, per_trip, per_year })
}

pub fn best_between(world: &World, a: StationId, b: StationId, leg_tiles: usize, capacity: f64, speed: f64, running_cost: f64) -> Option<Estimate> {
    let mut best: Option<Estimate> = None;
    for good in 0..world.goods.len() {
        for (from, to) in [(a, b), (b, a)] {
            if let Some(e) = estimate(world, from, to, good, leg_tiles, capacity, speed, running_cost) {
                if best.map_or(true, |b| e.per_year > b.per_year) {
                    best = Some(e);
                }
            }
        }
    }
    best
}

pub fn describe(world: &World, e: &Estimate, with_stations: bool) -> String {
    let sign = |v: f64| if v >= 0.0 { format!("+{}", crate::ui::money(v)) } else { crate::ui::money(v) };
    let head = if with_stations {
        format!("{} {} > {}", world.goods[e.good].name, world.stations[e.from].name, world.stations[e.to].name)
    } else {
        world.goods[e.good].name.clone()
    };
    if e.qty <= 1e-9 {
        return format!("{head}: no margin today (asks {:.1}, bids {:.1}, needs under {:.1})", e.ask, e.bid, e.bid * (1.0 - MIN_MARGIN));
    }
    format!("{head}: {}/trip, {}/yr ({} days, buys {:.1} sells {:.1})", sign(e.per_trip), sign(e.per_year), e.days, e.ask, e.bid)
}
