use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use freightline_sim::command::{Command, ExternalEvent};
use freightline_sim::gen::generate;
use freightline_sim::goods::lookup;
use freightline_sim::report;
use freightline_sim::vehicle::{Order, OrderKind};
use freightline_sim::{Pos, World};
use std::fs::File;
use std::io::{self, BufRead, BufWriter, Write};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "freightline", about = "Headless transport economy sandbox")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    Play {
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[arg(long, default_value_t = 64)]
        width: i32,
        #[arg(long, default_value_t = 40)]
        height: i32,
        #[arg(long, default_value_t = 6)]
        towns: usize,
        #[arg(long)]
        script: Option<PathBuf>,
    },
    Sim {
        #[arg(long, default_value_t = 1)]
        seed: u64,
        #[arg(long, default_value_t = 64)]
        width: i32,
        #[arg(long, default_value_t = 40)]
        height: i32,
        #[arg(long, default_value_t = 6)]
        towns: usize,
        #[arg(long, default_value_t = 3600)]
        days: u32,
        #[arg(long)]
        csv: Option<PathBuf>,
        #[arg(long)]
        script: Option<PathBuf>,
    },
}

struct Session {
    world: World,
    csv: Option<BufWriter<File>>,
    last_news: usize,
}

impl Session {
    fn new(world: World) -> Self {
        Session { world, csv: None, last_news: 0 }
    }

    fn start_csv(&mut self, path: &str) -> Result<()> {
        let mut w = BufWriter::new(File::create(path).with_context(|| format!("creating {path}"))?);
        writeln!(w, "{}", report::series_header(&self.world).join(","))?;
        self.csv = Some(w);
        self.write_csv_row()?;
        Ok(())
    }

    fn write_csv_row(&mut self) -> Result<()> {
        if let Some(w) = &mut self.csv {
            let row: Vec<String> = report::series_row(&self.world).iter().map(|v| format!("{v:.2}")).collect();
            writeln!(w, "{}", row.join(","))?;
        }
        Ok(())
    }

    fn run_days(&mut self, days: u32) -> Result<()> {
        for _ in 0..days {
            self.world.tick();
            self.write_csv_row()?;
        }
        Ok(())
    }

    fn drain_news(&mut self) -> String {
        let fresh: Vec<String> = self.world.news[self.last_news..].iter().map(|n| format!("[day {}] {}", n.day, n.text)).collect();
        self.last_news = self.world.news.len();
        fresh.join("\n")
    }

