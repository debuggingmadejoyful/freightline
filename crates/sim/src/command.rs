use crate::geom::Pos;
use crate::goods::GoodId;
use crate::industry::IndustryId;
use crate::station::StationId;
use crate::vehicle::{Order, VehicleId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    BuildRoad { from: Pos, to: Pos },
    BuildStation { pos: Pos, name: String },
    RemoveRoad { from: Pos, to: Pos },
    BuyTruck { station: StationId },
    SellTruck { vehicle: VehicleId },
    SetOrders { vehicle: VehicleId, orders: Vec<Order> },
    Borrow { amount: f64 },
    Repay { amount: f64 },
    External(ExternalEvent),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExternalEvent {
    Strike { industry: IndustryId, days: u32, headline: String },
    DemandShock { good: GoodId, factor: f64, headline: String },
    Headline { text: String },
}
