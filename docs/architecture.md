# Architecture

## Workspace

```
Cargo.toml            workspace: crates/sim, crates/cli
crates/sim            freightline-sim, the simulation library. No I/O.
crates/cli            freightline, the terminal client. Depends on sim.
scenarios/            command scripts for the CLI
docs/                 these documents
```

Dependencies are deliberately few: serde and serde_json, rand and rand_chacha (with the
serde1 feature so the rng state is saved), clap and anyhow in the CLI only.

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
| `map` | `Map` of `Tile`s (terrain, road, station, occupant), A* `route` with a passability closure, `plan_road`, `road_route`, `nearest_buildable` |
| `goods` | `Good` (name, base price, elasticity), the default three, `lookup` by name |
| `market` | `Market` (inventory, target, leak): `price`, chunked `take` and `put`, daily `settle` |
| `town` | `Town`: population, per-capita demand, a market per consumed good, daily `tick` |
| `industry` | `IndustryKind` recipes, `Industry` with scale, input and output markets, strike days, daily `tick` |
| `station` | `Station`: position, the towns and industries in catchment |
| `vehicle` | `Order`, `OrderKind`, `VehicleState`, `Vehicle` with path, cargo, orders, waiting, profit |
| `company` | `Company`: cash, loan, interest, `LedgerEntry` by category, `totals_since` |
| `command` | `Command` and `ExternalEvent` enums |
| `world` | `World`: `apply`, `tick`, vehicle stepping and trading, `price_table`, `digest`, save/load, tests |
| `gen` | `generate(seed, width, height, n_towns)`: lakes, towns, one farm per town then heavy industries |
| `names` | town name list |
| `report` | plain-text tables and the ASCII map, CSV header and row for time series |

Ids are `usize` indices into the world's `Vec`s. Nothing is ever removed, so ids are
stable. When removal is needed (selling a vehicle, closing an industry) add a tombstone
flag rather than shifting indices.

## A day in `tick`

1. `day += 1`.
2. Each town consumes, updates targets, leaks, adjusts population.
3. Each industry updates targets, serves a strike or produces, leaks, adjusts scale.
4. Each vehicle in id order: if it has no orders it idles. If its path is empty it either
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

## The client crate

`crates/cli/src/main.rs` is a `Session` holding a `World`, an optional CSV writer and a
news cursor. `exec` parses one line into a `Command` or a report. `play` is the REPL,
`sim` is batch. Scripts are the same lines, one per row, `#` for comments. A future
graphical client replaces `exec` with a UI and keeps everything below it.