    fn exec(&mut self, line: &str) -> Result<Option<String>> {
        let toks: Vec<&str> = line.split_whitespace().collect();
        let Some(&head) = toks.first() else { return Ok(None) };
        let out = match head {
            "help" => HELP.to_string(),
            "map" => report::map_ascii(&self.world),
            "towns" => report::towns(&self.world),
            "industries" => report::industries(&self.world),
            "stations" => report::stations(&self.world),
            "vehicles" => report::vehicles(&self.world),
            "prices" => report::prices(&self.world),
            "money" => report::finances(&self.world),
            "news" => report::news(&self.world, self.world.day.saturating_sub(360)),
            "digest" => serde_json::to_string_pretty(&self.world.digest())?,
            "date" => format!("day {} {}", self.world.day, self.world.date_string()),
            "road" => {
                let n = ints(&toks[1..], 4)?;
                self.apply(Command::BuildRoad { from: Pos::new(n[0], n[1]), to: Pos::new(n[2], n[3]) })?
            }
            "station" => {
                let n = ints(&toks[1..], 2)?;
                let name = toks.get(3..).map(|s| s.join(" ")).unwrap_or_default();
                self.apply(Command::BuildStation { pos: Pos::new(n[0], n[1]), name })?
            }
            "near" => {
                let target = parse_entity(&self.world, toks.get(1).copied().ok_or(anyhow!("usage: near T0|I3"))?)?;
                match self.world.map.nearest_buildable(target, 3) {
                    Some(p) => format!("nearest buildable tile is {p}"),
                    None => "nothing buildable nearby".into(),
                }
            }
            "bulldoze" => {
                let n = ints(&toks[1..], 2)?;
                let (x2, y2) = match ints(&toks[1..], 4) {
                    Ok(m) => (m[2], m[3]),
                    Err(_) => (n[0], n[1]),
                };
                self.apply(Command::RemoveRoad { from: Pos::new(n[0], n[1]), to: Pos::new(x2, y2) })?
            }
            "truck" => {
                let s = parse_id(toks.get(1).copied(), 'S')?;
                self.apply(Command::BuyTruck { station: s })?
            }
            "sell" => {
                let v = parse_id(toks.get(1).copied(), 'V')?;
                self.apply(Command::SellTruck { vehicle: v })?
            }
            "orders" => {
                let v = parse_id(toks.get(1).copied(), 'V')?;
                let mut orders = Vec::new();
                for spec in &toks[2..] {
                    orders.push(parse_order(&self.world, spec)?);
                }
                self.apply(Command::SetOrders { vehicle: v, orders })?
            }
            "run" => {
                let days: u32 = toks.get(1).unwrap_or(&"30").parse()?;
                self.run_days(days)?;
                let news = self.drain_news();
                let mut s = format!("day {} {}  cash {:.0}", self.world.day, self.world.date_string(), self.world.company.cash);
                if !news.is_empty() {
                    s.push('\n');
                    s.push_str(&news);
                }
                s
            }
            "strike" => {
                let i = parse_id(toks.get(1).copied(), 'I')?;
                let days: u32 = toks.get(2).unwrap_or(&"30").parse()?;
                self.apply(Command::External(ExternalEvent::Strike { industry: i, days, headline: String::new() }))?
            }
            "shock" => {
                let good = parse_good(&self.world, toks.get(1).copied().ok_or(anyhow!("usage: shock GOOD FACTOR"))?)?;
                let factor: f64 = toks.get(2).ok_or(anyhow!("usage: shock GOOD FACTOR"))?.parse()?;
                self.apply(Command::External(ExternalEvent::DemandShock { good, factor, headline: String::new() }))?
            }
            "headline" => {
                let text = toks[1..].join(" ");
                self.apply(Command::External(ExternalEvent::Headline { text }))?
            }
            "borrow" => self.apply(Command::Borrow { amount: toks.get(1).ok_or(anyhow!("amount"))?.parse()? })?,
            "repay" => self.apply(Command::Repay { amount: toks.get(1).ok_or(anyhow!("amount"))?.parse()? })?,
            "csv" => {
                let path = toks.get(1).ok_or(anyhow!("usage: csv FILE"))?;
                self.start_csv(path)?;
                format!("recording prices to {path}")
            }
            "save" => {
                let path = toks.get(1).ok_or(anyhow!("usage: save FILE"))?;
                std::fs::write(path, self.world.to_json())?;
                format!("saved to {path}")
            }
            "load" => {
                let path = toks.get(1).ok_or(anyhow!("usage: load FILE"))?;
                self.world = World::from_json(&std::fs::read_to_string(path)?).map_err(|e| anyhow!(e))?;
                self.last_news = self.world.news.len();
                format!("loaded {path}, day {}", self.world.day)
            }
            "quit" | "exit" => return Err(anyhow!("quit")),
            other => bail!("unknown command '{other}', try help"),
        };
        Ok(Some(out))
    }

    fn apply(&mut self, cmd: Command) -> Result<String> {
        self.world.apply(cmd).map_err(|e| anyhow!(e))
    }
}

const HELP: &str = "\
map | towns | industries | stations | vehicles | prices | money | news | date | digest
near T0|I3                  nearest buildable tile to a town or industry
road X1 Y1 X2 Y2            build road along the cheapest route
bulldoze X1 Y1 [X2 Y2]      remove road in that rectangle, 20 a tile
station X Y [name]          build a road station (catchment 4 tiles)
truck S0                    buy a truck at a station
sell V0                     sell a truck at its depreciated value
orders V0 load:S0:grain unload:S1:grain ...
run [days]                  advance the simulation
strike I2 [days]            external event: strike at an industry
shock grain 1.5             external event: multiply demand for a good
headline text               external event: just news
borrow N | repay N
csv FILE                    record daily prices and populations to a CSV
save FILE | load FILE
quit";

