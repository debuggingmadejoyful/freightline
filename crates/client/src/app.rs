use crate::canvas::{Canvas, Rect, FONT_HEIGHT};
use crate::estimate::{best_between, describe, estimate};
use crate::palette::{Colour, TextColour};
use crate::ui::{money, Action, Hit, Series, Ui, BUTTON_H, CAPTION_H, CHART_H, PAD, ROW_H, SERIES_COLOURS};
use crate::view::{price_colour, Pick, View, COMPANY_COLOUR, OVERLAY_ALPHA};
use freightline_sim::command::Command;
use freightline_sim::company::LedgerCategory;
use freightline_sim::geom::Pos;
use freightline_sim::map::{ROAD_CLEAR_COST, ROAD_COST};
use freightline_sim::station::{BUILD_COST, CATCHMENT};
use freightline_sim::vehicle::{Order, OrderKind, VehicleState, MAX_WAIT_DAYS, TRUCK_CAPACITY, TRUCK_COST, TRUCK_RUNNING, TRUCK_SPEED};
use freightline_sim::market::SAMPLE_DAYS;
use freightline_sim::world::{Place, Side, DAYS_PER_YEAR, MIN_MARGIN};
use freightline_sim::World;

const TOOLBAR_H: i32 = 22;
const STATUS_H: i32 = 12;
const SPR_PAUSE: usize = 726;
const SPR_FINANCE: usize = 737;
const SPR_TRUCKLIST: usize = 732;
const SPR_TOWN: usize = 4077;
const SPR_INDUSTRY: usize = 741;
const SPR_GRAPHS: usize = 745;
const SPR_BUILDROAD: usize = 728;
const SPR_TRUCKBAY: usize = 750;
const SPR_MESSAGES: usize = 680;
const SPR_QUERY: usize = 723;
const SPR_SAVE: usize = 724;
const SPR_DYNAMITE: usize = 703;
const SPR_SMALLMAP: usize = 708;
const NORMAL_DAY_SECS: f64 = 1.5;
const FAST_DAY_SECS: f64 = 0.25;
const MAX_TICKS_PER_FRAME: u32 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Paused,
    Normal,
    Fast,
    Fastest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartRange {
    Days60,
    Year,
    Decade,
}

impl ChartRange {
    pub fn samples(self) -> usize {
        let days = match self {
            ChartRange::Days60 => 60,
            ChartRange::Year => DAYS_PER_YEAR,
            ChartRange::Decade => 10 * DAYS_PER_YEAR,
        };
        (days / SAMPLE_DAYS) as usize
    }

