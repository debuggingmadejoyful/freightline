# Freightline

A Transport Tycoon style game with a real price-based economy. Rust end to end, GPL-2.0.
Milestone 1 (headless economy, terminal client) is done. Milestone 2 (graphical client:
software renderer, OpenGFX sprites, TT windows) has its first cut. Milestone 3 is next:
the economy on the map. Read this file, then only the docs the task needs.

## Read next

- `docs/vision.md`: what we are making and why, what we keep from TT, what we add, non-goals.
- `docs/roadmap.md`: milestones, their status, open decisions, decision log.
- `docs/architecture.md`: crate and module layout, the Command/tick contract, how to extend.
- `docs/economy.md`: every model with its equation, constants and the reasoning behind them.
- `docs/playing.md`: CLI reference, scenario scripts, how to read the output.
- `docs/log.md`: dated session log of what was done and learned. Append at the end of a session.

## Rules for this repo

- The sim crate stays headless and deterministic. No I/O, no randomness outside the seeded
  rng, no HashMap iteration that reaches state. Everything reaches the world through
  `Command` or `tick()`.
- No code comments. Equations and reasoning go in `docs/economy.md`; structure in
  `docs/architecture.md`. If a change alters a rule or constant, update the doc in the same
  commit.
- `cargo test` must pass before a commit. Run `scenarios/first_routes.txt` after any
  economy change and sanity-check the ten-year numbers in `docs/log.md`.
- The graphical client holds no game state of its own; it draws `World` every frame and
  acts through `Command`. Check visual changes with `freightline-gui shot` and look at the
  PNG; there is no display in most sessions. Sprite numbers are OpenTTD's.
- Dovi wants design opinions, not just code. Recommend, then build.
- Two tests for every feature, from `docs/vision.md`: engineering must change an economic
  decision; economics must have an engineering answer. The economy never learns what a
  tile is.

## Handing over

Before ending a session: update milestone status and open decisions in `docs/roadmap.md`,
append to `docs/log.md`, commit. The next session starts from this file.