fn ints(toks: &[&str], n: usize) -> Result<Vec<i32>> {
    if toks.len() < n {
        bail!("expected {n} numbers");
    }
    toks[..n].iter().map(|t| t.parse::<i32>().map_err(|e| anyhow!("{t}: {e}"))).collect()
}

fn parse_id(tok: Option<&str>, prefix: char) -> Result<usize> {
    let tok = tok.ok_or_else(|| anyhow!("expected an id like {prefix}0"))?;
    let digits = tok.strip_prefix(prefix).or_else(|| tok.strip_prefix(prefix.to_ascii_lowercase())).unwrap_or(tok);
    digits.parse().map_err(|_| anyhow!("bad id '{tok}'"))
}

fn parse_entity(w: &World, tok: &str) -> Result<Pos> {
    if tok.starts_with('T') || tok.starts_with('t') {
        let id = parse_id(Some(tok), 'T')?;
        return w.towns.get(id).map(|t| t.pos).ok_or(anyhow!("no town {tok}"));
    }
    if tok.starts_with('I') || tok.starts_with('i') {
        let id = parse_id(Some(tok), 'I')?;
        return w.industries.get(id).map(|i| i.pos).ok_or(anyhow!("no industry {tok}"));
    }
    bail!("expected T<n> or I<n>")
}

fn parse_good(w: &World, tok: &str) -> Result<usize> {
    if let Ok(n) = tok.parse::<usize>() {
        return Ok(n);
    }
    lookup(&w.goods, tok).ok_or(anyhow!("unknown good '{tok}'"))
}

fn parse_order(w: &World, spec: &str) -> Result<Order> {
    let parts: Vec<&str> = spec.split(':').collect();
    if parts.len() != 3 {
        bail!("order must look like load:S0:grain");
    }
    let station = parse_id(Some(parts[1]), 'S')?;
    let good = parse_good(w, parts[2])?;
    let kind = match parts[0] {
        "load" => OrderKind::Load(good),
        "unload" => OrderKind::Unload(good),
        other => bail!("unknown order '{other}'"),
    };
    Ok(Order { station, kind })
}

fn run_script(session: &mut Session, path: &PathBuf, echo: bool) -> Result<()> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if echo {
            println!("> {line}");
        }
        match session.exec(line) {
            Ok(Some(out)) => {
                if echo {
                    println!("{out}");
                }
            }
            Ok(None) => {}
            Err(e) if e.to_string() == "quit" => return Ok(()),
            Err(e) => bail!("{}:{}: {e}", path.display(), n + 1),
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Play { seed, width, height, towns, script } => {
            let mut session = Session::new(generate(seed, width, height, towns));
            println!("{} seed {seed}. Type help.", session.world.company.name);
            if let Some(path) = script {
                run_script(&mut session, &path, true)?;
            }
            let stdin = io::stdin();
            let mut out = io::stdout();
            loop {
                print!("day {}> ", session.world.day);
                out.flush()?;
                let mut line = String::new();
                if stdin.lock().read_line(&mut line)? == 0 {
                    break;
                }
                match session.exec(line.trim()) {
                    Ok(Some(text)) => println!("{text}"),
                    Ok(None) => {}
                    Err(e) if e.to_string() == "quit" => break,
                    Err(e) => println!("error: {e}"),
                }
            }
            Ok(())
        }
        Cmd::Sim { seed, width, height, towns, days, csv, script } => {
            let mut session = Session::new(generate(seed, width, height, towns));
            if let Some(path) = &csv {
                session.start_csv(path.to_str().ok_or(anyhow!("bad path"))?)?;
            }
            if let Some(path) = script {
                run_script(&mut session, &path, false)?;
            }
            session.run_days(days)?;
            println!("{}", report::finances(&session.world));
            println!("{}", report::towns(&session.world));
            println!("{}", report::industries(&session.world));
            println!("{}", report::prices(&session.world));
            Ok(())
        }
    }
}
