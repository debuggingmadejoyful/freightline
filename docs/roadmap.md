# Roadmap

Status words: done, in progress, next, later.

## Milestone 1: headless economy. Done 2026-10-18

Towns, industries, three goods, inventory-driven prices, road tiles with A* routing,
stations with catchment, trucks with load/unload orders, margin-aware loading with
full-load waiting, a company with loan and ledger, external events, JSON digest, save and
load, terminal REPL and batch runner with CSV. Five tests. First commit `eb63dec`.

Known rough edges, none blocking:
- An unload order at a station with no buyer silently keeps the cargo. Should surface in
  the vehicle state and news.
- Vehicle state shows Waiting for one tick after a full load before it starts travelling.
- Only one vehicle model, one company, no competitors.
- Balance constants are first guesses. See `docs/economy.md` and `docs/log.md`.

## Milestone 2: see it. In progress, first cut done 2026-10-18

Done:
- Renderer chosen: software blitter over `winit` + `softbuffer`, 8-bit OpenGFX sprites
  decoded from the GRF container by our own loader, DOS palette with animation. No GPU
  abstraction, no engine. See the decision log.
- Isometric view of the existing map: terrain, roads with the right junction pieces, truck
  stops facing their road, one building per industry, towns as a centre building with
  decorative houses by population, trucks interpolated along their daily trail, town labels
  and station signs, three zoom levels.
- TT-style window system: draggable overlapping panels with caption and close box, bevelled
  buttons, lists with wheel scrolling. Windows: trucks, truck (orders), station (market
  there), industry, town, towns, industries, stations, finances, prices, news, newspaper,
  help. Toolbar with pause and three speeds, status bar with date, last message and cash.
- Mouse tools: road (click start, click end, chained), station (auto-named from catchment,
  catchment outline shown), buy truck, order pick from the truck window. All through
  `Command`. Errors appear as a red box at the cursor.
- Headless `shot` command renders a frame of a saved world to PNG, which is how the client
  is checked without a display. Two tests drive the client by simulated clicks.

Exit criterion met: the first_routes scenario can be built with the mouse and watched.

Still to do before calling it closed:
- Delete road and sell truck need sim commands first.
- Shore sprites where water meets grass, foundations for multi-tile industries.
- Dirty-rectangle or tile-culled drawing if a bigger map gets slow. Full redraw of a
  64x40 map at 1280x800 is fine today.
- The vehicle shows Waiting for one tick after a full load (known from milestone 1).

## Milestone 3: rail. Later

Track pieces, junctions, signals (block signals first), depots, trains with multiple
wagons, a rail pathfinder that respects signals and reservations. This is the hardest
engineering in the project and is deliberately after the economy is proven.

## Milestone 4: the wider economy. Later

- Land value from accessibility, town growth toward stations, town-built roads and
  buildings.
- Macro layer: central bank rate, inflation, a business cycle, fuel prices feeding
  running costs. Loan rate floats.
- Industry lifecycle: opening, closing, new industries appearing where inputs are cheap.
- Vehicle models over time, ageing, breakdowns, autorenew.
- Seasons and weather.

## Milestone 5: other actors. Later

- Competitor companies running the same arbitrage logic with simple strategies.
- LLM event generator: digest in, validated `ExternalEvent` out, newspaper presentation.
  Needs a prompt, a schema, rate limiting, and a replayable event log.

## Open decisions

1. Project name. Freightline is a working title.
2. Industry footprints. The sim has one tile per industry and town; the renderer draws one
   building and decorative houses on free tiles. Multi-tile footprints would change `gen`
   and the first_routes coordinates. Decide with milestone 4's industry lifecycle.
3. Sub-day ticks for rail. Interpolation is enough for trucks; block signals may need the
   sim to move vehicles in finer steps. Decide at the start of milestone 3.

## Decision log

- 2026-10-18 Rust end to end. Dovi first chose a Rust core with a Godot front end, then
  switched: the cost of building our own stuff is much lower with LLM help, and one
  language keeps the sim and client honest with each other.
- 2026-10-18 GPL-2.0-only, so OpenGFX can be used for the prototype's graphics.
- 2026-10-18 Headless first. No art or UI until the economy is proven fun in the terminal.
- 2026-10-18 Vehicles are margin-aware. A truck will not buy what it cannot sell at a 20%
  gross margin at its next unload stop, and waits for a full load. Found by the first
  route test losing money on a correct market. See `docs/log.md`.
- 2026-10-18 Running costs follow TT proportions: a truck costs 6,000 and about 1,100 a
  year to run. The first guess of 30 a day exceeded a small town's whole grain budget.
- 2026-10-18 Renderer: software blitter on `winit` + `softbuffer`, hand-rolled TT window
  toolkit. Bevy would hold a second copy of the world in its ECS, which the architecture
  forbids, and egui-style widgets fight the TT look. OpenGFX is 8-bit palette art made for
  a software blitter, so one `Vec<u32>` and a sprite loop is the whole renderer.
- 2026-10-18 Sub-day movement is a renderer concern. The sim records the tiles a vehicle
  passed through in a day (`Vehicle::trail`) and the client interpolates along it. The
  economy still settles daily.
- 2026-10-18 OpenGFX base GRF is committed under `assets/opengfx` with its licence. The
  extra GRF is a NewGRF with its own numbering and is not used.
