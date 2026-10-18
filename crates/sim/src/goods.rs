use serde::{Deserialize, Serialize};

pub type GoodId = usize;

pub const COAL: GoodId = 0;
pub const GRAIN: GoodId = 1;
pub const GOODS: GoodId = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Good {
    pub name: String,
    pub base_price: f64,
    pub elasticity: f64,
}

pub fn default_goods() -> Vec<Good> {
    vec![
        Good { name: "coal".into(), base_price: 20.0, elasticity: 1.2 },
        Good { name: "grain".into(), base_price: 15.0, elasticity: 1.2 },
        Good { name: "goods".into(), base_price: 60.0, elasticity: 1.0 },
    ]
}

pub fn lookup(goods: &[Good], name: &str) -> Option<GoodId> {
    goods.iter().position(|g| g.name.eq_ignore_ascii_case(name))
}
