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
- Shore sprites where water meets grass, foundations for multi-tile industries.
- Dirty-rectangle or tile-culled drawing if a bigger map gets slow. Full redraw of a
  64x40 map at 1280x800 is fine today.
- The vehicle shows Waiting for one tick after a full load (known from milestone 1).

## Milestone 3: the economy on the map. In progress, steps 1 to 4 done 2026-10-18

The difference from Transport Tycoon has to be visible on the map and in the decisions,
not in a table. Everything here is instruments and one actor; no new economic mechanism.

- Price overlay: a toggle per good that tints every tile in a market's catchment by its
  current price, cheap to dear. The map itself shows where the routes are.
- Price history: a small chart per market in the town, industry and station windows, and
  a graph window for any set of markets. Sixty days to ten years.
- Route estimate: with the road tool active between two stations, show spread minus
  running cost per trip and per year before a tile is laid. The same estimate in the
  truck window for its current orders.
- Routes as a first-class view: a routes window grouping trucks by order set, with margin,
  utilisation, capital tied up and days in transit. "Why is this truck waiting" spelled out
  in the truck window from the margin rule.
- One competitor company running the same arbitrage on a simple strategy, so the player
  feels a spread being eaten. Competitor stations and trucks drawn in its colour.
- Sim commands for delete road and sell truck, so a route can be unwound.

Build order, agreed 2026-10-18, cheapest and most visible first:

1. Delete road and sell truck: sim commands, tests, CLI lines, a bulldozer tool.
   Done 2026-10-18. Resale value depreciates straight-line to zero over ten years;
   road clears at a quarter of its build cost. See `docs/economy.md`.
2. Price overlay: client only, reads existing markets. Done 2026-10-18.
3. Route estimate in the road tool and the truck window, plus the waiting explanation.
   Done 2026-10-18. Stop here and look before the sim grows.
4. Price history: the sim samples each market every few days, capped at ten years, so it
   survives save and load; charts in the windows and a graph window. Done 2026-10-18.
5. Routes window: client only, groups trucks by identical order sets.
6. One competitor: the sim gets multiple companies with an owner on stations and vehicles
   and a ledger each, and a strategy that builds the best spread it can afford.

Exit criterion: a new player can find a profitable route from the map alone, build it,
and see the competitor shrink its margin within a year.

## Milestone 4: rail, paired with capacity. Later

Track pieces, junctions, block signals, depots, trains with wagons, a rail pathfinder that
respects signals and reservations. The hardest engineering in the project. It earns its
place economically: a train moves a spread that trucks cannot, and collapses it faster,
so capacity becomes the decision. Ships in the same milestone only if they fall out of
the link abstraction for free.

## Milestone 5: capital and the macro layer. Later

Central bank rate, inflation, a business cycle, fuel prices feeding running costs. The
loan floats. Land value from accessibility, town growth toward stations, town-built roads
and buildings. Industry lifecycle: opening, closing, new industries where inputs are cheap.
Money becomes a decision rather than a score.

## Milestone 6: the timeline. Later

Technology as S-curves per vehicle class, 1950 onward with no end date. Vehicle models,
ageing, breakdowns, autorenew. Electrification. The nuclear chain: uranium, enrichment,
power stations that pay very differently from coal. Seasons and weather.

## Milestone 7: space. Later

Launch sites as stations, an orbital vehicle class with huge capital cost and launch
windows as seasonality, satellites as goods made in works and delivered to orbit. Then the
solar system as a new map type: nodes months apart, cargo in transit priced at arrival.
The economy needs no new machinery for this; it is new data and new links. This is the
expansion, and the reason the economy must never learn what a tile is.

## Milestone 8: other actors. Later

- Competitor companies with real strategies, building rail.
- LLM event generator: digest in, validated `ExternalEvent` out, newspaper presentation.
  Needs a prompt, a schema, rate limiting, and a replayable event log.

## Open decisions

1. Project name. Freightline is a working title.
2. Industry footprints. The sim has one tile per industry and town; the renderer draws one
   building and decorative houses on free tiles. Multi-tile footprints would change `gen`
   and the first_routes coordinates. Decide with milestone 5's industry lifecycle.
3. Sub-day ticks for rail. Interpolation is enough for trucks; block signals may need the
   sim to move vehicles in finer steps. Decide at the start of milestone 4.
4. The link abstraction. Vehicles move along road tiles today. Rail is the second kind of
   link and an orbital transfer the third. Decide at the start of milestone 4 whether
   `Vehicle` gets a `Link` trait or rail gets its own path type and we generalise at space.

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
- 2026-10-18 Both halves, equally. Dovi wants TT's tile-level engineering and the trading
  game equally. They run at different cadences: building is the minute loop, the economy
  the month loop that TT left empty. Milestones alternate between them and each
  engineering feature is paired with the economic decision it creates. The route is the
  object on the seam and gets a first-class view.
- 2026-10-18 Instruments before rail. Rail was milestone 3; it is now 4. Until the economy
  is visible on the map the game reads as a TT rewrite, and rail would make it a better one.
- 2026-10-18 The timeline runs to space. Nuclear, satellites, orbital delivery and a solar
  system map are on the roadmap. The economy is scale-free, so these are data and new
  link types, which is why the sim's economy stays ignorant of geometry.
