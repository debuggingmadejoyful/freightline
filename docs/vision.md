# Vision

## The one-line version

Transport Tycoon's feel and micromanagement on top of a real economy, where the player's
profit is arbitrage rather than a fixed cargo rate.

## What Transport Tycoon got right, and we keep

- Tile-level control. You place every road piece, every signal, every station. Vehicles
  have orders you edit one by one.
- Dense, information-rich windows. Dozens of small draggable panels, a toolbar of icons,
  a vehicle list you can sort. Not a modern HUD. We copy OpenTTD's window discipline
  closely rather than reinventing it.
- Isometric pixel art. The prototype uses OpenGFX, the GPL base graphics for OpenTTD,
  which is why the project is GPL-2.0.
- The newspaper. Events arrive as headlines. This is also where generated events will go.
- Vehicles that age, break down and get replaced; a technology timeline where new models
  arrive over the decades.

## What it faked, and we replace

TT's economy was a payment table: cargo paid by distance and days in transit, industries
emitted cargo on a schedule, towns grew when stations were busy. We replace that with one
mechanism from which the rest follows.

Every town and industry holds a local market per good. The price is a function of its
own stock against a target. A producer with nobody buying sits on a glut and sells cheap.
A town nobody delivers to is scarce and pays dearly. The player's company buys at one
price and sells at another, and the spread minus transport cost is the profit. This gives:

- Emergent routes nobody designed. Whatever is cheap here and dear there is a route.
- Self-limiting routes. Flood a town and its price collapses. Drain a farm and its price
  spikes. Over-serving shows up as trucks waiting, not as an invisible leak.
- Industry growth driven by service. An industry kept drained and supplied grows. One
  left glutted shrinks.
- Town growth driven by supply. A well-supplied town grows; a half-supplied one stagnates.
- Competitors who undercut you by simply existing on the same spread.

On top of that we layer real models, each small, documented and tested on its own:

- Land value by accessibility, so a station raises nearby land prices and the town grows
  toward it. This is what TT faked with station rating.
- A macro layer. Interest rates, inflation, a business cycle, fuel prices. The player's
  debt is floating rate. A recession matters.
- Labour. Towns have wages and migration driven by real wages and amenities.
- Technology as S-curves per vehicle class rather than a fixed date list.
- Regulation, weather and seasons, strikes, as events with economic consequences.

## The stretch goal: a non-deterministic world

The simulation is deterministic. Non-determinism comes from outside, as events. An LLM is
given a structured digest of the world and returns an event from a strict schema: a strike
at a named industry for so many days, a demand shock on a good, a headline. The simulation
validates and applies it like any other command. The player reads it in the newspaper.
Because the sim never trusts the generator, a bad generation can never corrupt the world,
and the same seed with the same event log replays exactly.

## Two rules that keep both halves honest

Freightline is two loops at two cadences: building, which is tactile and minute to minute,
and the economy, which is read over months. Transport Tycoon had the first and left the
second empty. We want both, equally, so every feature passes two tests:

- Every engineering feature must change an economic decision. Signals are capacity,
  capacity is how much spread you can move before it collapses. If a piece of engineering
  changes no price and no margin, it is decoration.
- Every economic feature must have an engineering answer. A glut is answered by a new
  route, a scarce input by a feeder line, a recession by selling trucks. If the player
  cannot build their way out of an economic situation, it is a cutscene.

The route is the object on the seam: an engineered shape with a profit and loss. It gets
a first-class view.

## Where the timeline goes

The game starts in 1950 and does not end. Technology arrives as S-curves per vehicle
class. The later decades bring electrification, the nuclear chain, satellites as goods
and launch sites as stations, and eventually the solar system as a new map: nodes months
apart, cargo in transit priced at arrival, launch windows as seasons. None of that needs
new economic machinery. A market does not know whether it sits in a town or on Mars.
That is why the simulation's economy must never learn what a tile is: vehicles move along
links with a travel time and a cost, of which road tiles are the first kind.

## Non-goals

- A modern city-builder UI. If a screen would look at home in Cities: Skylines it is wrong.
- Realism for its own sake. Each model earns its place by changing a decision the player
  makes. If it does not, it is cut.
- Multiplayer, in the foreseeable future.
- A general-purpose engine. We build what this game needs.

## Scope control

The economy is unbounded; that is the danger. The rule is one mechanism at a time, proven
in the headless sim with a test and a ten-year run before it gets a pixel of UI.
