use crate::geom::Pos;
use crate::industry::IndustryId;
use crate::town::TownId;
use serde::{Deserialize, Serialize};

pub type StationId = usize;

pub const CATCHMENT: i32 = 4;
pub const BUILD_COST: f64 = 1500.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Station {
    pub name: String,
    pub pos: Pos,
    pub towns: Vec<TownId>,
    pub industries: Vec<IndustryId>,
}
