<div align="center">

<br>

# N

### a civilization that runs without AI.

<sub>An entire world. No LLM behind the curtain.</sub>

<br>

![Rust](https://img.shields.io/badge/built_with-Rust-000000?style=for-the-badge&logo=rust&logoColor=white)
![LLMs](https://img.shields.io/badge/LLMs-none-ff3b3b?style=for-the-badge)
![API keys](https://img.shields.io/badge/API_keys-0-ff3b3b?style=for-the-badge)
![Tests](https://img.shields.io/badge/tests-211_passing-2ea043?style=for-the-badge)
![Deterministic](https://img.shields.io/badge/same_seed-same_world-8957e5?style=for-the-badge)

<br>

</div>

---

> Everyone is building worlds where language models *pretend* to be people.
>
> **N is a world where nobody has to pretend.**

N is a persistent civilization built from systems, not models. Agents get hungry. They check their pockets. They work, earn, spend, trade, build, and go broke. Companies hire, pay wages, expand, and collapse. Markets move because someone wanted something and someone else had it.

No inference API. No cloud. No key. No model deciding what happens next.

**The world runs on its own rules. The consequences are real.**

<br>

## a day in N

An agent wakes up. Hunger is climbing and the inventory is empty.

It looks at the market, then at its own money. Food costs more than it did yesterday. It buys anyway.

The money leaves its wallet and lands with a seller. The food lands in its inventory. It eats, and hunger drops.

The seller now has revenue. The company that employs the seller uses it to pay wages, buy inputs, and keep the production line running. A worker gets paid, and tomorrow that worker will be hungry too.

One decision. A hundred consequences. Nothing scripted.

<br>

## one purchase, a whole economy

Nothing in N is a stat that changes on its own. Everything is a chain.

```mermaid
flowchart LR
    A[Agent gets hungry] --> B[Checks inventory]
    B --> C[Buys food]
    C --> D[Money moves to seller]
    D --> E[Company revenue]
    E --> F[Wages + inputs]
    F --> G[Production]
    G --> H[Market supply]
    H --> I[Prices shift]
    I --> A
```

Production burns real inputs and real labor. Goods have to exist before they can be sold. Money enters the economy through explicit activity and is conserved, so it can't appear or vanish unexplained. A soak test checks this over 10,000 ticks.

When a company turns a profit, it can go further:

```
profit > threshold  →  buys land  →  starts construction  →  invests money + labor
     →  building completes  →  capacity grows  →  property values move  →  the district changes
```

Break one link and the whole city feels it.

<br>

## the one rule

> ### Agents propose. The simulation decides.

An agent never *does* anything. It proposes an intent, and the world is free to say no.

```mermaid
flowchart TD
    W[World State] --> O[Observation]
    O --> C[Cognition]
    C --> I[Typed Intent]
    I --> V{Validation}
    V -- rejected --> R[Rejection event, with a reason]
    V -- valid --> X[Execution]
    X --> W
    R --> W
```

- Agents see only what their observations expose. No omniscience.
- Rejection is first-class. An agent can decide something the world refuses to execute, and that refusal is recorded.
- Cognition is pluggable: a deterministic rule provider by default, a manual provider for driving agents by hand, and **no model required**.
- Metrics watch the world. They are never allowed to change it.

<br>

## what's alive in there

| | |
|---|---|
| **Agents** | 50+ individuals with needs (hunger, thirst, fatigue), daily routines, skills that grow with diminishing returns, inventories with real capacity limits, goals, and bounded memory |
| **Companies** | 10+ firms that produce, hire, fire, pay wages, track profit, survive loss streaks, or go insolvent |
| **Districts** | 5 districts with roads, parcels, zoning, ownership, typed buildings, housing, and live capacity metrics |
| **Economy** | Typed resources, production recipes, market listings, supply and demand pricing, a competitive labor market, wage-based job selection |
| **Society** | Relationships, trust, familiarity, cooperation, and conflict |
| **Memory** | Append-only event history, versioned snapshots, exact RNG state, deterministic replay |

<br>

## same seed. same world. every time.

Determinism isn't a feature of N. It's a constraint on every line of it.

```
same seed + same initial state + same config + same inputs
        ═══►  same state · same events · same metrics · same future
```

Snapshots capture the world, the clock, and the exact RNG state, so a run can be frozen and resumed without a single divergence:

```
run  →  snapshot  →  shutdown  →  restore  →  continue (identically)
```

That makes every interesting moment *reproducible*. A one-off trajectory is an anecdote. A behavior that shows up across seeds is a result.

<br>

## the lab

N isn't only a world. It's a place to run experiments on one.

Perturbations are applied from outside the simulation by the experiment runner, never hidden inside its rules:

- 🌾 **Food supply shocks**
- 💸 **Wage shocks**
- 🏭 **Production shocks**
- 💰 **Agent money shocks**

Then ask the world questions:

```
What happens when food production drops 30%?
Does the market recover, and how fast?
Does unemployment spike? Do prices?
Do agents change what they buy?
Does inequality rise?
Do districts start to specialize?
Do agents with different histories diverge?
Does cognition actually change the macro outcome?
```

Run the same experiment across many deterministic seeds and compare the distributions: mean, variance, standard deviation, Gini coefficient, wealth histograms, time series, agent trajectories.

<br>

## receipts

Claims are cheap. These are measured.

| Workload | Result |
|---|---|
| Test suite (`cargo test -p n-simulation`) | **211 passing, 0 failing** |
| Long-run soak | 10,000 ticks, invariants hold |
| 500 agents × 100 ticks | ~852 ms (release) |
| Same, with cognition on | ~871 ms, about **2% overhead** |
| 30-day soak | ~25 s (release) |

The invariants checked over long runs: **money conservation**, **bounded needs**, **employment consistency**, **bounded trajectory history**.

<br>

## run it

```powershell
# the full civilization, cognition on
cargo run -p n-simulation --release -- --headless --cognition --seed 42

# the same world, cognition off
cargo run -p n-simulation --release -- --headless --seed 42
```

Change the seed and you get a different world. Keep it and you get the same one, forever.

```powershell
cargo test -p n-simulation --release   # the whole suite
cargo clippy --workspace --tests
cargo fmt --all --check
```

> Requires the Rust toolchain. On Windows, you also need the Visual Studio 2022 Build Tools with the C++ workload.

<!-- TODO: drop a real terminal capture or GIF of a run here. A real one beats any description. -->

<br>

## under the hood

```
crates/
├── simulation/            the authoritative core
│   └── src/
│       ├── agents/        needs, routines, skills, inventory
│       ├── cognition/     observation → intent → validation
│       ├── company/       production, hiring, insolvency
│       ├── construction/  land, projects, buildings
│       ├── economy/       markets, pricing, wages
│       ├── events/        the append-only record of everything
│       ├── metrics/       observation only, never mutation
│       ├── property/      parcels, zoning, ownership
│       └── resources/     typed, physical, conserved
└── api/                   an interface around the core, never a second engine
```

Deep dives live in [`docs/`](docs/): [architecture](docs/architecture.md) · [agents](docs/agents.md) · [simulation](docs/simulation.md) · [economy](docs/economy.md) · [employment](docs/employment.md) · [property](docs/property.md) · [cognition](docs/cognition.md) · [emergence](docs/emergence.md)

<br>

## where it's going

```
✅  Phase 1   Engine foundation
✅  Phase 2   Needs, routines, inventory, skills
✅  Phase 3   Resources, production, markets
✅  Phase 4   Advanced market dynamics
✅  Phase 5   Employment, labor, ownership
✅  Phase 6   Property, buildings, construction
✅  Phase 7   Events, persistence, replay
✅  Phase 8   Agent cognition
✅  Phase 9   Emergent behavior and experiments
🔄  Phase 10  See it: live API, dashboard, visualization
```

The civilization already lives. Phase 10 is about **watching it**: live controls, event streaming, agent / company / district inspection, historical charts, trajectory views, experiment comparison, and snapshot and replay controls.

The core headless simulation runs today. The API and browser dashboard are still going through Windows runtime integration.

The dashboard will stay an interface around the Rust core. It will never become a second simulation.

<br>

## the ten laws of N

1. **The simulation is authoritative.** Agents propose, the world decides.
2. **Determinism matters.** Same inputs, same world.
3. **Resources are physical.** Inputs get consumed. Outputs get produced.
4. **Money has a causal path.** It never appears from nowhere.
5. **Cognition is bounded.** Agents only know what they observe.
6. **Rejection is real.** A decision isn't an outcome.
7. **Metrics observe.** Measuring never changes the world.
8. **Experiments are reproducible.** Interesting isn't enough. It has to repeat.
9. **No fake intelligence.** No model is hiding behind the behavior.
10. **Complexity emerges.** You don't hardcode a civilization. You build the conditions for one.

<br>

---

<div align="center">

<br>

**N Genesis**

*the world runs. nobody told it what to do.*

<br>

</div>
