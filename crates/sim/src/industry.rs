use crate::geom::Pos;
use crate::goods::{GoodId, COAL, GOODS, GRAIN};
use crate::market::Market;
use serde::{Deserialize, Serialize};
use std::fmt;

pub type IndustryId = usize;

pub const LEAK: f64 = 1.0 / 60.0;
pub const STOCK_DAYS: f64 = 30.0;
pub const GROW: f64 = 0.002;
pub const SHRINK: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IndustryKind {
    CoalMine,
    Farm,
    Factory,
    PowerStation,
}

impl IndustryKind {
    pub fn all() -> [IndustryKind; 4] {
        [IndustryKind::CoalMine, IndustryKind::Farm, IndustryKind::Factory, IndustryKind::PowerStation]
    }

    pub fn label(self) -> &'static str {
        match self {
            IndustryKind::CoalMine => "Colliery",
            IndustryKind::Farm => "Farm",
            IndustryKind::Factory => "Works",
            IndustryKind::PowerStation => "Power Station",
        }
    }

    fn recipe(self) -> (Vec<(GoodId, f64)>, Vec<(GoodId, f64)>) {
        match self {
            IndustryKind::CoalMine => (vec![], vec![(COAL, 4.0)]),
            IndustryKind::Farm => (vec![], vec![(GRAIN, 3.0)]),
            IndustryKind::Factory => (vec![(GRAIN, 2.0)], vec![(GOODS, 1.0)]),
            IndustryKind::PowerStation => (vec![(COAL, 4.0)], vec![]),
        }
    }
}

impl fmt::Display for IndustryKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Industry {
    pub name: String,
    pub kind: IndustryKind,
    pub pos: Pos,
    pub scale: f64,
    pub inputs: Vec<(GoodId, f64)>,
    pub outputs: Vec<(GoodId, f64)>,
    pub markets: Vec<Option<Market>>,
    pub strike_days: u32,
    pub produced_today: bool,
}

impl Industry {
    pub fn new(name: String, kind: IndustryKind, pos: Pos, n_goods: usize) -> Self {
        let (inputs, outputs) = kind.recipe();
        let mut markets = vec![None; n_goods];
        for &(g, rate) in &inputs {
            markets[g] = Some(Market::empty(rate * STOCK_DAYS, LEAK));
        }
        for &(g, rate) in &outputs {
            markets[g] = Some(Market::new(rate * STOCK_DAYS, LEAK));
        }
        Industry { name, kind, pos, scale: 1.0, inputs, outputs, markets, strike_days: 0, produced_today: false }
    }

    pub fn sells(&self, good: GoodId) -> bool {
        self.outputs.iter().any(|&(g, _)| g == good)
    }

    pub fn buys(&self, good: GoodId) -> bool {
        self.inputs.iter().any(|&(g, _)| g == good)
    }

    pub fn tick(&mut self) {
        self.produced_today = false;
        for &(g, rate) in self.inputs.iter().chain(self.outputs.iter()) {
            if let Some(m) = &mut self.markets[g] {
                m.target = rate * self.scale * STOCK_DAYS;
            }
        }
        if self.strike_days > 0 {
            self.strike_days -= 1;
        } else {
            self.produce();
        }
        for m in self.markets.iter_mut().flatten() {
            m.settle();
        }
    }

    fn produce(&mut self) {
        let inputs_ready = self.inputs.iter().all(|&(g, rate)| {
            self.markets[g].as_ref().map_or(false, |m| m.inventory >= rate * self.scale)
        });
        let outputs_room = self.outputs.iter().all(|&(g, rate)| {
            self.markets[g].as_ref().map_or(false, |m| m.room() >= rate * self.scale)
        });
        if !outputs_room {
            self.scale = (self.scale * (1.0 - SHRINK)).max(0.2);
            return;
        }
        if !inputs_ready {
            return;
        }
        for &(g, rate) in &self.inputs {
            self.markets[g].as_mut().unwrap().inventory -= rate * self.scale;
        }
        for &(g, rate) in &self.outputs {
            self.markets[g].as_mut().unwrap().inventory += rate * self.scale;
        }
        self.produced_today = true;
        let selling_well = self
            .outputs
            .iter()
            .all(|&(g, _)| self.markets[g].as_ref().unwrap().inventory < 0.5 * self.markets[g].as_ref().unwrap().target);
        let well_supplied = self
            .inputs
            .iter()
            .all(|&(g, _)| self.markets[g].as_ref().unwrap().inventory > 0.5 * self.markets[g].as_ref().unwrap().target);
        if selling_well && well_supplied {
            self.scale = (self.scale * (1.0 + GROW)).min(5.0);
        }
    }
}
