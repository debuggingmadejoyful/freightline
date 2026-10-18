# Architecture

## Workspace

```
Cargo.toml            workspace: crates/sim, crates/cli, crates/client
crates/sim            freightline-sim, the simulation library. No I/O.
crates/cli            freightline, the terminal client. Depends on sim.
crates/client         freightline-gui, the graphical client. Depends on sim.
assets/opengfx        OpenGFX base graphics (GPL-2.0) read by the graphical client
scenarios/            command scripts for the CLI
docs/                 these documents
```

Dependencies are deliberately few: serde and serde_json, rand and rand_chacha (with the
serde1 feature so the rng state is saved), clap and anyhow in the clients, and in the
graphical client only winit (window and input), softbuffer (puts a pixel buffer on the
window) and png (screenshots).

## The contract

`World` is the whole state. Two things change it:

- `World::apply(Command) -> Result<String, String>`: a player action or external event.
  Validated, applied atomically or rejected with a message. Never advances time.
- `World::tick()`: one day. Towns consume, industries produce, vehicles move and trade,
  running costs and monthly interest are booked.

Everything else is a read: `price_table()`, `digest()`, `best_bid()`, the report module.
Clients, scripts and a future event generator all go through `apply`. A client that holds
state the sim does not know about is a bug.

Determinism: the world carries a `ChaCha8Rng` seeded from `seed`. Generation consumes it;
the daily tick currently does not. Iteration is over `Vec`s in id order or `BTreeMap`s;
no `HashMap` touches state. `to_json` and `from_json` round-trip the whole world
including the rng, and the tests check that a loaded world continues identically.

## Modules in crates/sim/src

| module | holds |
| --- | --- |
| `geom` | `Pos`, manhattan and chebyshev distance, four neighbours |
| `map` | `Map` of `Tile`s (terrain, road, station, occupant), A* `route` with a passability closure, `plan_road`, `road_route`, `rect_tiles`, `nearest_buildable` |
| `goods` | `Good` (name, base price, elasticity), the default three, `lookup` by name |
| `market` | `Market` (inventory, target, leak, `history`): `price`, chunked `take` and `put`, daily `settle`, `sample` every six days |
| `town` | `Town`: population, per-capita demand, a market per consumed good, daily `tick` |
| `industry` | `IndustryKind` recipes, `Industry` with scale, input and output markets, strike days, daily `tick` |
| `station` | `Station`: position, the towns and industries in catchment |
| `vehicle` | `Order`, `OrderKind`, `VehicleState`, `Vehicle` with path, cargo, orders, waiting, profit, purchase price and day for `value`, the `sold` tombstone, and `trail`, the tiles it passed through in the last tick, for the renderer |
| `company` | `Company`: cash, loan, interest, `LedgerEntry` by category, `totals_since` |
| `command` | `Command` and `ExternalEvent` enums |
| `world` | `World`: `apply`, `tick`, vehicle stepping and trading, `Place` (a town or industry) with `market`, `place_name` and `place_sells`, best ask and bid markets per station, `price_table`, `digest`, save/load, tests |
| `gen` | `generate(seed, width, height, n_towns)`: lakes, towns, one farm per town then heavy industries |
| `names` | town name list |
| `report` | plain-text tables and the ASCII map, CSV header and row for time series |

Ids are `usize` indices into the world's `Vec`s. Nothing is ever removed, so ids are
stable. Removal is a tombstone flag: a sold vehicle has `sold = true`, stays in the `Vec`
and is skipped by `tick`, `live_vehicles()`, the reports and the client. Closing an
industry will work the same way.

## A day in `tick`

1. `day += 1`.
2. Each town consumes, updates targets, leaks, adjusts population.
3. Each industry updates targets, serves a strike or produces, leaks, adjusts scale.
   Every sixth day each market then samples its price into its history.
4. Each live vehicle in id order: if it has no orders it idles. If its path is empty it either
   trades at the station it is on, or computes a road route to its target station. Then
   it moves `speed` tiles along the path. On arrival it executes the order. A load order
   that does not complete leaves it Waiting; it retries next tick.
5. Running costs are booked. On day 30 of each month, interest on the loan.

Trading happens inside `execute_order` and is the only place money and goods change
hands. A load looks ahead to the vehicle's next unload order for the same good, asks
`best_bid` there, and buys in chunks only while the ask is under `bid * (1 - MIN_MARGIN)`.
An unload sells to the station's buyers best price first.

## Extending

- A new good: add to `default_goods`, give towns a per-capita rate in `Town::new` if they
  consume it, add it to an industry recipe. Market construction is driven by recipes and
  rates, so nothing else changes.
