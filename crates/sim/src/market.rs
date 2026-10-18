use crate::goods::Good;
use serde::{Deserialize, Serialize};

pub const CHUNKS: usize = 10;
pub const CAPACITY_MULTIPLE: f64 = 4.0;
pub const SAMPLE_DAYS: u32 = 6;
pub const HISTORY_SAMPLES: usize = 600;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Market {
    pub inventory: f64,
    pub target: f64,
    pub leak: f64,
    #[serde(default)]
    pub history: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Trade {
    pub qty: f64,
    pub value: f64,
}

impl Market {
    pub fn new(target: f64, leak: f64) -> Self {
        Market { inventory: target, target, leak, history: Vec::new() }
    }

    pub fn empty(target: f64, leak: f64) -> Self {
        Market { inventory: 0.0, target, leak, history: Vec::new() }
    }

    pub fn sample(&mut self, good: &Good) {
        self.history.push(self.price(good) as f32);
        if self.history.len() > HISTORY_SAMPLES {
            let extra = self.history.len() - HISTORY_SAMPLES;
            self.history.drain(..extra);
        }
    }

    pub fn price(&self, good: &Good) -> f64 {
        let ratio = (self.inventory / self.target).min(CAPACITY_MULTIPLE);
        let raw = good.base_price * (good.elasticity * (1.0 - ratio)).exp();
        raw.clamp(good.base_price * 0.2, good.base_price * 4.0)
    }

    pub fn capacity(&self) -> f64 {
        self.target * CAPACITY_MULTIPLE
    }

    pub fn room(&self) -> f64 {
        (self.capacity() - self.inventory).max(0.0)
    }

    pub fn take(&mut self, good: &Good, wanted: f64, max_price: f64) -> Trade {
        let total = wanted.min(self.inventory).max(0.0);
        let chunk = total / CHUNKS as f64;
        let mut trade = Trade::default();
        if chunk <= 0.0 {
            return trade;
        }
        for _ in 0..CHUNKS {
            let p = self.price(good);
            if p > max_price {
                break;
            }
            self.inventory -= chunk;
            trade.qty += chunk;
            trade.value += p * chunk;
        }
        trade
    }

    pub fn put(&mut self, good: &Good, offered: f64) -> Trade {
        let total = offered.min(self.room()).max(0.0);
        let chunk = total / CHUNKS as f64;
        let mut trade = Trade::default();
        if chunk <= 0.0 {
            return trade;
        }
        for _ in 0..CHUNKS {
            let p = self.price(good);
            self.inventory += chunk;
            trade.qty += chunk;
            trade.value += p * chunk;
        }
        trade
    }

    pub fn settle(&mut self) {
        self.inventory += (self.target - self.inventory) * self.leak;
    }
}