    fn label(self) -> &'static str {
        match self {
            ChartRange::Days60 => "60d",
            ChartRange::Year => "1y",
            ChartRange::Decade => "10y",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    None,
    Road { start: Option<Pos> },
    Bulldoze { start: Option<Pos> },
    Station,
    BuyTruck,
    OrderPick { vehicle: usize, kind: OrderKind },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinKind {
    Vehicles,
    Vehicle(usize),
    Station(usize),
    Industry(usize),
    Town(usize),
    Towns,
    Industries,
    Stations,
    Finances,
    Prices,
    News,
    Paper(usize),
    Help,
    Graph,
}

pub struct Win {
    pub id: u32,
    pub kind: WinKind,
    pub rect: Rect,
    pub scroll: i32,
}

struct Toast {
    text: String,
    x: i32,
    y: i32,
    until: f64,
}

pub struct App {
    pub world: World,
    pub view: View,
    pub wins: Vec<Win>,
    next_id: u32,
    pub tool: Tool,
    pub overlay: Option<usize>,
    pub chart_range: ChartRange,
    pub graph: Vec<(Place, usize)>,
    pub speed: Speed,
    pub frac: f64,
    pub clock: f64,
    pub mouse: (i32, i32),
    drag: Option<(u32, i32, i32)>,
    pan: Option<(i32, i32, i32, i32)>,
    hits: Vec<Hit>,
    news_seen: usize,
    toast: Option<Toast>,
    pub size: (i32, i32),
    pub save_path: Option<std::path::PathBuf>,
    status: String,
    pub anim: u32,
}

enum Custom {
    Tool(Tool),
    Speed(Speed),
    Open(WinKind),
    Centre(Pos),
    BuyTruck(usize),
    Borrow,
    Repay,
    OrderPick(usize, OrderKind),
    OrderRemove(usize, usize),
    OrdersClear(usize),
    Save,
    Sell(usize),
    CycleOverlay,
    SetRange(ChartRange),
    ToggleGraph(Place, usize),
    ClearGraph,
}

impl App {
    pub fn new(world: World, size: (i32, i32)) -> App {
        let mut app = App {
            world,
            view: View::new(),
            wins: Vec::new(),
            next_id: 1,
            tool: Tool::None,
            overlay: None,
            chart_range: ChartRange::Year,
            graph: Vec::new(),
            speed: Speed::Paused,
            frac: 0.0,
            clock: 0.0,
            mouse: (0, 0),
            drag: None,
            pan: None,
            hits: Vec::new(),
            news_seen: 0,
            toast: None,
            size,
            save_path: None,
            status: String::new(),
            anim: 0,
        };
        app.news_seen = app.world.news.len();
        let centre = app.world.stations.first().map(|s| s.pos).unwrap_or_else(|| app.world.towns.first().map_or(Pos::new(0, 0), |t| t.pos));
        app.view.centre_on(centre, app.viewport());
        app
    }

    pub fn viewport(&self) -> Rect {
        Rect::new(0, 0, self.size.0, self.size.1)
    }

    pub fn resize(&mut self, size: (i32, i32)) {
        self.size = size;
    }

    pub fn advance(&mut self, dt: f64) {
        self.clock += dt;
        self.anim = (self.clock * 30.0) as u32;
        if let Some(t) = &self.toast {
            if self.clock > t.until {
                self.toast = None;
            }
        }
        let day_secs = match self.speed {
            Speed::Paused => return,
            Speed::Normal => NORMAL_DAY_SECS,
            Speed::Fast => FAST_DAY_SECS,
            Speed::Fastest => 1.0 / 240.0,
        };
        self.frac += dt / day_secs;
        let mut ticks = 0;
        while self.frac >= 1.0 && ticks < MAX_TICKS_PER_FRAME {
            self.world.tick();
            self.frac -= 1.0;
            ticks += 1;
        }
        if ticks >= MAX_TICKS_PER_FRAME {
            self.frac = self.frac.min(0.999);
        }
        if self.world.news.len() > self.news_seen {
            let idx = self.world.news.len() - 1;
            self.news_seen = self.world.news.len();
            self.wins.retain(|w| !matches!(w.kind, WinKind::Paper(_)));
            self.open(WinKind::Paper(idx));
        }
    }

    pub fn open(&mut self, kind: WinKind) {
        if let Some(i) = self.wins.iter().position(|w| w.kind == kind) {
            let w = self.wins.remove(i);
            self.wins.push(w);
            return;
        }
        let (w, h) = window_size(kind, &self.world);
        let rect = match kind {
            WinKind::Paper(_) => Rect::new((self.size.0 - w) / 2, self.size.1 - STATUS_H - h - 8, w, h),
            _ => self.free_spot(w, h),
        };
        self.wins.push(Win { id: self.next_id, kind, rect, scroll: 0 });
        self.next_id += 1;
    }

    fn free_spot(&self, w: i32, h: i32) -> Rect {
        let step = 24;
        let max_x = (self.size.0 - w).max(0);
        let max_y = (self.size.1 - STATUS_H - h).max(TOOLBAR_H + 4);
        let mut y = TOOLBAR_H + 8;
        while y <= max_y {
            let mut x = 8;
            while x <= max_x {
                let r = Rect::new(x, y, w, h);
                if !self.wins.iter().any(|o| o.rect.intersect(r).w > 0 && o.rect.intersect(r).h > 0) {
                    return r;
                }
                x += step;
            }
            y += step;
        }
        let n = self.wins.len() as i32;
        Rect::new((40 + n * 30) % max_x.max(1), (TOOLBAR_H + 30 + n * 30) % max_y.max(1), w, h)
    }

    fn close(&mut self, id: u32) {
        self.wins.retain(|w| w.id != id);
    }

    fn toast(&mut self, text: String) {
        self.toast = Some(Toast { text, x: self.mouse.0, y: self.mouse.1, until: self.clock + 3.0 });
    }

    fn apply(&mut self, cmd: Command) -> Option<String> {
        match self.world.apply(cmd) {
            Ok(msg) => {
                self.status = msg.clone();
                Some(msg)
            }
            Err(e) => {
                self.toast(e);
                None
            }
        }
    }

    pub fn mouse_move(&mut self, x: i32, y: i32) {
        self.mouse = (x, y);
        if let Some((id, dx, dy)) = self.drag {
            if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) {
                w.rect.x = (x - dx).clamp(-w.rect.w + 40, self.size.0 - 40);
                w.rect.y = (y - dy).clamp(0, self.size.1 - CAPTION_H);
            }
        }
        if let Some((mx, my, sx, sy)) = self.pan {
            self.view.scroll_x = sx - ((x - mx) << self.view.zoom);
            self.view.scroll_y = sy - ((y - my) << self.view.zoom);
        }
    }

    pub fn mouse_down(&mut self, x: i32, y: i32, right: bool) {
        self.mouse = (x, y);
        if right {
            if !self.window_at(x, y).is_some() && y >= TOOLBAR_H {
                self.pan = Some((x, y, self.view.scroll_x, self.view.scroll_y));
            }
            return;
        }
        if let Some(id) = self.window_at(x, y) {
            if let Some(i) = self.wins.iter().position(|w| w.id == id) {
                let w = self.wins.remove(i);
                self.wins.push(w);
            }
            let action = self.hits.iter().rev().find(|h| h.win == id && h.rect.contains(x, y)).map(|h| h.action.clone());
            if let Some(a) = action {
                self.perform(a, x, y);
            }
            return;
        }
        let action = self.hits.iter().rev().find(|h| h.win == 0 && h.rect.contains(x, y)).map(|h| h.action.clone());
        if let Some(a) = action {
            self.perform(a, x, y);
            return;
        }
        if y < TOOLBAR_H || y >= self.size.1 - STATUS_H {
            return;
        }
        self.map_click(x, y);
    }

    pub fn mouse_up(&mut self, _right: bool) {
        self.drag = None;
        self.pan = None;
    }

    pub fn wheel(&mut self, x: i32, y: i32, delta: i32) {
        if let Some(id) = self.window_at(x, y) {
            if let Some(w) = self.wins.iter_mut().find(|w| w.id == id) {
                w.scroll = (w.scroll - delta * 3).max(0);
            }
            return;
        }
        self.view.zoom_at(if delta > 0 { -1 } else { 1 }, x, y, self.viewport());
    }

    pub fn key(&mut self, key: &str) {
        match key {
            "space" => self.speed = if self.speed == Speed::Paused { Speed::Normal } else { Speed::Paused },
            "1" => self.speed = Speed::Normal,
            "2" => self.speed = Speed::Fast,
            "3" => self.speed = Speed::Fastest,
            "escape" => {
                if self.tool != Tool::None {
                    self.tool = Tool::None;
                } else if let Some(w) = self.wins.pop() {
                    let _ = w;
                }
            }
            "left" => self.view.scroll_x -= 64 << self.view.zoom,
            "right" => self.view.scroll_x += 64 << self.view.zoom,
            "up" => self.view.scroll_y -= 32 << self.view.zoom,
            "down" => self.view.scroll_y += 32 << self.view.zoom,
            "+" | "=" => self.view.zoom_at(-1, self.size.0 / 2, self.size.1 / 2, self.viewport()),
            "-" => self.view.zoom_at(1, self.size.0 / 2, self.size.1 / 2, self.viewport()),
            "r" => self.tool = Tool::Road { start: None },
            "b" => self.tool = Tool::Bulldoze { start: None },
            "o" => self.cycle_overlay(),
            "g" => self.open(WinKind::Graph),
            "s" => self.tool = Tool::Station,
            "t" => self.tool = Tool::BuyTruck,
            "v" => self.open(WinKind::Vehicles),
            "f" => self.open(WinKind::Finances),
            "p" => self.open(WinKind::Prices),
            "h" => self.open(WinKind::Help),
            _ => {}
        }
    }

    fn window_at(&self, x: i32, y: i32) -> Option<u32> {
        self.wins.iter().rev().find(|w| w.rect.contains(x, y)).map(|w| w.id)
    }

    fn perform(&mut self, action: Action, x: i32, y: i32) {
        match action {
            Action::Nothing => {}
            Action::Close(id) => self.close(id),
            Action::Drag(id) => {
                if let Some(w) = self.wins.iter().find(|w| w.id == id) {
                    self.drag = Some((id, x - w.rect.x, y - w.rect.y));
                }
            }
            Action::Custom(code, a, b) => {
                if let Some(c) = decode(code, a, b) {
                    self.custom(c);
                }
            }
        }
    }

    fn custom(&mut self, c: Custom) {
        match c {
            Custom::Tool(t) => self.tool = if self.tool == t { Tool::None } else { t },
            Custom::Speed(s) => self.speed = s,
            Custom::Open(k) => self.open(k),
            Custom::Centre(p) => {
                let vp = self.viewport();
                self.view.centre_on(p, vp);
            }
            Custom::BuyTruck(s) => self.buy_truck(s),
            Custom::Borrow => {
                self.apply(Command::Borrow { amount: 10_000.0 });
            }
            Custom::Repay => {
                self.apply(Command::Repay { amount: 10_000.0 });
            }
            Custom::OrderPick(v, kind) => self.tool = Tool::OrderPick { vehicle: v, kind },
            Custom::OrderRemove(v, idx) => {
                let mut orders = self.world.vehicles[v].orders.clone();
                if idx < orders.len() {
                    orders.remove(idx);
                    self.apply(Command::SetOrders { vehicle: v, orders });
                }
            }
            Custom::OrdersClear(v) => {
                self.apply(Command::SetOrders { vehicle: v, orders: Vec::new() });
            }
            Custom::CycleOverlay => self.cycle_overlay(),
            Custom::SetRange(r) => self.chart_range = r,
            Custom::ClearGraph => self.graph.clear(),
            Custom::ToggleGraph(place, good) => {
                match self.graph.iter().position(|&k| k == (place, good)) {
                    Some(i) => {
                        self.graph.remove(i);
                    }
                    None => self.graph.push((place, good)),
                }
                self.open(WinKind::Graph);
            }
            Custom::Sell(v) => {
                if self.apply(Command::SellTruck { vehicle: v }).is_some() {
                    self.wins.retain(|w| w.kind != WinKind::Vehicle(v));
                }
            }
            Custom::Save => {
                let path = self.save_path.clone().unwrap_or_else(|| std::path::PathBuf::from("freightline.save.json"));
                match std::fs::write(&path, self.world.to_json()) {
                    Ok(()) => self.status = format!("saved to {}", path.display()),
                    Err(e) => self.toast(format!("save failed: {e}")),
                }
            }
        }
    }

    fn cycle_overlay(&mut self) {
        self.overlay = match self.overlay {
            None => Some(0),
            Some(g) if g + 1 < self.world.goods.len() => Some(g + 1),
            Some(_) => None,
        };
    }

    fn buy_truck(&mut self, station: usize) {
        if self.apply(Command::BuyTruck { station }).is_some() {
            let vid = self.world.vehicles.len() - 1;
            self.open(WinKind::Vehicle(vid));
        }
    }

    fn map_click(&mut self, x: i32, y: i32) {
        let vp = self.viewport();
        let tile = self.view.tile_at(x, y, vp, &self.world);
        match self.tool {
            Tool::None => {
                let pick = self.view.pick(x, y, vp, &self.world, self.frac);
                match pick {
                    Pick::Nothing => {}
                    Pick::Town(t) => self.open(WinKind::Town(t)),
                    Pick::Industry(i) => self.open(WinKind::Industry(i)),
                    Pick::Station(s) => self.open(WinKind::Station(s)),
                    Pick::Vehicle(v) => self.open(WinKind::Vehicle(v)),
                }
            }
            Tool::Road { start } => {
                let Some(p) = tile else { return };
                match start {
                    None => self.tool = Tool::Road { start: Some(p) },
                    Some(s) => {
                        if self.apply(Command::BuildRoad { from: s, to: p }).is_some() {
                            self.tool = Tool::Road { start: Some(p) };
                        }
                    }
                }
            }
            Tool::Bulldoze { start } => {
                let Some(p) = tile else { return };
                match start {
                    None => self.tool = Tool::Bulldoze { start: Some(p) },
                    Some(s) => {
                        self.apply(Command::RemoveRoad { from: s, to: p });
                        self.tool = Tool::Bulldoze { start: None };
                    }
                }
            }
            Tool::Station => {
                let Some(p) = tile else { return };
                let name = self.station_name(p);
                self.apply(Command::BuildStation { pos: p, name });
            }
            Tool::BuyTruck => {
                let Some(p) = tile else { return };
                match self.world.map.tile(p).station {
                    Some(s) => self.buy_truck(s),
                    None => self.toast("click a station to buy a truck there".into()),
                }
            }
            Tool::OrderPick { vehicle, kind } => {
                let Some(p) = tile else { return };
                let Some(s) = self.world.map.tile(p).station else {
                    self.toast("click a station".into());
                    return;
                };
                let mut orders = self.world.vehicles[vehicle].orders.clone();
                orders.push(Order { station: s, kind });
                if self.apply(Command::SetOrders { vehicle, orders }).is_some() {
                    self.tool = Tool::None;
                    self.open(WinKind::Vehicle(vehicle));
                }
            }
        }
    }

    fn station_name(&self, p: Pos) -> String {
        let taken = |n: &str| self.world.stations.iter().any(|s| s.name == n);
        let mut candidates: Vec<String> = Vec::new();
        let mut industries: Vec<&freightline_sim::industry::Industry> = self.world.industries.iter().filter(|i| i.pos.chebyshev(p) <= CATCHMENT).collect();
        industries.sort_by_key(|i| i.pos.manhattan(p));
        for i in industries {
            candidates.push(i.name.clone());
        }
        let mut towns: Vec<&freightline_sim::town::Town> = self.world.towns.iter().filter(|t| t.pos.chebyshev(p) <= CATCHMENT).collect();
        towns.sort_by_key(|t| t.pos.manhattan(p));
        for t in &towns {
            candidates.push(t.name.clone());
        }
        for t in &towns {
            candidates.push(format!("{} Road", t.name));
        }
        if let Some(t) = self.world.towns.iter().min_by_key(|t| t.pos.manhattan(p)) {
            candidates.push(format!("{} Outskirts", t.name));
        }
        candidates.into_iter().find(|n| !taken(n)).unwrap_or_default()
    }

    fn highlight(&self) -> (Vec<Pos>, bool, Option<String>) {
        let vp = self.viewport();
        if self.window_at(self.mouse.0, self.mouse.1).is_some() {
            return (Vec::new(), false, None);
        }
        let hover = self.view.tile_at(self.mouse.0, self.mouse.1, vp, &self.world);
        match self.tool {
            Tool::Road { start: Some(s) } => {
                let Some(h) = hover else { return (vec![s], false, None) };
                match self.world.map.plan_road(s, h) {
                    Some(path) => {
                        let new = path.iter().filter(|p| !self.world.map.tile(**p).road).count();
                        let cost = new as f64 * ROAD_COST;
                        let ok = self.world.company.can_afford(cost);
                        let mut hint = format!("{} tiles, {}", path.len(), money(cost));
                        if let (Some(a), Some(b)) = (self.world.map.tile(s).station, self.world.map.tile(h).station) {
                            if a != b {
                                hint.push('\n');
                                match best_between(&self.world, a, b, path.len() - 1, TRUCK_CAPACITY, TRUCK_SPEED, TRUCK_RUNNING) {
                                    Some(e) => hint.push_str(&format!("one truck, today's prices: {}", describe(&self.world, &e, true))),
                                    None => hint.push_str("nothing to trade between these stations"),
                                }
                            }
                        }
                        (path, !ok, Some(hint))
                    }
                    None => (vec![s, h], true, Some("no route".into())),
                }
            }
            Tool::Bulldoze { start: Some(s) } => {
                let Some(h) = hover else { return (vec![s], false, None) };
                let tiles = self.world.map.rect_tiles(s, h);
                let roads = tiles.iter().filter(|&&p| self.world.map.tile(p).road && self.world.map.tile(p).station.is_none()).count();
                let cost = roads as f64 * ROAD_CLEAR_COST;
                let ok = roads > 0 && self.world.company.can_afford(cost);
                (tiles, !ok, Some(format!("{roads} road tiles, {}", money(cost))))
            }
            Tool::Road { start: None } | Tool::Bulldoze { start: None } | Tool::BuyTruck | Tool::OrderPick { .. } => (hover.into_iter().collect(), false, None),
            Tool::Station => {
                let Some(h) = hover else { return (Vec::new(), false, None) };
                let mut tiles = Vec::new();
                for dy in -CATCHMENT..=CATCHMENT {
                    for dx in -CATCHMENT..=CATCHMENT {
                        let p = Pos::new(h.x + dx, h.y + dy);
                        if self.world.map.in_bounds(p) && (dx.abs() == CATCHMENT || dy.abs() == CATCHMENT || p == h) {
                            tiles.push(p);
                        }
                    }
                }
                let t = self.world.map.tile(h);
                let ok = (t.is_buildable() || t.road) && t.station.is_none() && self.world.company.can_afford(BUILD_COST);
                (tiles, !ok, Some(format!("{}, {}", self.station_name(h), money(BUILD_COST))))
            }
            Tool::None => (Vec::new(), false, None),
        }
    }

    pub fn render(&mut self, c: &mut Canvas) {
        let vp = self.viewport();
        let (tiles, bad, hint) = self.highlight();
        self.view.draw(c, vp, &self.world, self.frac, &tiles, bad, self.overlay);
        let mut ui = Ui { c, hits: Vec::new(), mouse: self.mouse, win: 0 };
        for i in 0..self.wins.len() {
            ui.win = self.wins[i].id;
            let max_scroll = draw_window(&mut ui, &self.wins[i], &self.world, self.tool, self.chart_range, &self.graph);
            self.wins[i].scroll = self.wins[i].scroll.clamp(0, max_scroll.max(0));
        }
        ui.win = 0;
        self.draw_toolbar(&mut ui);
        self.draw_status(&mut ui);
        if let Some(h) = hint {
            let lines: Vec<&str> = h.lines().collect();
            let w = lines.iter().map(|l| ui.c.text_width(l)).max().unwrap_or(0);
            let h_px = lines.len() as i32 * FONT_HEIGHT + 4;
            let x = (self.mouse.0 + 12).min(self.size.0 - w - 8);
            let r = Rect::new(x, self.mouse.1 + 16, w + 6, h_px);
            ui.c.frame(r, Colour::Grey, false, false, false);
            for (i, l) in lines.iter().enumerate() {
                ui.c.text(r.x + 3, r.y + 2 + i as i32 * FONT_HEIGHT, l, TextColour::Black);
            }
        }
        if let Some(g) = self.overlay {
            self.draw_legend(&mut ui, g);
        }
        if let Some(t) = &self.toast {
            let w = ui.c.text_width(&t.text);
            let r = Rect::new((t.x - w / 2).clamp(2, self.size.0 - w - 8), (t.y - 30).max(TOOLBAR_H + 2), w + 8, FONT_HEIGHT + 6);
            ui.c.frame(r, Colour::Red, false, false, false);
            ui.c.text(r.x + 4, r.y + 3, &t.text, TextColour::White);
        }
        self.hits = ui.hits;
    }

    fn draw_toolbar(&self, ui: &mut Ui) {
        let colour = Colour::Grey;
        let items: [(usize, Custom, bool); 13] = [
            (SPR_PAUSE, Custom::Speed(if self.speed == Speed::Paused { Speed::Normal } else { Speed::Paused }), self.speed == Speed::Paused),
            (0, Custom::Speed(Speed::Fast), self.speed == Speed::Fast),
            (1, Custom::Speed(Speed::Fastest), self.speed == Speed::Fastest),
            (SPR_FINANCE, Custom::Open(WinKind::Finances), false),
            (SPR_TRUCKLIST, Custom::Open(WinKind::Vehicles), false),
            (SPR_TOWN, Custom::Open(WinKind::Towns), false),
            (SPR_INDUSTRY, Custom::Open(WinKind::Industries), false),
            (SPR_GRAPHS, Custom::Open(WinKind::Prices), false),
            (SPR_SMALLMAP, Custom::CycleOverlay, self.overlay.is_some()),
            (SPR_BUILDROAD, Custom::Tool(Tool::Road { start: None }), matches!(self.tool, Tool::Road { .. })),
            (SPR_DYNAMITE, Custom::Tool(Tool::Bulldoze { start: None }), matches!(self.tool, Tool::Bulldoze { .. })),
            (SPR_TRUCKBAY, Custom::Tool(Tool::Station), self.tool == Tool::Station),
            (2, Custom::Tool(Tool::BuyTruck), self.tool == Tool::BuyTruck),
        ];
        let bw = 22;
        let total = items.len() as i32 + 3;
        let bar = Rect::new(0, 0, total * bw + 4, TOOLBAR_H);
        ui.panel(bar, colour);
        let mut x = 2;
        for (sprite, custom, pressed) in items {
            let r = Rect::new(x, 1, bw, TOOLBAR_H - 2);
            let action = Action::Custom(encode(&custom).0, encode(&custom).1, encode(&custom).2);
            match sprite {
                0 => ui.button(r, ">>", colour, pressed, action),
                1 => ui.button(r, ">>>", colour, pressed, action),
                2 => ui.button(r, "Buy", colour, pressed, action),
                s => ui.icon_button(r, s, colour, pressed, action),
            }
            x += bw;
        }
        let r = Rect::new(x, 1, bw, TOOLBAR_H - 2);
        ui.icon_button(r, SPR_MESSAGES, colour, false, custom_action(Custom::Open(WinKind::News)));
        x += bw;
        let r = Rect::new(x, 1, bw, TOOLBAR_H - 2);
        ui.icon_button(r, SPR_SAVE, colour, false, custom_action(Custom::Save));
        x += bw;
        let r = Rect::new(x, 1, bw, TOOLBAR_H - 2);
        ui.icon_button(r, SPR_QUERY, colour, false, custom_action(Custom::Open(WinKind::Help)));
        let tool_text = match self.tool {
            Tool::None => None,
            Tool::Road { start: None } => Some("Build road: click the first tile".to_string()),
            Tool::Road { start: Some(_) } => Some("Build road: click the last tile (Esc to stop)".to_string()),
            Tool::Bulldoze { start: None } => Some("Remove road: click one corner".to_string()),
            Tool::Bulldoze { start: Some(_) } => Some(format!("Remove road: click the other corner ({} a tile)", money(ROAD_CLEAR_COST))),
            Tool::Station => Some("Build truck station: click a tile".to_string()),
            Tool::BuyTruck => Some(format!("Buy truck ({}): click a station", money(TRUCK_COST))),
            Tool::OrderPick { vehicle, kind } => Some(format!(
                "{}: click the station to {} {}",
                self.world.vehicles[vehicle].name,
                match kind {
                    OrderKind::Load(_) => "load",
                    OrderKind::Unload(_) => "unload",
                },
                match kind {
                    OrderKind::Load(g) | OrderKind::Unload(g) => &self.world.goods[g].name,
                }
            )),
        };
        if let Some(t) = tool_text {
            let w = ui.c.text_width(&t);
            let r = Rect::new(bar.right() + 4, 0, w + 8, TOOLBAR_H);
            ui.panel(r, Colour::Grey);
            ui.c.text(r.x + 4, 6, &t, TextColour::Black);
        }
    }

    fn draw_legend(&self, ui: &mut Ui, g: usize) {
        let good = &self.world.goods[g];
        let title = format!("{} prices", good.name);
        let bar_w = 120;
        let r = Rect::new(2, self.size.1 - STATUS_H - 30, bar_w + 100, 28);
        ui.panel(r, Colour::Grey);
        ui.c.text(r.x + 4, r.y + 3, &title, TextColour::Black);
        ui.c.text_right(r.right() - 4, r.y + 3, "O: next good", TextColour::Grey);
        let bar = Rect::new(r.x + 34, r.y + 15, bar_w, 9);
        for i in 0..bar_w {
            let ratio = 4f64.powf(i as f64 / (bar_w - 1) as f64 * 2.0 - 1.0);
            ui.c.fill_rect_rgb(Rect::new(bar.x + i, bar.y, 1, bar.h), price_colour(ratio));
        }
        ui.c.text_right(bar.x - 3, bar.y, "cheap", TextColour::Black);
        ui.c.text(bar.right() + 3, bar.y, "dear", TextColour::Black);
        let base = format!("{:.0}", good.base_price);
        let bw = ui.c.text_width(&base);
        ui.c.blend_rect(Rect::new(bar.x + bar_w / 2 - bw / 2 - 1, bar.y - 1, bw + 2, bar.h + 2), 0xFFFFFF, OVERLAY_ALPHA);
        ui.c.text_no_shadow(bar.x + bar_w / 2 - bw / 2, bar.y, &base, TextColour::Black);
    }

    fn draw_status(&self, ui: &mut Ui) {
        let r = Rect::new(0, self.size.1 - STATUS_H, self.size.0, STATUS_H);
        ui.panel(r, Colour::Grey);
        let date = format!("{}  {}", self.world.date_string(), match self.speed {
            Speed::Paused => "PAUSED",
            Speed::Normal => "",
            Speed::Fast => ">>",
            Speed::Fastest => ">>>",
        });
        ui.c.text(4, r.y + 1, &date, TextColour::Black);
        let cash = money(self.world.company.cash);
        ui.c.text_right(self.size.0 - 4, r.y + 1, &cash, if self.world.company.cash < 0.0 { TextColour::Red } else { TextColour::Black });
        let middle = if !self.status.is_empty() { self.status.clone() } else { self.world.news.last().map(|n| n.text.clone()).unwrap_or_default() };
        let mw = ui.c.text_width(&middle);
        let mr = Rect::new(150, r.y + 1, self.size.0 - 300, FONT_HEIGHT);
        ui.c.text_clipped(Rect::new(mr.x + ((mr.w - mw) / 2).max(0), mr.y, mr.w, mr.h), &middle, TextColour::Black);
    }
}

fn custom_action(c: Custom) -> Action {
    let (a, b, d) = encode(&c);
    Action::Custom(a, b, d)
}

fn encode(c: &Custom) -> (u32, i32, i32) {
    match c {
        Custom::Tool(Tool::None) => (1, 0, 0),
        Custom::Tool(Tool::Road { .. }) => (1, 1, 0),
        Custom::Tool(Tool::Station) => (1, 2, 0),
        Custom::Tool(Tool::BuyTruck) => (1, 3, 0),
        Custom::Tool(Tool::Bulldoze { .. }) => (1, 4, 0),
        Custom::Tool(Tool::OrderPick { vehicle, kind }) => (1, 5 + *vehicle as i32 * 8 + order_code(*kind), 0),
        Custom::Speed(Speed::Paused) => (2, 0, 0),
        Custom::Speed(Speed::Normal) => (2, 1, 0),
        Custom::Speed(Speed::Fast) => (2, 2, 0),
        Custom::Speed(Speed::Fastest) => (2, 3, 0),
        Custom::Open(k) => {
            let (a, b) = kind_code(*k);
            (3, a, b)
        }
        Custom::Centre(p) => (4, p.x, p.y),
        Custom::BuyTruck(s) => (5, *s as i32, 0),
        Custom::Borrow => (6, 0, 0),
        Custom::Repay => (7, 0, 0),
        Custom::OrderPick(v, k) => (8, *v as i32, order_code(*k)),
        Custom::OrderRemove(v, i) => (9, *v as i32, *i as i32),
        Custom::OrdersClear(v) => (10, *v as i32, 0),
        Custom::Save => (11, 0, 0),
        Custom::Sell(v) => (12, *v as i32, 0),
        Custom::CycleOverlay => (13, 0, 0),
        Custom::SetRange(ChartRange::Days60) => (14, 0, 0),
        Custom::SetRange(ChartRange::Year) => (14, 1, 0),
        Custom::SetRange(ChartRange::Decade) => (14, 2, 0),
        Custom::ToggleGraph(place, good) => (15, place_code(*place), *good as i32),
        Custom::ClearGraph => (16, 0, 0),
    }
}

fn decode(code: u32, a: i32, b: i32) -> Option<Custom> {
    Some(match code {
        1 => Custom::Tool(match a {
            0 => Tool::None,
            1 => Tool::Road { start: None },
            2 => Tool::Station,
            3 => Tool::BuyTruck,
            4 => Tool::Bulldoze { start: None },
            n => Tool::OrderPick { vehicle: ((n - 5) / 8) as usize, kind: order_from_code((n - 5) % 8) },
        }),
        2 => Custom::Speed(match a {
            0 => Speed::Paused,
            1 => Speed::Normal,
            2 => Speed::Fast,
            _ => Speed::Fastest,
        }),
        3 => Custom::Open(kind_from_code(a, b)?),
        4 => Custom::Centre(Pos::new(a, b)),
        5 => Custom::BuyTruck(a as usize),
        6 => Custom::Borrow,
        7 => Custom::Repay,
        8 => Custom::OrderPick(a as usize, order_from_code(b)),
        9 => Custom::OrderRemove(a as usize, b as usize),
        10 => Custom::OrdersClear(a as usize),
        11 => Custom::Save,
        12 => Custom::Sell(a as usize),
        13 => Custom::CycleOverlay,
        14 => Custom::SetRange(match a {
            0 => ChartRange::Days60,
            1 => ChartRange::Year,
            _ => ChartRange::Decade,
        }),
        15 => Custom::ToggleGraph(place_from_code(a), b as usize),
        16 => Custom::ClearGraph,
        _ => return None,
    })
}

fn place_code(p: Place) -> i32 {
    match p {
        Place::Town(t) => t as i32,
        Place::Industry(i) => 1000 + i as i32,
    }
}

fn place_from_code(c: i32) -> Place {
    if c >= 1000 {
        Place::Industry((c - 1000) as usize)
    } else {
        Place::Town(c as usize)
    }
}

fn order_code(k: OrderKind) -> i32 {
    match k {
        OrderKind::Load(g) => g as i32,
        OrderKind::Unload(g) => 4 + g as i32,
    }
}

fn order_from_code(c: i32) -> OrderKind {
    if c >= 4 {
        OrderKind::Unload((c - 4) as usize)
    } else {
        OrderKind::Load(c as usize)
    }
}

fn kind_code(k: WinKind) -> (i32, i32) {
    match k {
        WinKind::Vehicles => (0, 0),
        WinKind::Vehicle(i) => (1, i as i32),
        WinKind::Station(i) => (2, i as i32),
        WinKind::Industry(i) => (3, i as i32),
        WinKind::Town(i) => (4, i as i32),
        WinKind::Towns => (5, 0),
        WinKind::Industries => (6, 0),
        WinKind::Stations => (7, 0),
        WinKind::Finances => (8, 0),
        WinKind::Prices => (9, 0),
        WinKind::News => (10, 0),
        WinKind::Paper(i) => (11, i as i32),
        WinKind::Help => (12, 0),
        WinKind::Graph => (13, 0),
    }
}

fn kind_from_code(a: i32, b: i32) -> Option<WinKind> {
    Some(match a {
        0 => WinKind::Vehicles,
        1 => WinKind::Vehicle(b as usize),
        2 => WinKind::Station(b as usize),
        3 => WinKind::Industry(b as usize),
        4 => WinKind::Town(b as usize),
        5 => WinKind::Towns,
        6 => WinKind::Industries,
        7 => WinKind::Stations,
        8 => WinKind::Finances,
        9 => WinKind::Prices,
        10 => WinKind::News,
        11 => WinKind::Paper(b as usize),
        12 => WinKind::Help,
        13 => WinKind::Graph,
        _ => return None,
    })
}

fn window_size(kind: WinKind, world: &World) -> (i32, i32) {
    let rows = |n: usize, max: usize| (n.clamp(1, max) as i32) * ROW_H + 2;
    match kind {
        WinKind::Vehicles => (330, CAPTION_H + rows(world.live_vehicles().count(), 14) + 2 * PAD),
        WinKind::Vehicle(_) => (380, CAPTION_H + 7 * ROW_H + rows(6, 6) + 3 * BUTTON_H + 5 * PAD),
        WinKind::Station(s) => {
            let goods = station_goods(world, s).len() as i32;
            (340, CAPTION_H + 2 * ROW_H + rows(8, 8) + goods * (ROW_H + CHART_H + PAD) + 2 * BUTTON_H + 5 * PAD)
        }
        WinKind::Industry(i) => {
            let markets = world.industries[i].markets.iter().flatten().count() as i32;
            (300, CAPTION_H + 3 * ROW_H + rows(3, 3) + markets * (ROW_H + CHART_H + PAD) + 2 * BUTTON_H + 5 * PAD)
        }
        WinKind::Town(t) => {
            let markets = world.towns[t].markets.iter().flatten().count() as i32;
            (300, CAPTION_H + 3 * ROW_H + rows(2, 2) + markets * (ROW_H + CHART_H + PAD) + 2 * BUTTON_H + 5 * PAD)
        }
        WinKind::Towns => (300, CAPTION_H + rows(world.towns.len(), 14) + 2 * PAD),
        WinKind::Industries => (340, CAPTION_H + rows(world.industries.len(), 14) + 2 * PAD),
        WinKind::Stations => (300, CAPTION_H + rows(world.stations.len(), 14) + 2 * PAD),
        WinKind::Finances => (300, CAPTION_H + 11 * ROW_H + BUTTON_H + 4 * PAD),
        WinKind::Prices => (380, CAPTION_H + rows(18, 18) + ROW_H + 2 * PAD),
        WinKind::News => (420, CAPTION_H + rows(12, 12) + 2 * PAD),
        WinKind::Paper(_) => (440, 72),
        WinKind::Help => (360, CAPTION_H + 18 * ROW_H + 2 * PAD),
        WinKind::Graph => (440, CAPTION_H + 160 + rows(6, 6) + ROW_H + 2 * BUTTON_H + 5 * PAD),
    }
}

fn range_buttons(ui: &mut Ui, x: i32, y: i32, current: ChartRange, colour: Colour) -> i32 {
    let mut cx = x;
    for r in [ChartRange::Days60, ChartRange::Year, ChartRange::Decade] {
        ui.button(Rect::new(cx, y, 32, BUTTON_H), r.label(), colour, r == current, custom_action(Custom::SetRange(r)));
        cx += 34;
    }
    cx
}

fn market_chart(ui: &mut Ui, x: i32, y: i32, w: i32, colour: Colour, world: &World, place: Place, good: usize, range: ChartRange, graphed: bool) -> i32 {
    let Some(m) = world.market(place, good) else { return y };
    let g = &world.goods[good];
    let verb = if world.place_sells(place, good) { "sells" } else { "buys" };
    let title = format!("{verb} {} at {:.1}, {} ago {}", g.name, m.price(g), range.label(), m.history.iter().rev().nth(range.samples() - 1).map_or("n/a".to_string(), |v| format!("{v:.1}")));
    ui.label(x, y, &title);
    let add = Rect::new(x + w - 50, y - 1, 50, ROW_H);
    ui.button(add, if graphed { "graphed" } else { "graph" }, colour, graphed, custom_action(Custom::ToggleGraph(place, good)));
    let r = Rect::new(x, y + ROW_H, w, CHART_H);
    ui.chart(r, colour, &[Series { data: &m.history, colour: SERIES_COLOURS[0] }], g.base_price, range.samples());
    r.bottom() + PAD
}

fn station_goods(world: &World, sid: usize) -> Vec<(usize, Vec<Place>)> {
    let s = &world.stations[sid];
    let mut out = Vec::new();
    for g in 0..world.goods.len() {
        let mut places: Vec<Place> = Vec::new();
        for &i in &s.industries {
            if world.industries[i].markets[g].is_some() {
                places.push(Place::Industry(i));
            }
        }
        for &t in &s.towns {
            if world.towns[t].markets[g].is_some() {
                places.push(Place::Town(t));
            }
        }
        if !places.is_empty() {
            out.push((g, places));
        }
    }
    out
}

fn draw_window(ui: &mut Ui, win: &Win, world: &World, tool: Tool, range: ChartRange, graph: &[(Place, usize)]) -> i32 {
    let id = win.id;
    let r = win.rect;
    let mut max_scroll = 0;
    match win.kind {
        WinKind::Vehicles => {
            let inner = ui.window_frame(id, r, COMPANY_COLOUR, "Trucks");
            let list = inner.shrink(PAD);
            let live: Vec<usize> = world.live_vehicles().map(|(i, _)| i).collect();
            max_scroll = ui.list(list, COMPANY_COLOUR, live.len(), win.scroll, |ui, k, row| {
                let i = live[k];
                let v = &world.vehicles[i];
                if ui.hovered(row) {
                    ui.row_highlight(row, COMPANY_COLOUR);
                }
                ui.label(row.x + 2, row.y + 1, &v.name);
                ui.label(row.x + 60, row.y + 1, state_text(v.state));
                let cargo = v.cargo.map_or("empty".to_string(), |(g, q)| format!("{:.0} {}", q, world.goods[g].name));
                ui.label(row.x + 120, row.y + 1, &cargo);
                let colour = if v.profit >= 0.0 { TextColour::DarkGreen } else { TextColour::Red };
                let p = money(v.profit);
                ui.c.text_right(row.right() - 6, row.y + 1, &p, colour);
                ui.hit(row, custom_action(Custom::Open(WinKind::Vehicle(i))));
            });
        }
        WinKind::Vehicle(vid) => {
            let Some(v) = world.vehicles.get(vid).filter(|v| !v.sold) else { return 0 };
            let inner = ui.window_frame(id, r, COMPANY_COLOUR, &v.name);
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            let dest = v.current_order().map(|o| format!(" to {}", world.stations[o.station].name)).unwrap_or_default();
            ui.label(x, y, &format!("{}{}", state_text(v.state), dest));
            y += ROW_H;
            let cargo = v.cargo.map_or("Cargo: empty".to_string(), |(g, q)| format!("Cargo: {:.1} of {:.0} {}", q, v.capacity, world.goods[g].name));
            ui.label(x, y, &cargo);
            if v.wait_days > 0 {
                ui.label(x + 170, y, &format!("waited {} days", v.wait_days));
            }
            y += ROW_H;
            ui.c.text_clipped(Rect::new(x, y, inner.w - 2 * PAD, ROW_H), &why_waiting(world, v), TextColour::Yellow);
            y += ROW_H;
            ui.label(x, y, &format!("Profit: {}  Running: {}/day", money(v.profit), money(v.running_cost)));
            y += ROW_H;
            let estimates = order_estimates(world, v);
            for k in 0..2 {
                match estimates.get(k) {
                    Some(e) => {
                        let colour = if e.per_trip >= 0.0 { TextColour::Green } else { TextColour::Orange };
                        ui.c.text_clipped(Rect::new(x, y, inner.w - 2 * PAD, ROW_H), &describe(world, e, false), colour);
                    }
                    None if k == 0 => {
                        ui.label_colour(x, y, "No load and unload pair to estimate", TextColour::Grey);
                    }
                    None => {}
                }
                y += ROW_H;
            }
            ui.label(x, y, "Orders (click one to remove):");
            y += ROW_H;
            let list = Rect::new(x, y, inner.w - 2 * PAD, 6 * ROW_H + 2);
            ui.list(list, COMPANY_COLOUR, v.orders.len(), 0, |ui, i, row| {
                let o = v.orders[i];
                if ui.hovered(row) {
                    ui.row_highlight(row, COMPANY_COLOUR);
                }
                let mark = if i == v.order_idx { ">" } else { " " };
                let text = match o.kind {
                    OrderKind::Load(g) => format!("{mark} {}. Load {} at {}", i + 1, world.goods[g].name, world.stations[o.station].name),
                    OrderKind::Unload(g) => format!("{mark} {}. Unload {} at {}", i + 1, world.goods[g].name, world.stations[o.station].name),
                };
                ui.label(row.x + 2, row.y + 1, &text);
                ui.hit(row, custom_action(Custom::OrderRemove(vid, i)));
            });
            y = list.bottom() + PAD;
            let bw = (inner.w - 2 * PAD - 40) / 3;
            ui.label(x, y + 2, "Load");
            for (gi, g) in world.goods.iter().enumerate() {
                let kind = OrderKind::Load(gi);
                let pressed = tool == Tool::OrderPick { vehicle: vid, kind };
                ui.button(Rect::new(x + 40 + gi as i32 * bw, y, bw, BUTTON_H), &g.name, COMPANY_COLOUR, pressed, custom_action(Custom::OrderPick(vid, kind)));
            }
            y += BUTTON_H + 2;
            ui.label(x, y + 2, "Unload");
            for (gi, g) in world.goods.iter().enumerate() {
                let kind = OrderKind::Unload(gi);
                let pressed = tool == Tool::OrderPick { vehicle: vid, kind };
                ui.button(Rect::new(x + 40 + gi as i32 * bw, y, bw, BUTTON_H), &g.name, COMPANY_COLOUR, pressed, custom_action(Custom::OrderPick(vid, kind)));
            }
            y += BUTTON_H + PAD;
            let third = (inner.w - 4 * PAD) / 3;
            ui.button(Rect::new(x, y, third, BUTTON_H), "Centre view", COMPANY_COLOUR, false, custom_action(Custom::Centre(v.pos)));
            ui.button(Rect::new(x + third + PAD, y, third, BUTTON_H), "Clear orders", COMPANY_COLOUR, false, custom_action(Custom::OrdersClear(vid)));
            let sell = format!("Sell {}", money(v.value(world.day)));
            ui.button(Rect::new(x + 2 * (third + PAD), y, third, BUTTON_H), &sell, COMPANY_COLOUR, false, custom_action(Custom::Sell(vid)));
        }
        WinKind::Station(sid) => {
            let Some(s) = world.stations.get(sid) else { return 0 };
            let inner = ui.window_frame(id, r, COMPANY_COLOUR, &s.name);
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            let mut served: Vec<String> = s.towns.iter().map(|&t| world.towns[t].name.clone()).collect();
            served.extend(s.industries.iter().map(|&i| world.industries[i].name.clone()));
            let served = if served.is_empty() { "nothing".to_string() } else { served.join(", ") };
            ui.c.text_clipped(Rect::new(x, y, inner.w - 2 * PAD, FONT_HEIGHT), &format!("Serves: {served}"), TextColour::Black);
            y += ROW_H;
            ui.label(x, y, "Market here (price per unit, stock/target):");
            y += ROW_H;
            let rows = station_rows(world, sid);
            let list = Rect::new(x, y, inner.w - 2 * PAD, 8 * ROW_H + 2);
            ui.list(list, COMPANY_COLOUR, rows.len(), win.scroll, |ui, i, row| {
                let (text, colour) = &rows[i];
                ui.label_colour(row.x + 2, row.y + 1, text, *colour);
            });
            y = list.bottom() + PAD;
            let w = inner.w - 2 * PAD;
            for (g, places) in station_goods(world, sid) {
                let good = &world.goods[g];
                let mut lx = ui.label(x, y, &format!("{}:", good.name)) + 6;
                let series: Vec<Series> = places
                    .iter()
                    .enumerate()
                    .map(|(k, &p)| Series { data: &world.market(p, g).unwrap().history, colour: SERIES_COLOURS[k % SERIES_COLOURS.len()] })
                    .collect();
                for (k, &p) in places.iter().enumerate() {
                    let text = format!("{} {}", if world.place_sells(p, g) { "sells" } else { "buys" }, world.place_name(p));
                    let tw = ui.c.text_width(&text);
                    ui.c.fill_rect_rgb(Rect::new(lx, y + 2, 6, 6), SERIES_COLOURS[k % SERIES_COLOURS.len()]);
                    ui.label(lx + 8, y, &text);
                    ui.hit(Rect::new(lx, y, tw + 8, ROW_H), custom_action(Custom::ToggleGraph(p, g)));
                    lx += tw + 14;
                }
                let r = Rect::new(x, y + ROW_H, w, CHART_H);
                ui.chart(r, COMPANY_COLOUR, &series, good.base_price, range.samples());
                y = r.bottom() + PAD;
            }
            range_buttons(ui, x, y, range, COMPANY_COLOUR);
            y += BUTTON_H + PAD;
            let half = (inner.w - 3 * PAD) / 2;
            ui.button(Rect::new(x, y, half, BUTTON_H), "Centre view", COMPANY_COLOUR, false, custom_action(Custom::Centre(s.pos)));
            ui.button(Rect::new(x + half + PAD, y, half, BUTTON_H), &format!("Buy truck ({})", money(TRUCK_COST)), COMPANY_COLOUR, false, custom_action(Custom::BuyTruck(sid)));
        }
        WinKind::Industry(iid) => {
            let Some(ind) = world.industries.get(iid) else { return 0 };
            let inner = ui.window_frame(id, r, Colour::Cream, &ind.name);
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            ui.label(x, y, &format!("{}  scale {:.2}", ind.kind.label(), ind.scale));
            y += ROW_H;
            let status = if ind.strike_days > 0 {
                format!("On strike for {} more days", ind.strike_days)
            } else if ind.produced_today {
                "Producing".to_string()
            } else {
                "Idle today".to_string()
            };
            ui.label(x, y, &status);
            y += ROW_H;
            ui.label(x, y, "Markets:");
            y += ROW_H;
            let rows = market_rows(world, &ind.markets, |g| if ind.sells(g) { "sells" } else { "buys" });
            let list = Rect::new(x, y, inner.w - 2 * PAD, 3 * ROW_H + 2);
            ui.list(list, Colour::Cream, rows.len(), 0, |ui, i, row| {
                ui.label(row.x + 2, row.y + 1, &rows[i]);
            });
            y = list.bottom() + PAD;
            for g in 0..world.goods.len() {
                let graphed = graph.contains(&(Place::Industry(iid), g));
                y = market_chart(ui, x, y, inner.w - 2 * PAD, Colour::Cream, world, Place::Industry(iid), g, range, graphed);
            }
            range_buttons(ui, x, y, range, Colour::Cream);
            y += BUTTON_H + PAD;
            ui.button(Rect::new(x, y, 100, BUTTON_H), "Centre view", Colour::Cream, false, custom_action(Custom::Centre(ind.pos)));
        }
        WinKind::Town(tid) => {
            let Some(t) = world.towns.get(tid) else { return 0 };
            let inner = ui.window_frame(id, r, Colour::Brown, &t.name);
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            ui.label(x, y, &format!("Population: {}", t.population.round() as i64));
            y += ROW_H;
            ui.label(x, y, &format!("Supplied: {:.0}% of demand", t.supply_ratio * 100.0));
            y += ROW_H;
            ui.label(x, y, "Markets:");
            y += ROW_H;
            let rows = market_rows(world, &t.markets, |_| "buys");
            let list = Rect::new(x, y, inner.w - 2 * PAD, 2 * ROW_H + 2);
            ui.list(list, Colour::Brown, rows.len(), 0, |ui, i, row| {
                ui.label(row.x + 2, row.y + 1, &rows[i]);
            });
            y = list.bottom() + PAD;
            for g in 0..world.goods.len() {
                let graphed = graph.contains(&(Place::Town(tid), g));
                y = market_chart(ui, x, y, inner.w - 2 * PAD, Colour::Brown, world, Place::Town(tid), g, range, graphed);
            }
            range_buttons(ui, x, y, range, Colour::Brown);
            y += BUTTON_H + PAD;
            ui.button(Rect::new(x, y, 100, BUTTON_H), "Centre view", Colour::Brown, false, custom_action(Custom::Centre(t.pos)));
        }
        WinKind::Towns => {
            let inner = ui.window_frame(id, r, Colour::Brown, "Towns");
            let list = inner.shrink(PAD);
            max_scroll = ui.list(list, Colour::Brown, world.towns.len(), win.scroll, |ui, i, row| {
                let t = &world.towns[i];
                if ui.hovered(row) {
                    ui.row_highlight(row, Colour::Brown);
                }
                ui.label(row.x + 2, row.y + 1, &t.name);
                ui.label(row.x + 110, row.y + 1, &format!("pop {}", t.population.round() as i64));
                ui.label(row.x + 190, row.y + 1, &format!("{:.0}% supplied", t.supply_ratio * 100.0));
                ui.hit(row, custom_action(Custom::Open(WinKind::Town(i))));
            });
        }
        WinKind::Industries => {
            let inner = ui.window_frame(id, r, Colour::Cream, "Industries");
            let list = inner.shrink(PAD);
            max_scroll = ui.list(list, Colour::Cream, world.industries.len(), win.scroll, |ui, i, row| {
                let ind = &world.industries[i];
                if ui.hovered(row) {
                    ui.row_highlight(row, Colour::Cream);
                }
                ui.label(row.x + 2, row.y + 1, &ind.name);
                ui.label(row.x + 170, row.y + 1, &format!("scale {:.2}", ind.scale));
                let summary: Vec<String> = ind
                    .outputs
                    .iter()
                    .map(|&(g, _)| format!("{} {:.0}", world.goods[g].name, ind.markets[g].as_ref().unwrap().price(&world.goods[g])))
                    .chain(ind.inputs.iter().map(|&(g, _)| format!("buys {} {:.0}", world.goods[g].name, ind.markets[g].as_ref().unwrap().price(&world.goods[g]))))
                    .collect();
                ui.label(row.x + 240, row.y + 1, &summary.join(", "));
                ui.hit(row, custom_action(Custom::Open(WinKind::Industry(i))));
            });
        }
        WinKind::Stations => {
            let inner = ui.window_frame(id, r, COMPANY_COLOUR, "Stations");
            let list = inner.shrink(PAD);
            max_scroll = ui.list(list, COMPANY_COLOUR, world.stations.len(), win.scroll, |ui, i, row| {
                let s = &world.stations[i];
                if ui.hovered(row) {
                    ui.row_highlight(row, COMPANY_COLOUR);
                }
                ui.label(row.x + 2, row.y + 1, &format!("S{i} {}", s.name));
                ui.hit(row, custom_action(Custom::Open(WinKind::Station(i))));
            });
        }
        WinKind::Finances => {
            let inner = ui.window_frame(id, r, COMPANY_COLOUR, &format!("{} Finances", world.company.name));
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            let c = &world.company;
            ui.label(x, y, "Last twelve months:");
            y += ROW_H;
            let totals = c.totals_since(world.day.saturating_sub(DAYS_PER_YEAR));
            let cats = [
                LedgerCategory::CargoSold,
                LedgerCategory::CargoBought,
                LedgerCategory::Running,
                LedgerCategory::Interest,
                LedgerCategory::Construction,
                LedgerCategory::Vehicles,
                LedgerCategory::Loan,
            ];
            let mut net = 0.0;
            for cat in cats {
                let v = totals.get(&cat).copied().unwrap_or(0.0);
                if cat != LedgerCategory::Loan {
                    net += v;
                }
                ui.label(x + 8, y, &cat.to_string());
                let colour = if v < 0.0 { TextColour::Red } else { TextColour::DarkGreen };
                ui.c.text_right(inner.right() - PAD - 4, y, &money(v), colour);
                y += ROW_H;
            }
            ui.label(x + 8, y, "operating result");
            ui.c.text_right(inner.right() - PAD - 4, y, &money(net), if net < 0.0 { TextColour::Red } else { TextColour::DarkGreen });
            y += ROW_H + 2;
            ui.label(x, y, &format!("Cash {}   Loan {} at {:.0}%   Net worth {}", money(c.cash), money(c.loan), c.interest_rate * 100.0, money(c.net_worth())));
            y += ROW_H;
            let half = (inner.w - 3 * PAD) / 2;
            ui.button(Rect::new(x, y, half, BUTTON_H), "Borrow 10,000", COMPANY_COLOUR, false, custom_action(Custom::Borrow));
            ui.button(Rect::new(x + half + PAD, y, half, BUTTON_H), "Repay 10,000", COMPANY_COLOUR, false, custom_action(Custom::Repay));
        }
        WinKind::Prices => {
            let inner = ui.window_frame(id, r, Colour::Grey, "Prices");
            let x = inner.x + PAD;
            let y = inner.y + PAD;
            ui.label(x, y, "place                     good    side   price   stock/target   (click to graph)");
            let rows = world.price_table();
            let list = Rect::new(x, y + ROW_H, inner.w - 2 * PAD, 18 * ROW_H + 2);
            max_scroll = ui.list(list, Colour::Grey, rows.len(), win.scroll, |ui, i, row| {
                let p = &rows[i];
                if graph.contains(&(p.place_id, p.good)) {
                    ui.row_highlight(row, Colour::Grey);
                } else if ui.hovered(row) {
                    ui.row_highlight(row, Colour::Grey);
                }
                ui.hit(row, custom_action(Custom::ToggleGraph(p.place_id, p.good)));
                ui.label(row.x + 2, row.y + 1, &p.place);
                ui.label(row.x + 150, row.y + 1, &world.goods[p.good].name);
                let (side, colour) = match p.side {
                    Side::Sells => ("sells", TextColour::DarkGreen),
                    Side::Buys => ("buys", TextColour::Blue),
                };
                ui.label_colour(row.x + 195, row.y + 1, side, colour);
                ui.c.text_right(row.x + 265, row.y + 1, &format!("{:.1}", p.price), TextColour::Black);
                ui.label(row.x + 280, row.y + 1, &format!("{:.0}/{:.0}", p.inventory, p.target));
            });
        }
        WinKind::News => {
            let inner = ui.window_frame(id, r, Colour::Grey, "News");
            let list = inner.shrink(PAD);
            let n = world.news.len();
            max_scroll = ui.list(list, Colour::Grey, n, win.scroll, |ui, i, row| {
                let item = &world.news[n - 1 - i];
                let date = date_of(item.day);
                ui.label_colour(row.x + 2, row.y + 1, &date, TextColour::Grey);
                ui.label(row.x + 70, row.y + 1, &item.text);
            });
        }
        WinKind::Paper(idx) => {
            let Some(item) = world.news.get(idx) else { return 0 };
            ui.c.frame(r, Colour::White, false, false, false);
            let inner = r.shrink(2);
            ui.c.fill_rect(inner, 15);
            let masthead = "FREIGHTLINE GAZETTE";
            ui.c.text_centred(inner, inner.y + 4, masthead, TextColour::Black);
            let line = Rect::new(inner.x + 8, inner.y + 16, inner.w - 16, 1);
            ui.c.fill_rect(line, 1);
            ui.c.text_centred(inner, inner.y + 20, &date_of(item.day), TextColour::Grey);
            ui.c.text_centred(inner, inner.y + 36, &item.text, TextColour::Black);
            ui.c.text_centred(inner, inner.y + 54, "(click to dismiss)", TextColour::Grey);
            ui.hit(r, Action::Close(id));
        }
        WinKind::Graph => {
            let inner = ui.window_frame(id, r, Colour::Grey, "Price graph");
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            let w = inner.w - 2 * PAD;
            let chart = Rect::new(x, y, w, 160);
            let series: Vec<Series> = graph
                .iter()
                .enumerate()
                .filter_map(|(k, &(p, g))| world.market(p, g).map(|m| Series { data: &m.history, colour: SERIES_COLOURS[k % SERIES_COLOURS.len()] }))
                .collect();
            let base = graph.first().map_or(0.0, |&(_, g)| world.goods[g].base_price);
            ui.chart(chart, Colour::Grey, &series, base, range.samples());
            y = chart.bottom() + PAD;
            range_buttons(ui, x, y, range, Colour::Grey);
            ui.c.text_right(inner.right() - PAD, y + 2, "dotted line: base price of the first market", TextColour::Grey);
            y += BUTTON_H + PAD;
            ui.label(x, y, if graph.is_empty() { "Click a row in Prices, or a market in a town, industry or station window" } else { "Markets (click one to remove):" });
            y += ROW_H;
            let list = Rect::new(x, y, w, 6 * ROW_H + 2);
            ui.list(list, Colour::Grey, graph.len(), win.scroll, |ui, i, row| {
                let (p, g) = graph[i];
                if ui.hovered(row) {
                    ui.row_highlight(row, Colour::Grey);
                }
                ui.c.fill_rect_rgb(Rect::new(row.x + 3, row.y + 3, 6, 6), SERIES_COLOURS[i % SERIES_COLOURS.len()]);
                let price = world.market(p, g).map_or(0.0, |m| m.price(&world.goods[g]));
                let verb = if world.place_sells(p, g) { "sells" } else { "buys" };
                ui.label(row.x + 14, row.y + 1, &format!("{} {verb} {} at {:.1}", world.place_name(p), world.goods[g].name, price));
                ui.hit(row, custom_action(Custom::ToggleGraph(p, g)));
            });
            y = list.bottom() + PAD;
            ui.button(Rect::new(x, y, 100, BUTTON_H), "Clear", Colour::Grey, false, custom_action(Custom::ClearGraph));
        }
        WinKind::Help => {
            let inner = ui.window_frame(id, r, Colour::Grey, "Help");
            let x = inner.x + PAD;
            let mut y = inner.y + PAD;
            let lines = [
                "Left click: open the window of what you clicked",
                "Right drag: scroll the map     Wheel: zoom",
                "Space: pause     1 / 2 / 3: normal, fast, fastest",
                "R: road tool. Click the start tile, then the end tile.",
                "B: bulldozer. Click two corners; road between them goes.",
                "S: station tool. Click a tile; it serves 4 tiles around.",
                "T: buy a truck at the station you click (6,000).",
                "Sell in the truck window: value falls to 0 over 10 years.",
                "Trucks need orders: open the truck, pick Load or Unload",
                "for a good, then click the station.",
                "A truck only buys what it can sell at a 20% margin at",
                "its next unload stop, and waits for a full load.",
                "V trucks   F finances   P prices   G price graph   Esc cancel / close",
                "O: price overlay on the map. Click a price row to graph it.",
                "Build roads and stations; watch the prices window.",
                "Cheap here and dear there is a route.",
                "Repay the loan early; 6% on 150,000 is 9,000 a year.",
            ];
            for l in lines {
                ui.label(x, y, l);
                y += ROW_H;
            }
        }
    }
    max_scroll
}

fn order_estimates(world: &World, v: &freightline_sim::vehicle::Vehicle) -> Vec<crate::estimate::Estimate> {
    let mut out = Vec::new();
    for (i, o) in v.orders.iter().enumerate() {
        let OrderKind::Load(g) = o.kind else { continue };
        let n = v.orders.len();
        let Some(to) = (1..n).map(|k| v.orders[(i + k) % n]).find(|u| u.kind == OrderKind::Unload(g)).map(|u| u.station) else { continue };
        let a = world.stations[o.station].pos;
        let b = world.stations[to].pos;
        let leg = world.map.road_route(a, b).map_or(a.manhattan(b) as usize, |p| p.len() - 1);
        if let Some(e) = estimate(world, o.station, to, g, leg, v.capacity, v.speed, v.running_cost) {
            out.push(e);
        }
    }
    out
}

fn why_waiting(world: &World, v: &freightline_sim::vehicle::Vehicle) -> String {
    match (v.state, v.current_order()) {
        (VehicleState::Waiting, Some(Order { station, kind: OrderKind::Load(g) })) => {
            let good = &world.goods[g].name;
            let Some(ask) = world.best_ask(station, g) else { return format!("Nothing here sells {good}") };
            let next = v.next_unload_of(g);
            let Some(bid) = next.and_then(|s| world.best_bid(s, g)) else {
                return format!("No unload stop buys {good}, so it buys at any price ({ask:.1})");
            };
            let limit = bid * (1.0 - MIN_MARGIN);
            let there = &world.stations[next.unwrap()].name;
            if ask >= limit {
                format!("Won't buy: {good} asks {ask:.1}, {there} bids {bid:.1}, needs under {limit:.1}")
            } else {
                format!("Filling: {good} asks {ask:.1}, under the {limit:.1} limit; leaves full or on day {MAX_WAIT_DAYS}")
            }
        }
        (VehicleState::NoRoute, Some(o)) => format!("No road from here to {}", world.stations[o.station].name),
        (VehicleState::Idle, None) => "No orders".to_string(),
        (VehicleState::Travelling, Some(o)) => format!("On the road to {}", world.stations[o.station].name),
        _ => String::new(),
    }
}

fn state_text(s: VehicleState) -> &'static str {
    match s {
        VehicleState::Idle => "Idle",
        VehicleState::Travelling => "Travelling",
        VehicleState::Waiting => "Loading",
        VehicleState::NoRoute => "No route",
    }
}

