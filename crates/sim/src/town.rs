use crate::geom::Pos;
use crate::goods::{GoodId, GOODS, GRAIN};
use crate::market::Market;
use serde::{Deserialize, Serialize};

pub type TownId = usize;

pub const STOCK_DAYS: f64 = 30.0;
pub const LEAK: f64 = 1.0 / 60.0;
pub const GROWTH: f64 = 0.0002;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub pos: Pos,
    pub population: f64,
    pub per_capita: Vec<f64>,
    pub markets: Vec<Option<Market>>,
    pub supply_ratio: f64,
}

impl Town {
    pub fn new(name: String, pos: Pos, population: f64, n_goods: usize) -> Self {
        let mut per_capita = vec![0.0; n_goods];
        per_capita[GRAIN] = 0.002;
        per_capita[GOODS] = 0.0005;
        let markets = per_capita
            .iter()
            .map(|&pc| {
                if pc > 0.0 {
                    Some(Market::new(pc * population * STOCK_DAYS, LEAK))
                } else {
                    None
                }
            })
            .collect();
        Town { name, pos, population, per_capita, markets, supply_ratio: 1.0 }
    }

    pub fn consumes(&self, good: GoodId) -> bool {
        self.markets[good].is_some()
    }

    pub fn tick(&mut self) {
        let mut ratios = Vec::new();
        for (good, market) in self.markets.iter_mut().enumerate() {
            let Some(m) = market else { continue };
            let demand = self.per_capita[good] * self.population;
            m.target = demand * STOCK_DAYS;
            let got = demand.min(m.inventory);
            m.inventory -= got;
            ratios.push(if demand > 0.0 { got / demand } else { 1.0 });
            m.settle();
        }
        self.supply_ratio = ratios.iter().sum::<f64>() / ratios.len().max(1) as f64;
        self.population *= 1.0 + GROWTH * (self.supply_ratio - 0.5);
    }
}
