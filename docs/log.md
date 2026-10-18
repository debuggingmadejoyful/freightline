# Session log

Append a dated entry per session: what changed, what was learned, reference numbers.
Newest at the bottom.

## 2026-10-18 Milestone 1 built

Scaffolded the workspace, wrote the sim and CLI, five tests, first commit `eb63dec`.

Lessons:

- The first route test lost money on a correct market. One truck five tiles from a farm
  took every unit the moment it was produced, so the farm's stock sat near zero and its
  price near the 4x ceiling, while the town glutted and its price fell to the floor. TT
  orders are blind to price. Fix: margin-aware loading (buy only under 80% of the next
  stop's bid) and full-load waiting. This turned a bug into the core mechanic.
- Running cost of 30 a day was more than a 1,000-person town spends on grain at base price.
  Set to 3 a day, matching TT's ratio of purchase price to running cost.
- Generation handed each town two industries of the same kind twice over before settling
  on one farm per town plus a cycle of colliery, power station, works.
- Towns at 1/60 leak settle at exactly half supply with zero growth when untransported,
  which is a clean baseline: service is the only way to grow a town.

Reference numbers, seed 1, `scenarios/first_routes.txt` then run to day 3600:

| measure | value |
| --- | --- |
| cash | 279,700 |
| loan | 150,000 |
| net worth | 129,700 |
| cargo sold, last year | 120,715 |
| cargo bought, last year | 92,743 |
| Eastwick population | 3,475 from 2,897, 75% supplied |
| other towns | unchanged, 50% supplied |
| Eastwick Power Station scale | 1.63 after year one |

With no transport at all, day 3600: every town at 50%, populations within 0.5% of start,
farms and collieries producing at scale 1.00, works and power stations idle at 1.00.

## 2026-10-18 Milestone 2 first cut: graphical client

Chose the renderer and built `crates/client` in one session: a software blitter on winit
and softbuffer with a GRF loader for OpenGFX, an isometric view, a TT window toolkit, the
build tools and time control. The first_routes scenario can now be built with the mouse
and watched. Details in `docs/architecture.md`, controls in `docs/playing.md`.

Lessons:

- The GRF container v2 data section counts its size field without the type byte, and the
  base set has no leading sprite-count pseudo sprite. OpenTTD's sprite numbers index the
  data section directly, so `SPR_FLAT_GRASS_TILE = 3981` works as-is once decoding is right.
- The sixteen GUI colour gradients are not a table in OpenTTD's source; they are read out of
  the company recolour sprites (775 plus colour, bytes 0xC6 to 0xCD). Same for us.
- OpenTTD draws window text without a shadow when it is black, with one otherwise. Getting
  that wrong makes every window look bold and smudged.
- Half the house sprites in the 1421 to 1570 range are construction stages. The complete
  pairs come from `town_land.h`, fourth entry of each group of four.
- The ground pass then a sorted object pass is enough for a flat map. Buildings stay
  inside their tile's diamond, so later diagonals' ground never overdraws them.
- Checking the client headlessly by rendering PNGs and looking at them was faster than any
  amount of reasoning about sprite offsets.

Economy unchanged; the ten-year first_routes numbers still match the milestone 1 table.

## 2026-10-18 Regroup: what is this beyond a TT rewrite

Dovi asked the question after seeing the first client screenshots, which look like TT
because they are TT's sprites and TT's loop. Agreed: the difference lives in the sim and
is invisible in the UI. Decided to want both halves equally, to alternate milestones
between them, and to put instruments before rail. Two rules added to `docs/vision.md`,
roadmap rewritten through milestone 8 including nuclear and space. Next session starts
milestone 3, the economy on the map.

Next session: start milestone 3 at step 1 of its build order in `docs/roadmap.md`. The
client is checked with `freightline-gui shot`; see the graphical client section of
`docs/architecture.md`. Reference numbers for the economy are unchanged from milestone 1.

## 2026-10-18 Milestone 3 step 1: sell truck and remove road

`SellTruck` and `RemoveRoad` commands, `sell` and `bulldoze` in the CLI, a dynamite tool
on the toolbar and a Sell button in the truck window. Two sim tests and one client test
that unwinds a route by mouse. Ten tests in all.

Decisions:

- Resale value is straight-line depreciation to zero over ten years, tracked by a
  `bought_day` on the vehicle. A flat resale fraction would make every trial route cost
  half a truck the moment it is bought; depreciation makes a quick experiment cost about
  50 and a held truck 600 a year, which is the number the routes window will show as
  capital tied up. Zero at ten years is fine until ageing arrives in milestone 6.
- Sold vehicles are tombstoned (`sold` flag), not removed, so ids and the client's
  window and tool encodings stay valid. Everything that iterates vehicles goes through
  `live_vehicles()`.
- Road removal is a rectangle, as TT's demolish, at 20 a tile. Station tiles stay, a
  tile under a truck refuses, and any truck whose planned path crossed a cleared tile
  drops its plan and re-routes or reports no route.

Economy unchanged; the ten-year first_routes numbers match the milestone 1 table.

## 2026-10-18 Milestone 3 steps 2 and 3: price overlay and route estimate

Client only, no sim rule changed. The sim gained two reads, `best_ask_market` and
`best_bid_market`, which `best_bid` now uses.

- Price overlay (`O`, or the map button): tiles within a market's catchment are blended
  with a colour from the market's price relative to base, on a log scale from 0.25x
  (blue) through 1x (yellow) to 4x (red); overlapping catchments show the dearer. Each
  market gets a "buys N" or "sells N" label. A legend sits above the status bar.
- Route estimate: `crates/client/src/estimate.rs` clones the best ask and bid markets at
  two stations and pushes one truckload through `take` under the margin limit and `put`,
  then subtracts the round trip's running cost. The road tool shows the best good in
  either direction when both ends are stations; the truck window shows one line per load
  and unload pair in its orders. When the limit stops the purchase the line says "no
  margin today" with the three numbers instead of a per-trip figure.
- Why waiting: the truck window spells out the margin rule: "Won't buy: grain asks 28.3,
  Eastwick bids 35.1, needs under 28.1", or "Filling", "No road", "No orders".

What the instruments showed on the ten-year first_routes world, before any balancing:

- Both routes sit at the margin. Eastwick Farm asks 28.3 and Eastwick bids 35.1, limit
  28.1; Fenley Colliery asks 32.3 and Eastwick Power bids 40.3, limit 32.2. The trucks
  have eaten the spread to within a rounding error of the 20% rule and now wait most of
  the time. The estimate at today's prices is negative for both.
- The coal overlay makes the next move obvious: Ingleby Power Station, unserved, buys at
  63 while the served Eastwick Power buys at 40. A new player could find that from the
  map alone, which is milestone 3's exit criterion.
- Ten-year profit per truck is still 88,000 to 109,000, so a route at the margin is a
  route that has already paid. The routes window (step 5) should show that as capital
  returned against capital tied up.

## 2026-10-18 Milestone 3 step 4: price history

Dovi played the client, then asked for step 4. Each `Market` now carries `history`, a
price sample every six days with the newest 600 kept, so a save holds ten years. The
first sim state added in milestone 3; it is a record the economy never reads, and the
determinism and save/load tests still pass. The client got a `chart` widget (lines over
a dotted base price, auto-scaled to the data and the base, last N samples right-aligned
so time reads the same at every range), a chart per market in the town and industry
windows, a chart per good in the station window with one line per served market, a
global `60d / 1y / 10y` range, and a Price graph window (`G`) that holds any set of
markets, fed by clicking price rows or market names anywhere.

Seen on the ten-year first_routes world: the graph of the four route markets is four
lines hugging each other, bids a hair above asks, the whole decade of spread-eating in
one picture. Unserved markets are flat lines, which is the baseline the vision promised.

Open question carried over: whether the overlay should show ask and bid patches
separately rather than the dearer where catchments overlap.

Next session: step 5, the routes window (client only, groups trucks by identical order
set, shows margin, utilisation, capital tied up and days in transit), then step 6, the
competitor, which is the milestone's only new actor.