- A new industry kind: add the variant, its label and recipe in `industry.rs`, and place it
  in `gen.rs`.
- A new command: add the variant in `command.rs`, a handler in `World::apply`, a parser
  line in the CLI `exec`, and a test. Keep handlers atomic: validate everything, then
  mutate.
- A new external event: as above under `ExternalEvent`. Events must be expressible from
  the digest, since a generator only sees the digest.
- A new vehicle type: `Vehicle` is already generic over capacity, speed and running cost.
  Rail will need its own path type and a different passability closure for `route`.
- A new model (land value, macro): add a module with its own state struct held by `World`,
  its own `tick` called from `World::tick`, its own constants, its own tests, and a section
  in `docs/economy.md`.

## Testing

Tests live at the bottom of `world.rs` and use `gen::generate` with fixed seeds. They
check determinism, save/load continuity, the baseline spread between a glutted producer
and a scarce town, and that a short grain route is profitable over a year. A new rule
gets a test that would have failed without it.

For balance work, the CLI's `sim` subcommand with `--csv` is the tool: daily prices,
populations and cash for every market, plotted in anything.

## The terminal client

`crates/cli/src/main.rs` is a `Session` holding a `World`, an optional CSV writer and a
news cursor. `exec` parses one line into a `Command` or a report. `play` is the REPL,
`sim` is batch. Scripts are the same lines, one per row, `#` for comments.

## The graphical client

`crates/client` is a software renderer in the OpenTTD mould. Nothing in it is retained
except window positions and the current tool; every frame is drawn from `World`.

| module | holds |
| --- | --- |
| `grf` | GRF container v2 reader: data section, sprite section, LZ decompression, chunked transparency. Produces 8-bit `Sprite`s indexed by OpenTTD sprite number and the 257-byte recolour tables |
| `palette_data` | the DOS palette and the animated colour cycles, generated from OpenTTD's `palettes.h` |
| `palette` | palette to RGB, animation (water, fizzy drinks and so on at indices 227 to 254), the sixteen GUI colour gradients read from company recolour sprites 775 to 790, text colours |
| `canvas` | `Canvas`: a `Vec<u32>` with a clip rect, fill, bevelled frames, sprite blit with optional recolour map and zoom, sprite font text |
| `view` | the isometric map: tile to screen and back, ground pass with the optional price overlay (`overlay_prices`, `price_colour`), sorted object pass, vehicle interpolation along `trail`, labels and price labels, selection highlight, picking |
| `estimate` | route estimate: `estimate` clones the best ask and bid markets at two stations and runs one truckload through `take` and `put`, less running cost for the round trip, giving per trip and per year at today's prices; `best_between` tries every good both ways; `describe` formats it |
| `ui` | immediate-mode widgets: window frame with caption and close box, buttons, lists with scroll, `chart` (price lines over a dotted base price, auto-scaled, the last N samples). Widgets push `Hit`s (rect plus `Action`) that the next click consults |
| `app` | `App`: world, view, windows, tool, overlay, chart range and the graphed market set, speed, mouse and keyboard handling, the toolbar, status bar and overlay legend, every window's contents, `why_waiting`, the tests |
| `main` | clap entry: run the window, `shot` to render a saved world to PNG, `sheet` to dump sprite ranges |

Coordinates: tile `(x, y)` has its north corner at world pixel `((y - x) * 32, (x + y) * 16)`.
Tile x grows toward the bottom left of the screen, y toward the bottom right, matching
OpenTTD, so its sprites and road piece tables apply unchanged. The window is rendered at
the physical size divided by an integer GUI scale (the monitor's scale factor by default,
`--scale` to override) and upscaled nearest-neighbour, so pixel art stays crisp.

Time: `App::advance(dt)` accumulates a fraction of a day; whole days call `World::tick`.
The fraction positions vehicles along their trail. Speeds are paused, 1.5 s per day,
0.25 s per day, and as fast as the frame allows capped at 24 ticks per frame.

Input: a left click first looks for a window under the cursor and runs the topmost hit
recorded by the last frame; otherwise the toolbar; otherwise the map, where the current
tool decides. Right drag scrolls, the wheel zooms, and keys are listed in the help window.
Everything a tool does ends in `World::apply`; errors become a toast near the cursor.

Testing the client: `cargo test -p freightline-client` builds and unwinds a route by
simulated clicks, checks the estimates and overlay, and drags windows about. For anything
visual, `freightline-gui shot --load save.json --out frame.png --open vehicles,station:0`
renders a frame headlessly; `--overlay grain` turns the price overlay on and
`--road-between 2,3` puts the road tool between two stations so its hint shows, and
`--graph T4:grain,I6:coal --open graph` fills the price graph. Look at the PNG.
