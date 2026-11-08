# N Genesis — Phase 9: Emergence

## Overview

Phase 9 adds an **emergence / measurement layer** on top of the deterministic
simulation. It does not add another authority layer, does not script outcomes,
and does not use LLMs.

The core question Phase 9 answers is:

> Can complex population-level behaviour emerge from simple agents operating
> under local constraints, goals, needs, resources, markets, employment,
> geography, memory, and cognition?

The simulation generates the behaviour; Phase 9 measures it.

```
                 ┌──────────────────────┐
                 │      WORLD STATE     │
                 └──────────┬───────────┘
                            │
                            ▼
                 ┌──────────────────────┐
                 │      AGENT LOOP      │
                 │ observe → decide     │
                 │ validate → execute   │
                 └──────────┬───────────┘
                            │
                            ▼
                 ┌──────────────────────┐
                 │      EVENTS          │
                 └──────────┬───────────┘
                            │
                            ▼
                 ┌──────────────────────┐
                 │   METRICS / STATS    │
                 └──────────┬───────────┘
                            │
                            ▼
                 ┌──────────────────────┐
                 │ EMERGENT PHENOMENA   │
                 └──────────────────────┘
```

The metrics layer only **observes** the simulation. It never mutates
authoritative state.

## What Phase 9 is NOT

- an LLM or AI API integration
- a personality or behaviour generator
- random or scripted behaviour
- fake "emergence" manufactured by special rules
- a visualization or dashboard project
- a second simulation engine for experiments

The role of Phase 9 is to create the **conditions and measurement apparatus**
under which macro behaviour can arise from existing mechanics, and to report
what actually happens.

## Modules (all in `n-simulation/src/metrics/`)

| Module | Responsibility |
|--------|----------------|
| `distribution.rs` | Mean, median, min, max, sum, percentiles, histogram buckets, Gini coefficient |
| `collector.rs` | `SimulationMetrics` snapshot (pure read from `&SimulationState`), `MetricsRecorder` time-series collector |
| `timeseries.rs` | Generic bounded `TimeSeries<T>` tick-indexed series |
| `experiment.rs` | `ExperimentConfig`, `run_experiment`, `run_multi_seed`, `MultiSeedResult`, `AggregatedMetrics` |
| `perturbation.rs` | `Perturbation` enum (food/wage/production/money shocks) applied as external experimental inputs |
| `trajectory.rs` | Bounded per-agent `AgentTrajectory` and `TrajectoryTracker` (money, inventory, needs, employment, district, intent outcomes) |
| `emergence.rs` | Deterministic comparison helpers (`MetricChange`, inequality/unemployment/price/hunger change detection) |
| `report.rs` | Machine-readable `ExperimentReport` and `MultiSeedReport` (Serde serializable) |

## Metrics

### Population
- total, employed, unemployed, housed agents
- agents per district and per status

### Wealth
- total money, average, median, min, max
- Gini coefficient (wealth concentration)
- wealth histogram buckets
- company cash total, profitable/unprofitable/closed companies

### Needs
- average hunger, thirst, fatigue
- agents above critical thresholds

### Economy
- total transactions and volume
- food/water prices
- food/water listed on market
- active companies

### Cognition
- decisions attempted / accepted / rejected
- acceptance rate
- decisions by intent type
- rejections by reason

All metrics are computed deterministically: values are sorted before
aggregation so results do not depend on `HashMap` iteration order.

## Time-series metrics

`MetricsRecorder` records a `SimulationMetrics` sample at a configurable tick
interval (`sample_every`), with bounded history (`max_samples`). Tick 0 is
always recorded as the baseline. A single snapshot does not prove emergence;
time series show whether behaviour changes over time.

## Experiment runner

`run_experiment(config)` runs one deterministic simulation:

1. `World::initialize(seed, num_agents, num_companies)`
2. Optionally enable cognition
3. For each tick: `world.tick()`, then apply perturbations scheduled for that tick
4. Record metrics samples and agent trajectories

The same config + seed always produces the identical trajectory and metrics.
Cognition is controllable per experiment, so you can compare "cognition on"
versus "cognition off" runs.

`run_multi_seed(seeds, base)` runs the same configuration over multiple
deterministic seeds and aggregates the outcomes (mean Gini, mean wealth, mean
unemployment, etc.), so you can distinguish a real pattern from one lucky
trajectory.

## Controlled perturbations

Perturbations are intentional experimental inputs, **not** simulation rules.
They are applied by the experiment runner between ticks and directly mutate
authoritative state as an external input. Each is clearly demarcated:

- `FoodShock { tick, destruction }` — destroys a fraction of food stock
- `WageShock { tick, company_id, wage_multiplier }` — changes wages
- `ProductionShock { tick, company_id, input_fraction }` — reduces production inputs
- `AgentMoneyShock { tick, agent_id, delta }` — changes one agent's money

Example experiment: apply a `FoodShock` at tick 1000, then measure food
prices, agent hunger, inventory, and company profitability before and after.

## Agent trajectory tracking

`TrajectoryTracker` records bounded per-agent history (money, food, water,
needs, employment, district, last intent outcome) at a configurable interval.
Only tracked agents are recorded, so memory is O(tracked × max_points).

## Emergent phenomena to investigate

Phase 9 provides measurement, not conclusions. Candidate phenomena:

- **Economic specialization** — do agents concentrate into different productive
  roles given skills, wages, and opportunities? (occupation, skill, wage
  distributions)
- **Wealth stratification** — does unequal wealth emerge? (Gini, median vs
  mean, wealth buckets)
- **Market response** — does a local supply shock propagate? (prices,
  inventory, purchasing, company outcomes)
- **District differentiation** — do districts become economically different?
  (population, wealth, employment, production per district)
- **Behavioural divergence** — do initially similar agents diverge? (tracked
  trajectories)

Detection helpers in `emergence.rs` compare two snapshots and report directional
metric changes (e.g. "Gini increased", "unemployment increased"). These are
observations, not grand conclusions.

## Reports

`ExperimentReport` and `MultiSeedReport` are Serde-serializable, suitable for
machine-readable JSON output. Human-readable charting/reporting can be layered
on later (Phase 10 dashboard).

## Determinism

- same seed + same config + same experiment = same result
- running the same experiment twice produces identical structured results
- snapshot/resume of the world state preserves metrics (metrics are derived
  from world state)
- multi-seed experiments are reproducible

No system time, OS entropy, network, or unordered iteration affects results.

## Performance

Metrics are incremental reads from world state and bounded in memory. The
30-day soak test and 500-agent performance smoke test both pass with metrics
and cognition enabled, with no meaningful slowdown versus Phase 8.

## Known limitations

- Metrics are cumulative over the run; per-tick deltas are computed by
  differencing consecutive time-series samples.
- Trajectory intent recording relies on the last cognition outcome per agent,
  which is only populated when cognition is enabled.
- Perturbations are experimental inputs applied by the runner; they are not
  part of the simulation's authority model.