fn date_of(day: u32) -> String {
    let year = freightline_sim::world::START_YEAR + (day / DAYS_PER_YEAR) as i32;
    let month = (day % DAYS_PER_YEAR) / freightline_sim::world::DAYS_PER_MONTH + 1;
    let dom = day % freightline_sim::world::DAYS_PER_MONTH + 1;
    format!("{year:04}-{month:02}-{dom:02}")
}

fn market_rows<F: Fn(usize) -> &'static str>(world: &World, markets: &[Option<freightline_sim::market::Market>], side: F) -> Vec<String> {
    markets
        .iter()
        .enumerate()
        .filter_map(|(g, m)| m.as_ref().map(|m| format!("{} {} at {:.1}   stock {:.0} / {:.0}", side(g), world.goods[g].name, m.price(&world.goods[g]), m.inventory, m.target)))
        .collect()
}

fn station_rows(world: &World, sid: usize) -> Vec<(String, TextColour)> {
    let s = &world.stations[sid];
    let mut rows = Vec::new();
    for (g, good) in world.goods.iter().enumerate() {
        for &i in &s.industries {
            let ind = &world.industries[i];
            if ind.sells(g) {
                let m = ind.markets[g].as_ref().unwrap();
                rows.push((format!("{} for sale at {:.1} ({}, {:.0}/{:.0})", good.name, m.price(good), ind.name, m.inventory, m.target), TextColour::DarkGreen));
            }
        }
        for &t in &s.towns {
            if let Some(m) = &world.towns[t].markets[g] {
                rows.push((format!("{} wanted at {:.1} ({}, {:.0}/{:.0})", good.name, m.price(good), world.towns[t].name, m.inventory, m.target), TextColour::Blue));
            }
        }
        for &i in &s.industries {
            let ind = &world.industries[i];
            if ind.buys(g) {
                let m = ind.markets[g].as_ref().unwrap();
                rows.push((format!("{} wanted at {:.1} ({}, {:.0}/{:.0})", good.name, m.price(good), ind.name, m.inventory, m.target), TextColour::Blue));
            }
        }
    }
    if rows.is_empty() {
        rows.push(("Nothing traded within 4 tiles".to_string(), TextColour::Grey));
    }
    rows
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::grf::SpriteSet;
    use crate::palette::Palette;
    use crate::view::tile_origin;
    use freightline_sim::gen::generate;
    use freightline_sim::industry::IndustryKind;
    use std::path::Path;

    fn sprites() -> SpriteSet {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/opengfx/ogfx1_base.grf");
        SpriteSet::load(&[&base]).unwrap()
    }

    fn screen_of(app: &App, p: Pos) -> (i32, i32) {
        let (wx, wy) = tile_origin(p);
        app.view.to_screen(wx, wy + 16, app.viewport())
    }

    fn click_tile(app: &mut App, p: Pos) {
        let vp = app.viewport();
        app.view.centre_on(p, vp);
        let (x, y) = screen_of(app, p);
        app.mouse_move(x, y);
        app.mouse_down(x, y, false);
        app.mouse_up(false);
    }

    fn click_button(app: &mut App, c: &mut Canvas, label_action: &Action) {
        app.render(c);
        let hit = app.hits.iter().rev().find(|h| &h.action == label_action).expect("button present");
        let (x, y) = (hit.rect.x + 2, hit.rect.y + 2);
        app.mouse_move(x, y);
        app.mouse_down(x, y, false);
        app.mouse_up(false);
    }

    #[test]
    fn a_route_can_be_built_with_the_mouse() {
        let set = sprites();
        let pal = Palette::new(&set);
        let world = generate(5, 64, 48, 6);
        let mut app = App::new(world, (1280, 800));
        let mut c = Canvas::new(1280, 800, &set, &pal);
        let (farm_pos, town_pos) = {
            let w = &app.world;
            let farms = w.industries.iter().filter(|i| i.kind == IndustryKind::Farm);
            farms.flat_map(|f| w.towns.iter().map(move |t| (f.pos, t.pos))).min_by_key(|(f, t)| f.manhattan(*t)).unwrap()
        };
        let s_farm = app.world.map.nearest_buildable(farm_pos, 2).unwrap();
        let s_town = app.world.map.nearest_buildable(town_pos, 2).unwrap();
        assert_eq!(app.view.tile_at(screen_of(&app, s_farm).0, screen_of(&app, s_farm).1, app.viewport(), &app.world), Some(s_farm));

        app.key("s");
        click_tile(&mut app, s_farm);
        click_tile(&mut app, s_town);
        assert_eq!(app.world.stations.len(), 2, "two stations built by clicking");
        assert!(app.world.stations[0].industries.iter().any(|&i| app.world.industries[i].kind == IndustryKind::Farm));

        app.key("r");
        click_tile(&mut app, s_farm);
        click_tile(&mut app, s_town);
        assert!(app.world.map.road_route(s_farm, s_town).is_some(), "road connects the stations");

        app.key("t");
        click_tile(&mut app, s_farm);
        assert_eq!(app.world.vehicles.len(), 1, "truck bought by clicking the station");
        assert!(app.wins.iter().any(|w| w.kind == WinKind::Vehicle(0)), "vehicle window opened");

        let grain = freightline_sim::goods::GRAIN;
        click_button(&mut app, &mut c, &custom_action(Custom::OrderPick(0, OrderKind::Load(grain))));
        assert_eq!(app.tool, Tool::OrderPick { vehicle: 0, kind: OrderKind::Load(grain) });
        click_tile(&mut app, s_farm);
        click_button(&mut app, &mut c, &custom_action(Custom::OrderPick(0, OrderKind::Unload(grain))));
        click_tile(&mut app, s_town);
        assert_eq!(app.world.vehicles[0].orders.len(), 2);

        app.key("3");
        let mut guard = 0;
        while app.world.day < 360 && guard < 10_000 {
            app.advance(0.1);
            app.render(&mut c);
            guard += 1;
        }
        assert!(app.world.day >= 360);
        assert!(app.world.vehicles[0].profit > 0.0, "truck profit {}", app.world.vehicles[0].profit);
        app.render(&mut c);
    }

    #[test]
    fn a_route_can_be_unwound_with_the_mouse() {
        let set = sprites();
        let pal = Palette::new(&set);
        let mut app = App::new(generate(5, 64, 48, 6), (1280, 800));
        let mut c = Canvas::new(1280, 800, &set, &pal);
        let (farm_pos, town_pos) = {
            let w = &app.world;
            let farms = w.industries.iter().filter(|i| i.kind == IndustryKind::Farm);
            farms.flat_map(|f| w.towns.iter().map(move |t| (f.pos, t.pos))).min_by_key(|(f, t)| f.manhattan(*t)).unwrap()
        };
        let s_farm = app.world.map.nearest_buildable(farm_pos, 2).unwrap();
        let s_town = app.world.map.nearest_buildable(town_pos, 2).unwrap();
        app.world.apply(Command::BuildStation { pos: s_farm, name: "Farm".into() }).unwrap();
        app.world.apply(Command::BuildStation { pos: s_town, name: "Town".into() }).unwrap();
        app.world.apply(Command::BuildRoad { from: s_farm, to: s_town }).unwrap();
        app.world.apply(Command::BuyTruck { station: 0 }).unwrap();
        let cash = app.world.company.cash;

        app.key("b");
        let path = app.world.map.road_route(s_farm, s_town).unwrap();
        let cut = path[1];
        click_tile(&mut app, cut);
        assert_eq!(app.tool, Tool::Bulldoze { start: Some(cut) });
        click_tile(&mut app, cut);
        assert!(!app.world.map.tile(cut).road, "road tile removed by two clicks");
        assert_eq!(app.tool, Tool::Bulldoze { start: None });
        assert!((cash - app.world.company.cash - ROAD_CLEAR_COST).abs() < 1e-6);
        click_tile(&mut app, s_farm);
        click_tile(&mut app, s_farm);
        assert!(app.world.map.tile(s_farm).road, "a station tile is not removed");
        assert!(app.toast.is_some(), "refusal shown as a toast");

        app.key("escape");
        app.open(WinKind::Vehicle(0));
        click_button(&mut app, &mut c, &custom_action(Custom::Sell(0)));
        assert!(app.world.vehicles[0].sold);
        assert!(app.wins.iter().all(|w| w.kind != WinKind::Vehicle(0)), "sold truck's window closed");
        app.key("v");
        app.render(&mut c);
        assert!(app.hits.iter().all(|h| h.action != custom_action(Custom::Open(WinKind::Vehicle(0)))), "sold truck not listed");
    }

    #[test]
    fn estimates_and_overlay_read_the_markets() {
        let set = sprites();
        let pal = Palette::new(&set);
        let mut app = App::new(generate(5, 64, 48, 6), (1280, 800));
        let mut c = Canvas::new(1280, 800, &set, &pal);
        let (farm_pos, town_pos) = {
            let w = &app.world;
            let farms = w.industries.iter().filter(|i| i.kind == IndustryKind::Farm);
            farms.flat_map(|f| w.towns.iter().map(move |t| (f.pos, t.pos))).min_by_key(|(f, t)| f.manhattan(*t)).unwrap()
        };
        let s_farm = app.world.map.nearest_buildable(farm_pos, 2).unwrap();
        let s_town = app.world.map.nearest_buildable(town_pos, 2).unwrap();
        app.world.apply(Command::BuildStation { pos: s_farm, name: "Farm".into() }).unwrap();
        app.world.apply(Command::BuildStation { pos: s_town, name: "Town".into() }).unwrap();
        app.world.run(60);
        let leg = app.world.map.plan_road(s_farm, s_town).unwrap().len() - 1;
        let best = best_between(&app.world, 0, 1, leg, TRUCK_CAPACITY, TRUCK_SPEED, TRUCK_RUNNING).expect("something to trade");
        assert_eq!((best.good, best.from, best.to), (freightline_sim::goods::GRAIN, 0, 1));
        assert!(best.per_trip > 0.0 && best.per_year > best.per_trip, "{best:?}");
        assert!(describe(&app.world, &best, true).contains("/yr"));

        app.tool = Tool::Road { start: Some(s_farm) };
        let vp = app.viewport();
        app.view.centre_on(s_town, vp);
        let (x, y) = screen_of(&app, s_town);
        app.mouse_move(x, y);
        let (_, _, hint) = app.highlight();
        assert!(hint.unwrap().contains("grain Farm > Town"), "road tool shows the estimate");

        app.world.apply(Command::BuildRoad { from: s_farm, to: s_town }).unwrap();
        app.world.apply(Command::BuyTruck { station: 0 }).unwrap();
        let grain = freightline_sim::goods::GRAIN;
        app.world
            .apply(Command::SetOrders {
                vehicle: 0,
                orders: vec![Order { station: 0, kind: OrderKind::Load(grain) }, Order { station: 1, kind: OrderKind::Unload(grain) }],
            })
            .unwrap();
        app.world.vehicles[0].capacity = 1000.0;
        app.world.tick();
        let v = &app.world.vehicles[0];
        assert_eq!(v.state, VehicleState::Waiting);
        let why = why_waiting(&app.world, v);
        assert!(why.starts_with("Filling") || why.starts_with("Won't buy"), "{why}");
        assert_eq!(order_estimates(&app.world, v).len(), 1);

        assert_eq!(app.overlay, None);
        app.key("o");
        assert_eq!(app.overlay, Some(0));
        app.open(WinKind::Vehicle(0));
        app.render(&mut c);
        for _ in 0..app.world.goods.len() {
            app.key("o");
        }
        assert_eq!(app.overlay, None);
    }

    #[test]
    fn price_history_is_charted_and_graphed() {
        let set = sprites();
        let pal = Palette::new(&set);
        let mut app = App::new(generate(1, 64, 40, 6), (1280, 800));
        let mut c = Canvas::new(1280, 800, &set, &pal);
        app.open(WinKind::Town(0));
        app.open(WinKind::Industry(0));
        app.render(&mut c);
        app.world.run(400);
        app.key("g");
        assert!(app.wins.iter().any(|w| w.kind == WinKind::Graph));
        let grain = freightline_sim::goods::GRAIN;
        click_button(&mut app, &mut c, &custom_action(Custom::ToggleGraph(Place::Town(0), grain)));
        assert_eq!(app.graph, vec![(Place::Town(0), grain)]);
        app.key("p");
        app.render(&mut c);
        let farm = app.world.industries.iter().position(|i| i.kind == IndustryKind::Farm).unwrap();
        click_button(&mut app, &mut c, &custom_action(Custom::ToggleGraph(Place::Industry(farm), grain)));
        assert_eq!(app.graph.len(), 2, "a prices row adds its market to the graph");
        for r in [ChartRange::Days60, ChartRange::Decade, ChartRange::Year] {
            click_button(&mut app, &mut c, &custom_action(Custom::SetRange(r)));
            assert_eq!(app.chart_range, r);
            app.render(&mut c);
        }
        click_button(&mut app, &mut c, &custom_action(Custom::ToggleGraph(Place::Town(0), grain)));
        assert_eq!(app.graph, vec![(Place::Industry(farm), grain)]);
        click_button(&mut app, &mut c, &custom_action(Custom::ClearGraph));
        assert!(app.graph.is_empty());
        app.render(&mut c);
    }

    #[test]
    fn windows_open_close_and_drag() {
        let set = sprites();
        let pal = Palette::new(&set);
        let mut app = App::new(generate(1, 64, 40, 6), (1280, 800));
        let mut c = Canvas::new(1280, 800, &set, &pal);
        app.key("f");
        app.key("v");
        app.key("p");
        assert_eq!(app.wins.len(), 3);
        app.render(&mut c);
        let finances = app.wins.iter().find(|w| w.kind == WinKind::Finances).unwrap().id;
        let before = app.wins.iter().find(|w| w.kind == WinKind::Finances).unwrap().rect;
        let drag = app.hits.iter().find(|h| h.action == Action::Drag(finances)).unwrap().rect;
        app.mouse_down(drag.x + 20, drag.y + 3, false);
        app.mouse_move(drag.x + 120, drag.y + 53);
        app.mouse_up(false);
        let moved = app.wins.iter().find(|w| w.kind == WinKind::Finances).unwrap().rect;
        assert_eq!((moved.x - before.x, moved.y - before.y), (100, 50));
        assert!(app.wins.last().unwrap().kind == WinKind::Finances, "clicked window comes to the front");
        app.render(&mut c);
        let close = app.hits.iter().find(|h| h.action == Action::Close(finances)).unwrap().rect;
        app.mouse_down(close.x + 3, close.y + 3, false);
        app.mouse_up(false);
        assert!(app.wins.iter().all(|w| w.kind != WinKind::Finances));
        app.key("escape");
        assert_eq!(app.wins.len(), 1);
    }
}
