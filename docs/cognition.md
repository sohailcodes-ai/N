# N Genesis — Phase 8: Cognition

## Overview

Phase 8 introduces an agent cognition layer on top of the deterministic
simulation. The simulation remains authoritative at all times: agents may
**propose** actions but never mutate authoritative state directly.

```
WORLD STATE
    ↓
OBSERVATION            (bounded, read-only snapshot per agent)
    ↓
AGENT COGNITION        (provider proposes an intent)
    ↓
INTENT                 (typed proposal, e.g. Buy, SeekEmployment, QuitJob)
    ↓
VALIDATION             (checked against authoritative state)
    ↓
SIMULATION ACTION      (simulation-owned mutation only)
    ↓
STATE TRANSITION
    ↓
EVENT
```

## Design principles

- **Simulation is authoritative.** Cognition observes a bounded snapshot and
  proposes an `AgentIntent`. The simulation validates and executes. Nothing in
  the cognition path can mutate `AgentState`, company cash, market listings, or
  employment directly.
- **No LLMs required.** N runs completely offline. A `CognitionProvider` trait
  abstracts the decision source; the default implementation is a deterministic
  rule-based provider. An LLM adapter would implement the same trait in a later
  phase without changing the authority model.
- **Deterministic.** Same seed, same configuration, same world → identical
  decisions. No wall-clock, no OS entropy, no unordered iteration affecting
  outcomes.
- **Bounded observation.** Agents see only their own needs, money, inventory,
  employment, skills, location, local market aggregates, and goals — never the
  whole `World`.
- **Rejection is first-class.** Every intent passes validation; rejections are
  structured (`RejectionReason` enum), emitted as `IntentRejected` events, and
  can never mutate state.
- **Decision budget.** Not every agent decides every tick. A scheduler selects
  agents with decision pressure (critical needs, unemployment, financial stress,
  or a periodic heartbeat), capped by `max_decisions_per_tick`. Selection order
  is deterministic (pressure desc, agent id asc).

## Modules (all in `n-simulation/src/cognition/`)

| Module | Responsibility |
|--------|----------------|
| `observation.rs` | `AgentObservation` — bounded immutable snapshot; `World::observe_agent` |
| `intent.rs` | `AgentIntent`, `CognitionResult`, `RejectionReason`, `ValidationResult` |
| `validation.rs` | `World::validate_intent` — validates against authoritative state |
| `provider.rs` | `CognitionProvider` trait, `DeterministicRuleProvider`, `ManualCognitionProvider` |
| `scheduler.rs` | `DecisionScheduler` — pressure-based selection with budget |
| `goals.rs` | Lightweight goal helpers reused from `AgentState.goals` |
| `memory.rs` | `AgentMemory` — bounded per-agent memory (recent decisions, known prices, outcomes) |
| `action_executor.rs` | `World::execute_intent`, `World::process_cognition` — the tick pipeline step |

## CognitionProvider

```rust
pub trait CognitionProvider {
    fn name(&self) -> &str;
    fn decide(&mut self, observation: &AgentObservation) -> CognitionResult;
}
```

### DeterministicRuleProvider (default)

Survival-first deterministic rules:

1. Critical hunger/thirst with no stock and sufficient money → `Buy` one unit
   from the market.
2. Unemployed with savings below the safety threshold and job openings exist →
   `SeekEmployment`.
3. Unemployed with savings above the safety threshold → `SaveMoney`.
4. Fatigued off-hours → `Rest`.
5. Otherwise → `SearchOpportunity`.

It is stateless, pure, and used for testing, offline operation, and as the
fallback provider.

### ManualCognitionProvider

Programmable boundary holding a map of pre-decided intents keyed by agent id.
Used by tests and harnesses; serves as the template for a future external or
LLM-backed provider. No network, API keys, or paid services are involved.

## Typed intents

`AgentIntent` variants: `Rest`, `Eat`, `Drink`, `Work`, `Buy { resource,
quantity }`, `SeekEmployment`, `QuitJob`, `Move { district_id }`, `SaveMoney`,
`SearchOpportunity`.

Actions not supported by the existing simulation (agent-driven construction,
social interaction, agent-to-agent trading) are intentionally absent; no
placeholder intents exist.

## Validation

Every proposed intent is checked against authoritative state:

- `Buy` — agent exists, sufficient funds, market listing with enough quantity,
  inventory capacity not exceeded.
- `Work` — employed and within work hours.
- `SeekEmployment` — not already employed, openings available.
- `QuitJob` — currently employed.
- `Move` — target district exists.
- `Eat`/`Drink` — resource present in inventory.

Rejection reasons are a typed enum: `InsufficientFunds`, `MissingResource`,
`UnavailableResource`, `InvalidLocation`, `NotEmployed`, `NoAvailableJob`,
`AlreadySatisfied`, `CapacityExceeded`, `PolicyDenied`, `AgentNotFound`,
`UnknownIntent`.

Execution reuses existing systems: market purchases, consumption, employment
termination, location change. Money conservation and inventory invariants are
preserved because execution goes through the same code paths as the built-in
routines.

## Decision scheduler

`DecisionScheduler` holds `max_decisions_per_tick` (default 10),
`heartbeat_ticks` (default 1 day), and `last_decision_tick` per agent. Each
tick it scores agents by pressure and selects up to the budget, ordered
deterministically. All scheduler state lives in `SimulationState` and survives
snapshots.

## Goals and memory

Goals reuse the existing `AgentState.goals` (`Vec<String>`). The cognition step
maintains `obtain_food` and `find_employment` goals based on observed state;
they influence reporting but never bypass validation.

`AgentMemory` is bounded: last 10 decisions, known prices for tracked
resources (evicted when over 8 entries), last rejection, success/failure
counts. No conversation text or arbitrary world state is stored.

## Events

Cognition emits `IntentProposed`, `IntentValidated` (existing variants),
`IntentRejected`, `DecisionMade`, `AgentMoved`, and `GoalChanged`. Purely
informational intents (`SearchOpportunity`) do not propose events, keeping the
log from flooding.

## Persistence

Cognition configuration, scheduler state, agent memories, and pending manual
decisions are fields of `SimulationState` and are serialized with the rest of
the world. Snapshots restore deterministically:

```
run → snapshot → restore → continue
```

matches an uninterrupted run with the same seed and configuration.

The provider instance itself is not serialized: `DeterministicRuleProvider` is
stateless and reconstructed from config; `ManualCognitionProvider` state is
intended for tests only.

## Integration point

`World::process_cognition(tick)` runs at the end of each tick when
`cognition_config.enabled` is true. Cognition is **off by default**, so
existing behavior is preserved exactly. Enable with `World::enable_cognition()`.

## Extension path

A future LLM-backed provider implements `CognitionProvider` and receives the
same bounded `AgentObservation`. The simulation's validation and execution
layers are unchanged — an LLM can propose, but reality decides.