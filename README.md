# Freightline

A transport sandbox in the spirit of Transport Tycoon, with a real economy underneath.
Industries and towns set local prices from their own stock. You make money by moving
goods from where they are cheap to where they are dear. Everything else, from industry
growth to town growth, follows from that.

Working title. GPL-2.0, so that OpenGFX can be used for the graphical client later.

## Layout

- `crates/sim`: headless, deterministic, tick-per-day simulation. No I/O, no rendering.
  All player actions and external events are `Command`s applied to a `World`.
- `crates/cli`: a terminal front end for playing and for batch runs.
- `scenarios/`: command scripts.
- `DESIGN.md`: the models, with equations and the reasoning behind each constant.

## Running

```
cargo run -- play --seed 1 --script scenarios/first_routes.txt
cargo run -- sim --seed 1 --days 3600 --csv prices.csv
cargo test
```

Inside `play`, type `help`. Build stations near a producer and a consumer, join them
with `road`, buy a `truck`, give it `orders`, and `run` some days. `prices` shows what
every market will pay or accept right now. `digest` prints the JSON summary that a
future event generator would be given.
