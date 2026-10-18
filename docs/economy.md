# Economy and rules

## Principles

The simulation is a library with no I/O. It advances one day per tick, is fully
deterministic for a given seed and command sequence, and serialises to JSON. The
terminal client, the future graphical client and any AI event generator all talk to it
through `Command`. Nothing in the simulation knows which of them is driving.

The economy is the only mechanism that pays the player. There are no fixed cargo rates.

## Markets

Every town and industry holds a `Market` per good it trades. A market has an inventory
`I` and a target `T`. Its price is

    p = base * exp(k * (1 - I/T))     clamped to [0.2 base, 4 base]

so a market at its target pays the base price, an empty one pays about `e^k` times that,
and a glutted one pays little. `k` (elasticity) is 1.2 for coal and grain, 1.0 for goods.
A trade is executed in ten chunks, each repriced, so a large delivery moves the price
against the seller within the trade itself.

Each day a market also leaks `1/60` of the gap between inventory and target. This stands
in for informal local supply and demand that the player does not see. Without any
transport, a town is supplied at about half its demand and its price sits near `3.3x`
base; a producer with no customers settles at three times its target stock and sells at
the floor. Those are the two ends of the spread the player lives in.

Every market keeps a price history: a sample every `SAMPLE_DAYS` (six days), the
newest `HISTORY_SAMPLES` (600, ten years) kept, so a save carries the decade the charts
show. It is a record, not state the economy reads.

## Industries

An industry has a recipe (inputs per day, outputs per day) and a scale. Each day it
consumes inputs and produces outputs if it has the inputs and room for the outputs.
Targets are 30 days of production at the current scale.

- If output storage is full, scale shrinks by 0.1% that day (floor 0.2).
- If it produced, its outputs are below half target and its inputs above half target,
  scale grows by 0.2% that day (cap 5.0).

So industries grow where the player keeps them drained and supplied. Growth compounds to
roughly double in a year of perfect service.

## Towns

A town consumes per-capita amounts of grain and goods daily, drawing from its markets.
The fraction of demand actually met, averaged over goods, is the supply ratio. Population
changes daily by `0.02% * (ratio - 0.5)`, so a half-supplied town is static and a fully
supplied one grows about 3.6% a year.

## Stations and vehicles

A station serves every town and industry within a Chebyshev radius of 4 tiles. A load
order buys from any producer the station serves; an unload order sells to the
best-paying consumer it serves.

A vehicle will not buy stock it cannot sell at a margin. When loading, it looks ahead to
its next unload order for that good, takes the best bid there, and only buys while the
ask is below `bid * (1 - 0.2)`. It then waits at the station, buying a little more each
day, until it is full or has waited ten days with something aboard. This is the
player-side half of the arbitrage: fewer, fuller trips let the producer's stock rebuild
and the consumer's run down, which is what widens the spread. An over-served route shows
up as trucks waiting rather than as a mystery loss.

Vehicles pay a daily running cost whether moving or waiting. As in Transport Tycoon the
running cost is small next to the purchase price: a truck costs 6,000 and about 1,100 a
year to run. Movement is `speed` tiles
per day along an A* route over road tiles, executed and repriced on arrival.

A vehicle can be sold at any time for its resale value, which falls in a straight line
from the purchase price to zero over `VEHICLE_LIFE_DAYS` (ten years):

    value = price * max(0, 1 - age / 3600)

So a truck bought to test a route and sold a month later costs about 50 in depreciation
plus its running costs, while holding one costs 600 a year in lost value on top of the
1,100 to run it. Cargo aboard a sold vehicle is written off. A sold vehicle keeps its id
and is flagged `sold`; it no longer ticks, costs or appears in lists. Ageing, breakdowns
and a scrap value come with the vehicle timeline in milestone 6.

Road can be removed in any rectangle for `ROAD_CLEAR_COST` a tile, a quarter of what it
cost to lay, so unwinding a route is cheap but not free. Station tiles are never cleared
and a tile with a vehicle on it refuses. Any vehicle whose planned path crossed a removed
tile drops the plan and re-routes next day; if no road remains it reports no route and
waits for one.

## Company

Starts with a 150,000 loan at 6% and the same in cash. Interest is charged monthly. Every
cash movement is a ledger entry with a category, so a year's accounts can be read back
at any time.

## Calendar

360-day years of twelve 30-day months, starting 1950. Good enough until seasons matter.

## External events

`ExternalEvent` is the hook for the non-deterministic layer. Today it supports a strike
at an industry, a demand shock on a good, and a plain headline. `World::digest()` is the
summary an LLM would be given to choose one. The simulation validates and applies events
exactly as it does player commands, so a generated event can never put the world in a
state the rules do not allow.

## Constants

All live as `pub const` in the module named. Change the constant and this table together.

| constant | value | module | meaning |
| --- | --- | --- | --- |
| base price, elasticity | coal 20, 1.2; grain 15, 1.2; goods 60, 1.0 | goods | price curve per good |
| CHUNKS | 10 | market | repricing steps per trade |
| SAMPLE_DAYS, HISTORY_SAMPLES | 6, 600 | market | price history cadence and length (ten years) |
| CAPACITY_MULTIPLE | 4 | market | a market holds at most 4x target |
| LEAK | 1/60 | town, industry | daily drift of stock toward target |
| STOCK_DAYS | 30 | town, industry | target is 30 days of demand or production |
| per-capita demand | grain 0.002, goods 0.0005 | town (`Town::new`) | units per person per day |
| GROWTH | 0.0002 | town | daily population factor times (supply ratio - 0.5) |
| recipes | colliery 4 coal; farm 3 grain; works 2 grain to 1 goods; power station 4 coal | industry | units per day at scale 1 |
| GROW, SHRINK | 0.002, 0.001 | industry | daily scale change; cap 5.0, floor 0.2 |
| CATCHMENT | 4 | station | Chebyshev radius served |
| BUILD_COST | 1,500 | station | |
| ROAD_COST | 80 | map | per new tile |
| ROAD_CLEAR_COST | 20 | map | per road tile removed |
| TRUCK_COST, CAPACITY, SPEED, RUNNING | 6,000; 20; 8 tiles/day; 3/day | vehicle | |
| MAX_WAIT_DAYS | 10 | vehicle | leave with a partial load after this |
| VEHICLE_LIFE_DAYS | 3,600 | vehicle | resale value reaches zero after this |
| MIN_MARGIN | 0.2 | world | buy only under bid times (1 - margin) |
| STARTING_LOAN, INTEREST_RATE, MAX_LOAN | 150,000; 6%; 500,000 | company | interest charged monthly |
| DAYS_PER_MONTH, DAYS_PER_YEAR, START_YEAR | 30, 360, 1950 | world | |

## Not yet

Rail, signals, competitors, land value, a macro layer, terrain height, seasons,
vehicle models and ageing, town buildings and roads of their own, a graphical client.
Each goes in as its own section here when it exists.
