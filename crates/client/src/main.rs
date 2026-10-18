mod app;
mod canvas;
mod estimate;
mod grf;
mod palette;
mod palette_data;
mod png_out;
mod ui;
mod view;

use anyhow::Result;
use app::{App, WinKind};
use canvas::{Canvas, Rect};
use clap::{Parser, Subcommand};
use freightline_sim::gen::generate;
use freightline_sim::World;
use grf::SpriteSet;
use palette::{Palette, TextColour};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

#[derive(Parser)]
#[command(name = "freightline-gui", about = "Freightline graphical client")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 64)]
    width: i32,
    #[arg(long, default_value_t = 40)]
    height: i32,
    #[arg(long, default_value_t = 6)]
    towns: usize,
    #[arg(long)]
    load: Option<PathBuf>,
    #[arg(long)]
    scale: Option<u32>,
    #[arg(long)]
    exit_after: Option<f64>,
}

#[derive(Subcommand)]
enum Cmd {
    Sheet {
        #[arg(long)]
        from: usize,
        #[arg(long)]
        to: usize,
        #[arg(long, default_value_t = 72)]
        cell: i32,
        #[arg(long)]
        out: PathBuf,
    },
    Shot {
        #[arg(long)]
        load: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 1280)]
        width: i32,
        #[arg(long, default_value_t = 800)]
        height: i32,
        #[arg(long, default_value_t = 0)]
        zoom: u8,
        #[arg(long)]
        town: Option<usize>,
        #[arg(long, default_value_t = 0.0)]
        frac: f64,
        #[arg(long, default_value = "")]
        open: String,
        #[arg(long)]
        mouse: Option<String>,
        #[arg(long)]
        overlay: Option<String>,
        #[arg(long)]
        road_between: Option<String>,
        #[arg(long)]
        graph: Option<String>,
    },
}

fn load_sprites() -> Result<SpriteSet> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/opengfx");
    let base = dir.join("ogfx1_base.grf");
    SpriteSet::load(&[&base]).map_err(anyhow::Error::msg)
}

fn load_world(load: &Option<PathBuf>, seed: u64, width: i32, height: i32, towns: usize) -> Result<World> {
    match load {
        Some(p) => World::from_json(&std::fs::read_to_string(p)?).map_err(anyhow::Error::msg),
        None => Ok(generate(seed, width, height, towns)),
    }
}

fn parse_open(spec: &str) -> Vec<WinKind> {
    spec.split(',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| {
            let (name, arg) = s.split_once(':').unwrap_or((s, "0"));
            let n: usize = arg.parse().unwrap_or(0);
            Some(match name {
                "vehicles" => WinKind::Vehicles,
                "vehicle" => WinKind::Vehicle(n),
                "station" => WinKind::Station(n),
                "industry" => WinKind::Industry(n),
                "town" => WinKind::Town(n),
                "towns" => WinKind::Towns,
                "industries" => WinKind::Industries,
                "stations" => WinKind::Stations,
                "finances" => WinKind::Finances,
                "prices" => WinKind::Prices,
                "news" => WinKind::News,
                "paper" => WinKind::Paper(n),
                "help" => WinKind::Help,
                "graph" => WinKind::Graph,
                _ => return None,
            })
        })
        .collect()
}

struct Runner {
    app: App,
    sprites: SpriteSet,
    palette: Palette,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    last: Instant,
    started: Instant,
    scale: Option<u32>,
    exit_after: Option<f64>,
    shift: bool,
}

impl Runner {
    fn scale(&self) -> u32 {
        let w = self.window.as_ref().unwrap();
        self.scale.unwrap_or_else(|| (w.scale_factor().round() as u32).clamp(1, 4))
    }

    fn logical(&self, x: f64, y: f64) -> (i32, i32) {
        let s = self.scale() as f64;
        ((x / s) as i32, (y / s) as i32)
    }

