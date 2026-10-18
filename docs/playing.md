# Playing and scripting

## Graphical client

```
cargo run --release -p freightline-client                       new world, seed 1
cargo run --release -p freightline-client -- --seed 7 --towns 8
cargo run --release -p freightline-client -- --load game.json   continue a saved world
cargo run -p freightline-client -- shot --load game.json --out frame.png --open finances
```

`--scale N` forces the pixel scale (default: the monitor's scale factor). The save button
on the toolbar writes back to the `--load` path, or to `freightline.save.json`. The CLI's
`save` command produces the same file, so a scenario script can set up a world for the GUI.

Controls:

| input | effect |
| --- | --- |
| left click on the map | open the window of the town, industry, station or truck under the cursor |
| right drag | scroll |
| wheel, `+`, `-` | zoom in and out, three levels |
| arrows | scroll |
| space, `1`, `2`, `3` | pause, normal (1.5 s a day), fast, fastest |
| `R` or the road button | road tool: click the start tile, then the end tile; the route and cost preview follow the cursor; keep clicking to chain; Esc to stop. Between two stations the preview adds the best trade one truck could make between them at today's prices, per trip and per year |
| `O` or the map button | price overlay: cycles coal, grain, goods, off. Every tile within a market's catchment is tinted by that market's price, blue for cheap through yellow at base price to red for dear, with the price on a label at each market. A legend sits above the status bar |
| `B` or the dynamite button | bulldozer: click one corner, then the other; every road tile in the rectangle is removed at 20 each, station tiles and tiles under a truck excepted |
| `S` or the station button | station tool: click a tile; the catchment outline and the name it will get follow the cursor |
| `T` or Buy | buy a truck at the station you click; its window opens |
| truck window | the yellow line says what the truck is doing and why, spelled out from the margin rule when it is waiting; the green or orange line is the estimate for each load and unload pair in its orders at today's prices. Load or Unload a good, then click the station; click an order to remove it; Sell shows the resale value and sells on click |
| `V`, `F`, `P`, `G`, `H` | trucks, finances, prices, price graph, help |
| town, industry and station windows | a price chart per market under the figures, the station's with one line per market it serves for each good, so the spread is the gap between the lines. `60d`, `1y`, `10y` set the range for every chart. The dotted line is the base price |
| price graph | any set of markets on one chart: click a row in the prices window, the graph button in a town or industry window, or a market name in a station window; click a listed market to remove it |
| Esc | cancel the tool, else close the top window |

The toolbar has, left to right: pause, fast, fastest, finances, trucks, towns, industries,
prices, price overlay, road, bulldozer, station, buy truck, news, save, help. The status bar shows the date and
speed, the last message or headline, and cash. News opens a newspaper at the bottom of the
screen; click it to dismiss.

## Terminal client

## Commands

```
cargo run -- play --seed 1                                  REPL on a fresh world
cargo run -- play --seed 1 --script scenarios/first_routes.txt
cargo run -- sim --seed 1 --days 3600 --csv prices.csv      batch, prints a report
cargo run -- sim --seed 1 --script scenarios/x.txt --days 3240
```

`--width`, `--height`, `--towns` change generation (defaults 64, 40, 6). `sim` runs the
script first, then `--days` more days.

## REPL reference

| command | effect |
| --- | --- |
| `map` | ASCII map with coordinate rulers. T town, C colliery, F farm, W works, P power station, S station, # road, ~ water, v vehicle |
| `towns`, `industries`, `stations`, `vehicles` | tables with ids |
| `prices` | every market: place, good, whether it buys or sells, current price, stock against target |
| `money` | cash, loan, net worth, ledger totals for the last 360 days |
| `news` | headlines from the last year |
| `date` | day number and calendar date |
| `digest` | the JSON summary a generator would receive |
| `near T0` / `near I3` | nearest buildable tile to a town or industry, for placing a station |
| `road X1 Y1 X2 Y2` | build road along the cheapest route over existing road and buildable land; 80 per new tile |
| `bulldoze X1 Y1 [X2 Y2]` | remove every road tile in the rectangle, 20 each; station tiles stay; refused while a truck stands on one |
| `station X Y [name]` | road station, 1,500; serves everything within 4 tiles (Chebyshev) |
| `truck S0` | buy a truck at a station, 6,000 |
| `sell V0` | sell a truck for its resale value, 6,000 falling to 0 over ten years; cargo aboard is lost |
| `orders V0 load:S0:grain unload:S1:grain` | replace a vehicle's orders; goods by name or id |
| `run [days]` | advance; prints date, cash, and any news since the last run |
| `strike I2 [days]` | external event: industry stops producing |
| `shock grain 1.5` | external event: multiply every town's demand for a good |
| `headline text` | external event: news only |
| `borrow N`, `repay N` | loan, capped at 500,000 |
| `csv FILE` | from now on, append a row per day of cash, populations and every price |
| `save FILE`, `load FILE` | whole world as JSON |
| `quit` | |

Ids are prefixed letters plus index: T towns, I industries, S stations, V vehicles.
Coordinates are `x y` with the origin top left as the map prints them.

## Building a route

1. `towns` and `industries` to find a producer and a consumer of the same good. Farms sell
   grain; towns buy grain and goods; works buy grain and sell goods; collieries sell coal;
   power stations buy coal.
2. `near I4` to find a tile beside the producer. Check with `map` that the station will
   not also sit within 4 tiles of the consumer, or the truck will buy and sell at the same
   station.
3. `station` at each end, `road` between them, `truck` at the producer end, `orders`.
4. `run 60`, then `vehicles` and `money`. A truck shows Waiting while it fills; that is
   normal. Waiting for a long time with nothing aboard means the spread at that moment is
   under the 20% margin; the graphical client's truck window says so in numbers.

In the graphical client, press `O` for the price overlay first: a red patch is a dear
market and a blue one a cheap one for that good, and a route runs from blue to red. Then
pick the road tool and hover between two stations to see what one truck would make.

## Reading the numbers

- A town with no deliveries sits at 50% supplied and pays about 3.3 times base price.
  Its population is flat. Grain base is 15, so expect about 49.
- A producer with no customers sits at three times its target stock and sells at the floor,
  0.2 times base. Expect 3 for grain, 4 for coal.
- Loan interest at 6% on 150,000 is 9,000 a year, more than three trucks cost to run.
  Repaying early is the first good decision.
- Industry scale above 1.00 means your service is growing it. Scale drifts down when its
  output storage is full.

## Scenarios

`scenarios/first_routes.txt` is the reference: on seed 1 it builds a grain route into
Eastwick and a two-truck coal route to Eastwick Power Station, runs a year and prints the
books. Keep it working; it is the smoke test for balance changes. Ten-year reference
numbers are in `docs/log.md`.

Scripts are plain REPL lines. `run` inside a script advances time; a script can end
without `quit` and the REPL continues from there, which is the quickest way to set up a
situation and then poke at it by hand.
