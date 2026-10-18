use crate::geom::Pos;
use crate::goods::GoodId;
use crate::station::StationId;
use serde::{Deserialize, Serialize};

pub type VehicleId = usize;

pub const TRUCK_COST: f64 = 6000.0;
pub const TRUCK_CAPACITY: f64 = 20.0;
pub const TRUCK_SPEED: f64 = 8.0;
pub const TRUCK_RUNNING: f64 = 3.0;
pub const MAX_WAIT_DAYS: u32 = 10;
pub const VEHICLE_LIFE_DAYS: u32 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderKind {
    Load(GoodId),
    Unload(GoodId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub station: StationId,
    pub kind: OrderKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VehicleState {
    Idle,
    Travelling,
    Waiting,
    NoRoute,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vehicle {
    pub name: String,
    pub pos: Pos,
    pub capacity: f64,
    pub speed: f64,
    pub running_cost: f64,
    pub cargo: Option<(GoodId, f64)>,
    pub orders: Vec<Order>,
    pub order_idx: usize,
    pub path: Vec<Pos>,
    pub path_idx: usize,
    #[serde(default)]
    pub trail: Vec<Pos>,
    pub progress: f64,
    pub wait_days: u32,
    pub state: VehicleState,
    pub profit: f64,
    #[serde(default = "default_price")]
    pub price: f64,
    #[serde(default)]
    pub bought_day: u32,
    #[serde(default)]
    pub sold: bool,
}

fn default_price() -> f64 {
    TRUCK_COST
}

impl Vehicle {
    pub fn truck(name: String, pos: Pos, day: u32) -> Self {
        Vehicle {
            name,
            pos,
            capacity: TRUCK_CAPACITY,
            speed: TRUCK_SPEED,
            running_cost: TRUCK_RUNNING,
            cargo: None,
            orders: Vec::new(),
            order_idx: 0,
            path: Vec::new(),
            path_idx: 0,
            trail: Vec::new(),
            progress: 0.0,
            wait_days: 0,
            state: VehicleState::Idle,
            profit: 0.0,
            price: TRUCK_COST,
            bought_day: day,
            sold: false,
        }
    }

    pub fn value(&self, day: u32) -> f64 {
        let age = day.saturating_sub(self.bought_day) as f64;
        (self.price * (1.0 - age / VEHICLE_LIFE_DAYS as f64)).max(0.0)
    }

    pub fn current_order(&self) -> Option<Order> {
        self.orders.get(self.order_idx).copied()
    }

    pub fn next_unload_of(&self, good: GoodId) -> Option<StationId> {
        let n = self.orders.len();
        (1..n)
            .map(|k| self.orders[(self.order_idx + k) % n])
            .find(|o| o.kind == OrderKind::Unload(good))
            .map(|o| o.station)
    }

    pub fn advance_order(&mut self) {
        if !self.orders.is_empty() {
            self.order_idx = (self.order_idx + 1) % self.orders.len();
        }
        self.path.clear();
        self.path_idx = 0;
        self.progress = 0.0;
        self.wait_days = 0;
    }

    pub fn load_complete(&self) -> bool {
        let held = self.cargo.map_or(0.0, |(_, q)| q);
        held >= self.capacity - 1e-9 || (held > 1e-9 && self.wait_days >= MAX_WAIT_DAYS)
    }

    pub fn space_for(&self, good: GoodId) -> f64 {
        match self.cargo {
            None => self.capacity,
            Some((g, q)) if g == good => self.capacity - q,
            Some(_) => 0.0,
        }
    }
}
