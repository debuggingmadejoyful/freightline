use crate::command::{Command, ExternalEvent};
use crate::company::{Company, LedgerCategory, MAX_LOAN};
use crate::geom::Pos;
use crate::goods::{Good, GoodId};
use crate::industry::{Industry, IndustryId};
use crate::map::{Map, ROAD_CLEAR_COST, ROAD_COST};
use crate::market::{Market, SAMPLE_DAYS};
use crate::station::{Station, StationId, BUILD_COST, CATCHMENT};
use crate::town::{Town, TownId};
use crate::vehicle::{Order, OrderKind, Vehicle, VehicleId, VehicleState, TRUCK_COST};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

pub const DAYS_PER_MONTH: u32 = 30;
pub const DAYS_PER_YEAR: u32 = 360;
pub const START_YEAR: i32 = 1950;
pub const MIN_MARGIN: f64 = 0.2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct News {
    pub day: u32,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Sells,
    Buys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Place {
    Town(TownId),
    Industry(IndustryId),
}

#[derive(Clone, Debug)]
pub struct PriceRow {
    pub place_id: Place,
    pub place: String,
    pub good: GoodId,
    pub side: Side,
    pub price: f64,
    pub inventory: f64,
    pub target: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u64,
    pub rng: ChaCha8Rng,
    pub day: u32,
    pub map: Map,
    pub goods: Vec<Good>,
    pub towns: Vec<Town>,
    pub industries: Vec<Industry>,
    pub stations: Vec<Station>,
    pub vehicles: Vec<Vehicle>,
    pub company: Company,
    pub news: Vec<News>,
}

impl World {
    pub fn date(&self) -> (i32, u32, u32) {
        let year = START_YEAR + (self.day / DAYS_PER_YEAR) as i32;
        let month = (self.day % DAYS_PER_YEAR) / DAYS_PER_MONTH + 1;
        let dom = self.day % DAYS_PER_MONTH + 1;
        (year, month, dom)
    }

    pub fn date_string(&self) -> String {
        let (y, m, d) = self.date();
        format!("{y:04}-{m:02}-{d:02}")
    }

    pub fn good(&self, id: GoodId) -> &Good {
        &self.goods[id]
    }

    fn report(&mut self, text: String) {
        self.news.push(News { day: self.day, text });
    }

    pub fn apply(&mut self, cmd: Command) -> Result<String, String> {
        match cmd {
            Command::BuildRoad { from, to } => self.build_road(from, to),
            Command::BuildStation { pos, name } => self.build_station(pos, name),
            Command::RemoveRoad { from, to } => self.remove_road(from, to),
            Command::BuyTruck { station } => self.buy_truck(station),
            Command::SellTruck { vehicle } => self.sell_truck(vehicle),
            Command::SetOrders { vehicle, orders } => self.set_orders(vehicle, orders),
            Command::Borrow { amount } => {
                if amount <= 0.0 || self.company.loan + amount > MAX_LOAN {
                    return Err(format!("loan limit is {MAX_LOAN:.0}"));
                }
                self.company.loan += amount;
                let day = self.day;
                self.company.book(day, LedgerCategory::Loan, amount);
                Ok(format!("borrowed {amount:.0}, loan now {:.0}", self.company.loan))
            }
            Command::Repay { amount } => {
                let amount = amount.min(self.company.loan);
                if amount <= 0.0 || !self.company.can_afford(amount) {
                    return Err("cannot repay that much".into());
                }
                self.company.loan -= amount;
                let day = self.day;
                self.company.book(day, LedgerCategory::Loan, -amount);
                Ok(format!("repaid {amount:.0}, loan now {:.0}", self.company.loan))
            }
            Command::External(event) => self.external(event),
        }
    }

    fn build_road(&mut self, from: Pos, to: Pos) -> Result<String, String> {
        let path = self.map.plan_road(from, to).ok_or("no buildable route between those tiles")?;
        let new_tiles: Vec<Pos> = path.iter().copied().filter(|&p| !self.map.tile(p).road).collect();
        let cost = new_tiles.len() as f64 * ROAD_COST;
        if !self.company.can_afford(cost) {
            return Err(format!("need {cost:.0}, have {:.0}", self.company.cash));
        }
        for p in &new_tiles {
            self.map.get_mut(*p).unwrap().road = true;
        }
        let day = self.day;
        self.company.book(day, LedgerCategory::Construction, -cost);
        Ok(format!("built {} road tiles ({} long) for {cost:.0}", new_tiles.len(), path.len()))
    }

    fn remove_road(&mut self, from: Pos, to: Pos) -> Result<String, String> {
        let tiles: Vec<Pos> = self
            .map
            .rect_tiles(from, to)
            .into_iter()
            .filter(|&p| {
                let t = self.map.tile(p);
                t.road && t.station.is_none()
            })
            .collect();
        if tiles.is_empty() {
            return Err("no road there".into());
        }
        if let Some((_, v)) = self.live_vehicles().find(|(_, v)| tiles.contains(&v.pos)) {
            return Err(format!("{} is in the way", v.name));
        }
        let cost = tiles.len() as f64 * ROAD_CLEAR_COST;
        if !self.company.can_afford(cost) {
            return Err(format!("need {cost:.0}, have {:.0}", self.company.cash));
        }
        for p in &tiles {
            self.map.get_mut(*p).unwrap().road = false;
        }
        for v in self.vehicles.iter_mut().filter(|v| !v.sold) {
            if v.path[v.path_idx..].iter().any(|p| tiles.contains(p)) {
                v.path.clear();
                v.path_idx = 0;
                v.progress = 0.0;
            }
        }
        let day = self.day;
        self.company.book(day, LedgerCategory::Construction, -cost);
        Ok(format!("removed {} road tiles for {cost:.0}", tiles.len()))
    }

    fn build_station(&mut self, pos: Pos, name: String) -> Result<String, String> {
        let tile = self.map.get(pos).ok_or("off the map")?;
        if tile.station.is_some() {
            return Err("there is already a station there".into());
        }
        if !(tile.is_buildable() || tile.road) {
            return Err("tile is not buildable".into());
        }
        if !self.company.can_afford(BUILD_COST) {
            return Err(format!("need {BUILD_COST:.0}, have {:.0}", self.company.cash));
        }
        let id = self.stations.len();
        let towns: Vec<TownId> =
            (0..self.towns.len()).filter(|&t| self.towns[t].pos.chebyshev(pos) <= CATCHMENT).collect();
        let industries: Vec<IndustryId> =
            (0..self.industries.len()).filter(|&i| self.industries[i].pos.chebyshev(pos) <= CATCHMENT).collect();
        let name = if name.is_empty() { format!("Station {id}") } else { name };
        let summary = format!(
            "S{id} {name} serves {} town(s) and {} industr(y/ies)",
            towns.len(),
            industries.len()
        );
        self.stations.push(Station { name, pos, towns, industries });
        let t = self.map.get_mut(pos).unwrap();
        t.road = true;
        t.station = Some(id);
        let day = self.day;
        self.company.book(day, LedgerCategory::Construction, -BUILD_COST);
        Ok(summary)
    }

    fn buy_truck(&mut self, station: StationId) -> Result<String, String> {
        let pos = self.stations.get(station).ok_or("no such station")?.pos;
        if !self.company.can_afford(TRUCK_COST) {
            return Err(format!("need {TRUCK_COST:.0}, have {:.0}", self.company.cash));
        }
        let id = self.vehicles.len();
        let day = self.day;
        self.vehicles.push(Vehicle::truck(format!("Truck {}", id + 1), pos, day));
        self.company.book(day, LedgerCategory::Vehicles, -TRUCK_COST);
        Ok(format!("bought V{id} at S{station}"))
    }

    fn sell_truck(&mut self, vehicle: VehicleId) -> Result<String, String> {
        let day = self.day;
        let v = self.vehicles.get_mut(vehicle).ok_or("no such vehicle")?;
        if v.sold {
            return Err(format!("{} was already sold", v.name));
        }
        let value = v.value(day);
        let written_off = v.cargo.map(|(g, q)| format!(", {q:.0} {} aboard written off", self.goods[g].name)).unwrap_or_default();
        v.sold = true;
        v.cargo = None;
        v.orders.clear();
        v.order_idx = 0;
        v.path.clear();
        v.path_idx = 0;
        v.trail.clear();
        v.progress = 0.0;
        v.wait_days = 0;
        v.state = VehicleState::Idle;
        v.profit += value;
        let name = v.name.clone();
        self.company.book(day, LedgerCategory::Vehicles, value);
        Ok(format!("sold {name} for {value:.0}{written_off}"))
    }

    pub fn live_vehicles(&self) -> impl Iterator<Item = (VehicleId, &Vehicle)> {
        self.vehicles.iter().enumerate().filter(|(_, v)| !v.sold)
    }

    fn set_orders(&mut self, vehicle: VehicleId, orders: Vec<Order>) -> Result<String, String> {
        for o in &orders {
            if o.station >= self.stations.len() {
                return Err(format!("no station S{}", o.station));
            }
            let good = match o.kind {
                OrderKind::Load(g) | OrderKind::Unload(g) => g,
            };
            if good >= self.goods.len() {
                return Err(format!("no good {good}"));
            }
        }
        let v = self.vehicles.get_mut(vehicle).ok_or("no such vehicle")?;
        v.orders = orders;
        v.order_idx = 0;
        v.path.clear();
        v.path_idx = 0;
        v.progress = 0.0;
        v.state = VehicleState::Idle;
        Ok(format!("V{vehicle} has {} orders", v.orders.len()))
    }

    fn external(&mut self, event: ExternalEvent) -> Result<String, String> {
        match event {
            ExternalEvent::Strike { industry, days, headline } => {
                let ind = self.industries.get_mut(industry).ok_or("no such industry")?;
                ind.strike_days = days;
                let text = if headline.is_empty() {
                    format!("Workers down tools at {} for {days} days", ind.name)
                } else {
                    headline
                };
                self.report(text.clone());
                Ok(text)
            }
            ExternalEvent::DemandShock { good, factor, headline } => {
                if good >= self.goods.len() {
                    return Err("no such good".into());
                }
                for t in &mut self.towns {
                    t.per_capita[good] *= factor;
                }
                let text = if headline.is_empty() {
                    format!("Demand for {} shifts by {:.0}%", self.goods[good].name, (factor - 1.0) * 100.0)
                } else {
                    headline
                };
                self.report(text.clone());
                Ok(text)
            }
            ExternalEvent::Headline { text } => {
                self.report(text.clone());
                Ok(text)
            }
        }
    }

    pub fn tick(&mut self) {
        self.day += 1;
        for t in &mut self.towns {
            t.tick();
        }
        for i in &mut self.industries {
            i.tick();
        }
        if self.day % SAMPLE_DAYS == 0 {
            for t in &mut self.towns {
                for (g, m) in t.markets.iter_mut().enumerate() {
                    if let Some(m) = m {
                        m.sample(&self.goods[g]);
                    }
                }
            }
            for i in &mut self.industries {
                for (g, m) in i.markets.iter_mut().enumerate() {
                    if let Some(m) = m {
                        m.sample(&self.goods[g]);
                    }
                }
            }
        }
        for vid in 0..self.vehicles.len() {
            if !self.vehicles[vid].sold {
                self.step_vehicle(vid);
            }
        }
        let mut running = 0.0;
        for v in self.vehicles.iter_mut().filter(|v| !v.sold) {
            v.profit -= v.running_cost;
            running += v.running_cost;
        }
        let day = self.day;
        if running > 0.0 {
            self.company.book(day, LedgerCategory::Running, -running);
        }
        if self.day % DAYS_PER_MONTH == 0 {
            let interest = self.company.loan * self.company.interest_rate / 12.0;
            if interest > 0.0 {
                self.company.book(day, LedgerCategory::Interest, -interest);
            }
        }
    }

    pub fn run(&mut self, days: u32) {
        for _ in 0..days {
            self.tick();
        }
    }

    fn step_vehicle(&mut self, vid: VehicleId) {
        let start = self.vehicles[vid].pos;
        self.vehicles[vid].trail.clear();
        self.vehicles[vid].trail.push(start);
        let Some(order) = self.vehicles[vid].current_order() else {
            self.vehicles[vid].state = VehicleState::Idle;
            return;
        };
        let target = self.stations[order.station].pos;
        if self.vehicles[vid].path.is_empty() {
            let pos = self.vehicles[vid].pos;
            if pos == target {
                if self.execute_order(vid, order) {
                    self.vehicles[vid].advance_order();
                } else {
                    self.vehicles[vid].state = VehicleState::Waiting;
                }
                return;
            }
            match self.map.road_route(pos, target) {
                Some(path) => {
                    let v = &mut self.vehicles[vid];
                    v.path = path;
                    v.path_idx = 0;
                    v.state = VehicleState::Travelling;
                }
                None => {
                    if self.vehicles[vid].state != VehicleState::NoRoute {
                        let text = format!("{} cannot find a road to S{}", self.vehicles[vid].name, order.station);
                        self.report(text);
                    }
                    self.vehicles[vid].state = VehicleState::NoRoute;
                    return;
                }
            }
        }
        let v = &mut self.vehicles[vid];
        v.progress += v.speed;
        while v.progress >= 1.0 && v.path_idx + 1 < v.path.len() {
            v.progress -= 1.0;
            v.path_idx += 1;
            v.pos = v.path[v.path_idx];
            v.trail.push(v.pos);
        }
        if v.path_idx + 1 >= v.path.len() {
            if self.execute_order(vid, order) {
                self.vehicles[vid].advance_order();
            } else {
                let v = &mut self.vehicles[vid];
                v.path.clear();
                v.path_idx = 0;
                v.progress = 0.0;
                v.state = VehicleState::Waiting;
            }
        }
    }

    pub fn best_bid_market(&self, station: StationId, good: GoodId) -> Option<&Market> {
        let s = &self.stations[station];
        let towns = s.towns.iter().filter_map(|&t| self.towns[t].markets[good].as_ref());
        let industries = s
            .industries
            .iter()
            .filter(|&&i| self.industries[i].buys(good))
            .filter_map(|&i| self.industries[i].markets[good].as_ref());
        towns.chain(industries).max_by(|a, b| a.price(&self.goods[good]).total_cmp(&b.price(&self.goods[good])))
    }

    pub fn best_ask_market(&self, station: StationId, good: GoodId) -> Option<&Market> {
        let s = &self.stations[station];
        s.industries
            .iter()
            .filter(|&&i| self.industries[i].sells(good))
            .filter_map(|&i| self.industries[i].markets[good].as_ref())
            .min_by(|a, b| a.price(&self.goods[good]).total_cmp(&b.price(&self.goods[good])))
    }

    pub fn best_bid(&self, station: StationId, good: GoodId) -> Option<f64> {
        self.best_bid_market(station, good).map(|m| m.price(&self.goods[good]))
    }

    pub fn best_ask(&self, station: StationId, good: GoodId) -> Option<f64> {
        self.best_ask_market(station, good).map(|m| m.price(&self.goods[good]))
    }

    fn execute_order(&mut self, vid: VehicleId, order: Order) -> bool {
        let day = self.day;
        let station = self.stations[order.station].clone();
        match order.kind {
            OrderKind::Load(good) => {
                let mut space = self.vehicles[vid].space_for(good);
                let max_price = self.vehicles[vid]
                    .next_unload_of(good)
                    .and_then(|s| self.best_bid(s, good))
                    .map_or(f64::INFINITY, |bid| bid * (1.0 - MIN_MARGIN));
                for &iid in &station.industries {
                    if space <= 1e-9 {
                        break;
                    }
                    let ind = &mut self.industries[iid];
                    if !ind.sells(good) {
                        continue;
                    }
                    let trade = ind.markets[good].as_mut().unwrap().take(&self.goods[good], space, max_price);
                    if trade.qty <= 0.0 {
                        continue;
                    }
                    space -= trade.qty;
                    let v = &mut self.vehicles[vid];
                    let held = v.cargo.map_or(0.0, |(_, q)| q);
                    v.cargo = Some((good, held + trade.qty));
                    v.profit -= trade.value;
                    self.company.book(day, LedgerCategory::CargoBought, -trade.value);
                }
                let v = &mut self.vehicles[vid];
                if v.load_complete() {
                    true
                } else {
                    v.wait_days += 1;
                    false
                }
            }
            OrderKind::Unload(good) => {
                let Some((held, qty)) = self.vehicles[vid].cargo else { return true };
                if held != good {
                    return true;
                }
                let mut buyers: Vec<(f64, Buyer)> = Vec::new();
                for &tid in &station.towns {
                    if let Some(m) = &self.towns[tid].markets[good] {
                        buyers.push((m.price(&self.goods[good]), Buyer::Town(tid)));
                    }
                }
                for &iid in &station.industries {
                    if self.industries[iid].buys(good) {
                        let m = self.industries[iid].markets[good].as_ref().unwrap();
                        buyers.push((m.price(&self.goods[good]), Buyer::Industry(iid)));
                    }
                }
                buyers.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                let mut remaining = qty;
                for (_, buyer) in buyers {
                    if remaining <= 1e-9 {
                        break;
                    }
                    let market = match buyer {
                        Buyer::Town(t) => self.towns[t].markets[good].as_mut().unwrap(),
                        Buyer::Industry(i) => self.industries[i].markets[good].as_mut().unwrap(),
                    };
                    let trade = market.put(&self.goods[good], remaining);
                    remaining -= trade.qty;
                    self.vehicles[vid].profit += trade.value;
                    self.company.book(day, LedgerCategory::CargoSold, trade.value);
                }
                self.vehicles[vid].cargo = if remaining > 1e-9 { Some((good, remaining)) } else { None };
                true
            }
        }
    }

    pub fn market(&self, place: Place, good: GoodId) -> Option<&Market> {
        match place {
            Place::Town(t) => self.towns.get(t).and_then(|t| t.markets[good].as_ref()),
            Place::Industry(i) => self.industries.get(i).and_then(|i| i.markets[good].as_ref()),
        }
    }

    pub fn place_name(&self, place: Place) -> &str {
        match place {
            Place::Town(t) => &self.towns[t].name,
            Place::Industry(i) => &self.industries[i].name,
        }
    }

    pub fn place_sells(&self, place: Place, good: GoodId) -> bool {
        match place {
            Place::Town(_) => false,
            Place::Industry(i) => self.industries[i].sells(good),
        }
    }

    pub fn price_table(&self) -> Vec<PriceRow> {
        let mut rows = Vec::new();
        for (tid, t) in self.towns.iter().enumerate() {
            for (g, m) in t.markets.iter().enumerate() {
                if let Some(m) = m {
                    rows.push(PriceRow {
                        place_id: Place::Town(tid),
                        place: format!("T{tid} {}", t.name),
                        good: g,
                        side: Side::Buys,
                        price: m.price(&self.goods[g]),
                        inventory: m.inventory,
                        target: m.target,
                    });
                }
            }
        }
        for (iid, i) in self.industries.iter().enumerate() {
            for (g, m) in i.markets.iter().enumerate() {
                if let Some(m) = m {
                    let side = if i.sells(g) { Side::Sells } else { Side::Buys };
                    rows.push(PriceRow {
                        place_id: Place::Industry(iid),
                        place: format!("I{iid} {}", i.name),
                        good: g,
                        side,
                        price: m.price(&self.goods[g]),
                        inventory: m.inventory,
                        target: m.target,
                    });
                }
            }
        }
        rows
    }

    pub fn digest(&self) -> serde_json::Value {
        serde_json::json!({
            "date": self.date_string(),
            "day": self.day,
            "company": {
                "name": self.company.name,
                "cash": self.company.cash.round(),
                "loan": self.company.loan,
                "vehicles": self.live_vehicles().count(),
                "stations": self.stations.len(),
            },
            "towns": self.towns.iter().enumerate().map(|(i, t)| serde_json::json!({
                "id": i, "name": t.name, "population": t.population.round(), "supply_ratio": (t.supply_ratio * 100.0).round() / 100.0
            })).collect::<Vec<_>>(),
            "industries": self.industries.iter().enumerate().map(|(i, ind)| serde_json::json!({
                "id": i, "name": ind.name, "kind": ind.kind.label(), "scale": (ind.scale * 100.0).round() / 100.0, "strike_days": ind.strike_days
            })).collect::<Vec<_>>(),
            "prices": self.price_table().iter().map(|r| serde_json::json!({
                "place": r.place, "good": self.goods[r.good].name, "side": format!("{:?}", r.side), "price": (r.price * 10.0).round() / 10.0
            })).collect::<Vec<_>>(),
            "recent_news": self.news.iter().rev().take(5).map(|n| n.text.clone()).collect::<Vec<_>>(),
        })
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("world serialises")
    }

    pub fn from_json(s: &str) -> Result<World, String> {
        serde_json::from_str(s).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy)]
enum Buyer {
    Town(TownId),
    Industry(IndustryId),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen::generate;
    use crate::goods::GRAIN;
    use crate::industry::IndustryKind;

    fn fingerprint(w: &World) -> String {
        format!(
            "{:.6}|{:.6}|{:.6}",
            w.company.cash,
            w.towns.iter().map(|t| t.population).sum::<f64>(),
            w.industries.iter().map(|i| i.scale).sum::<f64>()
        )
    }

    #[test]
    fn same_seed_same_world() {
        let mut a = generate(7, 48, 32, 5);
        let mut b = generate(7, 48, 32, 5);
        a.run(400);
        b.run(400);
        assert_eq!(fingerprint(&a), fingerprint(&b));
        assert_eq!(a.to_json(), b.to_json());
    }

    #[test]
    fn different_seed_different_world() {
        let a = generate(1, 48, 32, 5);
        let b = generate(2, 48, 32, 5);
        assert_ne!(a.towns[0].pos, b.towns[0].pos);
    }

    #[test]
    fn save_and_load_round_trip_keeps_determinism() {
        let mut a = generate(3, 48, 32, 5);
        a.run(100);
        let mut b = World::from_json(&a.to_json()).unwrap();
        a.run(100);
        b.run(100);
        assert_eq!(fingerprint(&a), fingerprint(&b));
    }

    #[test]
    fn starving_town_pays_more_than_a_glutted_farm_asks() {
        let mut w = generate(11, 48, 32, 5);
        w.run(60);
        let farm = w.industries.iter().find(|i| i.kind == IndustryKind::Farm).unwrap();
        let town = &w.towns[0];
        let ask = farm.markets[GRAIN].as_ref().unwrap().price(&w.goods[GRAIN]);
        let bid = town.markets[GRAIN].as_ref().unwrap().price(&w.goods[GRAIN]);
        assert!(bid > ask * 2.0, "bid {bid} ask {ask}");
    }

    fn grain_route(seed: u64) -> (World, IndustryId) {
        let mut w = generate(seed, 64, 48, 6);
        let farms = w.industries.iter().enumerate().filter(|(_, i)| i.kind == IndustryKind::Farm);
        let (fid, farm_pos, town_pos) = farms
            .flat_map(|(fid, f)| w.towns.iter().map(move |t| (fid, f.pos, t.pos)))
            .min_by_key(|(_, f, t)| f.manhattan(*t))
            .unwrap();
        let s_farm = w.map.nearest_buildable(farm_pos, 2).unwrap();
        let s_town = w.map.nearest_buildable(town_pos, 2).unwrap();
        w.apply(Command::BuildStation { pos: s_farm, name: "Farm".into() }).unwrap();
        w.apply(Command::BuildStation { pos: s_town, name: "Town".into() }).unwrap();
        w.apply(Command::BuildRoad { from: s_farm, to: s_town }).unwrap();
        w.apply(Command::BuyTruck { station: 0 }).unwrap();
        w.apply(Command::SetOrders {
            vehicle: 0,
            orders: vec![
                Order { station: 0, kind: OrderKind::Load(GRAIN) },
                Order { station: 1, kind: OrderKind::Unload(GRAIN) },
            ],
        })
        .unwrap();
        (w, fid)
    }

    #[test]
    fn a_grain_route_makes_money() {
        let (mut w, fid) = grain_route(5);
        assert!(w.stations[0].industries.contains(&fid));
        w.run(360);
        let totals = w.company.totals_since(0);
        let sold = totals[&LedgerCategory::CargoSold];
        let bought = -totals[&LedgerCategory::CargoBought];
        assert!(sold > 0.0, "nothing sold");
        assert!(sold > bought * 1.2, "sold {sold} bought {bought}");
        assert!(w.vehicles[0].profit > 0.0, "truck lost money: {}", w.vehicles[0].profit);
    }

    #[test]
    fn markets_keep_a_ten_year_price_history() {
        use crate::market::HISTORY_SAMPLES;
        let mut w = generate(5, 48, 32, 5);
        w.run(DAYS_PER_YEAR);
        let town = &w.towns[0];
        let m = town.markets[GRAIN].as_ref().unwrap();
        assert_eq!(m.history.len(), (DAYS_PER_YEAR / SAMPLE_DAYS) as usize);
        assert!((m.history.last().copied().unwrap() as f64 - m.price(&w.goods[GRAIN])).abs() < 1e-3);
        assert!(w.market(Place::Town(0), GRAIN).is_some());
        assert_eq!(w.place_name(Place::Town(0)), town.name);
        let reloaded = World::from_json(&w.to_json()).unwrap();
        assert_eq!(reloaded.towns[0].markets[GRAIN].as_ref().unwrap().history, m.history);
        w.run(10 * DAYS_PER_YEAR);
        for t in &w.towns {
            for m in t.markets.iter().flatten() {
                assert_eq!(m.history.len(), HISTORY_SAMPLES);
            }
        }
        let first = w.towns[0].markets[GRAIN].as_ref().unwrap().history[0] as f64;
        let bid = w.towns[0].markets[GRAIN].as_ref().unwrap().price(&w.goods[GRAIN]);
        assert!((first - bid).abs() < 1.0, "an unserved town's price is flat over the decade: {first} vs {bid}");
    }

    #[test]
    fn a_sold_truck_returns_its_depreciated_value_and_costs_nothing_more() {
        let (mut w, _) = grain_route(5);
        w.run(DAYS_PER_YEAR);
        let before = w.company.cash;
        let msg = w.apply(Command::SellTruck { vehicle: 0 }).unwrap();
        assert!(msg.starts_with("sold Truck 1 for 5400"), "{msg}");
        assert!((w.company.cash - before - 5400.0).abs() < 1e-6);
        assert!(w.vehicles[0].sold);
        assert_eq!(w.live_vehicles().count(), 0);
        assert!(w.apply(Command::SellTruck { vehicle: 0 }).is_err());
        let day = w.day;
        w.run(30);
        let totals = w.company.totals_since(day + 1);
        assert_eq!(totals.get(&LedgerCategory::Running).copied().unwrap_or(0.0), 0.0);
        assert_eq!(totals.get(&LedgerCategory::CargoBought).copied().unwrap_or(0.0), 0.0);
        let reloaded = World::from_json(&w.to_json()).unwrap();
        assert!(reloaded.vehicles[0].sold);
    }

    #[test]
    fn removing_road_reroutes_or_strands_trucks_and_refuses_to_remove_under_one() {
        let (mut w, _) = grain_route(5);
        w.vehicles[0].speed = 1.0;
        let mid_road = |w: &World| w.vehicles[0].state == VehicleState::Travelling && w.map.tile(w.vehicles[0].pos).station.is_none();
        while !mid_road(&w) {
            w.tick();
        }
        let on = w.vehicles[0].pos;
        assert!(w.apply(Command::RemoveRoad { from: on, to: on }).unwrap_err().contains("in the way"));
        let s0 = w.stations[0].pos;
        assert_eq!(w.apply(Command::RemoveRoad { from: s0, to: s0 }).unwrap_err(), "no road there");
        let path = w.map.road_route(w.stations[0].pos, w.stations[1].pos).unwrap();
        let cut = path.iter().copied().find(|&p| p != on && w.map.tile(p).station.is_none()).unwrap();
        let before = w.company.cash;
        assert_eq!(w.apply(Command::RemoveRoad { from: cut, to: cut }).unwrap(), "removed 1 road tiles for 20");
        assert!((before - w.company.cash - ROAD_CLEAR_COST).abs() < 1e-6);
        assert!(!w.map.tile(cut).road);
        assert!(w.map.road_route(w.stations[0].pos, w.stations[1].pos).is_none());
        w.run(5);
        assert_eq!(w.vehicles[0].state, VehicleState::NoRoute);
        assert!(w.news.iter().any(|n| n.text.contains("cannot find a road")));
        w.apply(Command::BuildRoad { from: cut, to: cut }).unwrap();
        w.run(60);
        assert_eq!(w.vehicles[0].state, VehicleState::Travelling);
    }
}