    fn redraw(&mut self) {
        let Some(window) = self.window.clone() else { return };
        let Some(surface) = self.surface.as_mut() else { return };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let scale = self.scale.unwrap_or_else(|| (window.scale_factor().round() as u32).clamp(1, 4));
        let lw = (size.width / scale).max(1) as i32;
        let lh = (size.height / scale).max(1) as i32;
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f64().min(0.25);
        self.last = now;
        self.app.resize((lw, lh));
        self.app.advance(dt);
        self.palette.animate(self.app.anim);
        let mut canvas = Canvas::new(lw, lh, &self.sprites, &self.palette);
        self.app.render(&mut canvas);
        surface.resize(NonZeroU32::new(size.width).unwrap(), NonZeroU32::new(size.height).unwrap()).unwrap();
        let mut buf = surface.buffer_mut().unwrap();
        let sw = size.width as usize;
        let s = scale as usize;
        for y in 0..size.height as usize {
            let sy = (y / s).min(lh as usize - 1);
            let src = &canvas.pix[sy * lw as usize..(sy + 1) * lw as usize];
            let dst = &mut buf[y * sw..(y + 1) * sw];
            if s == 1 {
                dst.copy_from_slice(&src[..sw.min(src.len())]);
            } else {
                for (x, d) in dst.iter_mut().enumerate() {
                    *d = src[(x / s).min(src.len() - 1)];
                }
            }
        }
        buf.present().unwrap();
        window.request_redraw();
    }
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes().with_title("Freightline").with_inner_size(LogicalSize::new(1280.0, 800.0));
        let window = Rc::new(event_loop.create_window(attrs).expect("window"));
        let context = softbuffer::Context::new(window.clone()).expect("softbuffer context");
        let surface = softbuffer::Surface::new(&context, window.clone()).expect("softbuffer surface");
        self.window = Some(window.clone());
        self.surface = Some(surface);
        self.last = Instant::now();
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let Some(limit) = self.exit_after {
                    if self.started.elapsed().as_secs_f64() > limit {
                        event_loop.exit();
                        return;
                    }
                }
                self.redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = self.logical(position.x, position.y);
                self.app.mouse_move(x, y);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let (x, y) = self.app.mouse;
                let right = button == MouseButton::Right;
                if button != MouseButton::Left && !right {
                    return;
                }
                match state {
                    ElementState::Pressed => self.app.mouse_down(x, y, right),
                    ElementState::Released => self.app.mouse_up(right),
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as i32,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 20.0) as i32,
                };
                if d != 0 {
                    let (x, y) = self.app.mouse;
                    self.app.wheel(x, y, d.signum());
                }
            }
            WindowEvent::ModifiersChanged(m) => {
                self.shift = m.state().shift_key();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed {
                    return;
                }
                let key = match &event.logical_key {
                    Key::Named(NamedKey::Space) => "space".to_string(),
                    Key::Named(NamedKey::Escape) => "escape".to_string(),
                    Key::Named(NamedKey::ArrowLeft) => "left".to_string(),
                    Key::Named(NamedKey::ArrowRight) => "right".to_string(),
                    Key::Named(NamedKey::ArrowUp) => "up".to_string(),
                    Key::Named(NamedKey::ArrowDown) => "down".to_string(),
                    Key::Character(s) => s.to_lowercase(),
                    _ => return,
                };
                self.app.key(&key);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Some(Cmd::Sheet { from, to, cell, out }) => {
            let set = load_sprites()?;
            let pal = Palette::new(&set);
            let n = (to - from) as i32;
            let cols = 12;
            let rows = (n + cols - 1) / cols;
            let mut c = Canvas::new(cols * cell, rows * cell, &set, &pal);
            c.fill_rect(c.bounds(), 215);
            for i in 0..n {
                let id = from + i as usize;
                let cx = (i % cols) * cell;
                let cy = (i / cols) * cell;
                c.fill_rect(Rect::new(cx, cy, cell - 1, cell - 1), 2);
                if let Some(s) = set.get(id) {
                    let x = cx + (cell - s.width as i32) / 2 - s.x_offs as i32;
                    let y = cy + 10 + (cell - 12 - s.height as i32) / 2 - s.y_offs as i32;
                    c.sprite(id, x, y);
                }
                c.small_text(cx + 1, cy + 1, &format!("{id}"), TextColour::White);
            }
            png_out::write(&out, c.width as u32, c.height as u32, &c.pix)?;
            Ok(())
        }
        Some(Cmd::Shot { load, out, width, height, zoom, town, frac, open, mouse, overlay, road_between, graph }) => {
            let set = load_sprites()?;
            let pal = Palette::new(&set);
            let world = World::from_json(&std::fs::read_to_string(&load)?).map_err(anyhow::Error::msg)?;
            let mut app = App::new(world, (width, height));
            app.view.zoom = zoom;
            if let Some(t) = town {
                let vp = app.viewport();
                app.view.centre_on(app.world.towns[t].pos, vp);
            }
            app.frac = frac;
            if let Some(name) = overlay {
                app.overlay = freightline_sim::goods::lookup(&app.world.goods, &name);
            }
            if let Some(spec) = graph {
                for item in spec.split(',') {
                    let (place, good) = item.split_once(':').unwrap_or((item, "grain"));
                    let id: usize = place[1..].parse().unwrap_or(0);
                    let place = if place.starts_with('I') { freightline_sim::world::Place::Industry(id) } else { freightline_sim::world::Place::Town(id) };
                    if let Some(g) = freightline_sim::goods::lookup(&app.world.goods, good) {
                        app.graph.push((place, g));
                    }
                }
            }
            for k in parse_open(&open) {
                app.open(k);
            }
            if let Some(m) = mouse {
                let (x, y) = m.split_once(',').unwrap_or(("0", "0"));
                app.mouse_move(x.parse().unwrap_or(0), y.parse().unwrap_or(0));
            }
            if let Some(spec) = road_between {
                let (a, b) = spec.split_once(',').unwrap_or(("0", "1"));
                let a: usize = a.parse().unwrap_or(0);
                let b: usize = b.parse().unwrap_or(1);
                let from = app.world.stations[a].pos;
                let to = app.world.stations[b].pos;
                let vp = app.viewport();
                app.view.centre_on(to, vp);
                app.tool = app::Tool::Road { start: Some(from) };
                let (wx, wy) = view::tile_origin(to);
                let (sx, sy) = app.view.to_screen(wx, wy + 16, app.viewport());
                app.mouse_move(sx, sy);
            }
            let mut c = Canvas::new(width, height, &set, &pal);
            app.render(&mut c);
            app.render(&mut c);
            png_out::write(&out, c.width as u32, c.height as u32, &c.pix)?;
            Ok(())
        }
        None => {
            let sprites = load_sprites()?;
            let palette = Palette::new(&sprites);
            let world = load_world(&cli.load, cli.seed, cli.width, cli.height, cli.towns)?;
            let mut app = App::new(world, (1280, 800));
            app.save_path = cli.load.clone();
            let event_loop = EventLoop::new()?;
            let mut runner = Runner {
                app,
                sprites,
                palette,
                window: None,
                surface: None,
                last: Instant::now(),
                started: Instant::now(),
                scale: cli.scale,
                exit_after: cli.exit_after,
                shift: false,
            };
            event_loop.run_app(&mut runner)?;
            Ok(())
        }
    }
}
