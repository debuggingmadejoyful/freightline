use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

pub const STARTING_LOAN: f64 = 150_000.0;
pub const INTEREST_RATE: f64 = 0.06;
pub const MAX_LOAN: f64 = 500_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LedgerCategory {
    Construction,
    Vehicles,
    Running,
    Interest,
    CargoBought,
    CargoSold,
    Loan,
}

impl fmt::Display for LedgerCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            LedgerCategory::Construction => "construction",
            LedgerCategory::Vehicles => "vehicles",
            LedgerCategory::Running => "running costs",
            LedgerCategory::Interest => "interest",
            LedgerCategory::CargoBought => "cargo bought",
            LedgerCategory::CargoSold => "cargo sold",
            LedgerCategory::Loan => "loan",
        };
        f.write_str(s)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub day: u32,
    pub category: LedgerCategory,
    pub amount: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Company {
    pub name: String,
    pub cash: f64,
    pub loan: f64,
    pub interest_rate: f64,
    pub ledger: Vec<LedgerEntry>,
}

impl Company {
    pub fn new(name: String) -> Self {
        Company { name, cash: STARTING_LOAN, loan: STARTING_LOAN, interest_rate: INTEREST_RATE, ledger: Vec::new() }
    }

    pub fn book(&mut self, day: u32, category: LedgerCategory, amount: f64) {
        self.cash += amount;
        self.ledger.push(LedgerEntry { day, category, amount });
    }

    pub fn can_afford(&self, cost: f64) -> bool {
        self.cash >= cost
    }

    pub fn totals_since(&self, day: u32) -> BTreeMap<LedgerCategory, f64> {
        let mut out = BTreeMap::new();
        for e in self.ledger.iter().filter(|e| e.day >= day) {
            *out.entry(e.category).or_insert(0.0) += e.amount;
        }
        out
    }

    pub fn net_worth(&self) -> f64 {
        self.cash - self.loan
    }
}
