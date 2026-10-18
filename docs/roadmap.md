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

## Milestone 2: see it. Next

- Pick the renderer (open decision below).
- Isometric tile renderer for the existing map: terrain, roads, stations, towns,
  industries, vehicles moving along their paths. OpenGFX sprites.
- TT-style window system: draggable, overlapping panels; toolbar; the vehicle list,
  station window, industry window, town window, finances, news ticker and newspaper.
- Placement UI for roads and stations, vehicle purchase, order editing. Same `Command`s.
- Time control: pause, 1x, fast forward. The sim ticks per day; the renderer interpolates
  vehicle movement within a day.

Exit criterion: the first_routes scenario can be built with the mouse and watched.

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

1. Renderer stack for milestone 2. Options: Bevy (ECS, large ecosystem, egui available,
   heavier, opinionated), or a thin stack on wgpu or macroquad with a hand-rolled window
   toolkit (more plumbing, full control over the TT window feel). No recommendation
   recorded yet; decide at the start of milestone 2 after a short spike of each drawing
   the existing map.
2. Sub-day ticks. The sim ticks once per day. Vehicle movement at 8 tiles a day is coarse
   for animation and for rail signalling. Either the renderer interpolates, or the sim
   moves to a finer tick with the economy still settling daily. Decide with milestone 2.
3. Project name. Freightline is a working title.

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
