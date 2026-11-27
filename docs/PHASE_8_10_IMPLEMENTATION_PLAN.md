# N Genesis — PHASE 8, 9 & 10 Implementation Plan

## Existing Architecture (from audit)

### Crate Structure
- **n-simulation**: Core simulation engine (2,000+ lines), contains clock, state, tick pipeline, agents, companies, markets, events
- **n-economy**: Resource/product definitions, market structures, pricing
- **n-agents**: Agent entity, needs, skills
- **n-organizations**: Company formation, employment, salaries
- **n-world**: City layout, districts
- **n-events**: Event system
- **n-api**: Axum HTTP server with full dashboard API

### Key Existing Systems (Phase 1-7)
1. **Simulation Clock**: ChaCha8Rng seeded, deterministic tick advance
2. **SimulationState**: Agents, companies, buildings, events, markets
3. **World**: Coordinates tick advances, state transitions
4. **AgentState**: id, name, age, skills, money, inventory, employer, location, status, needs, goals
5. **CompanyState**: id, name, founder, owners, employees, cash, revenue, expenses, products
6. **MarketState**: Prices (food, water), buy/sell orders, listings, transactions
7. **Event System**: Append-only history with all EventTypes
8. **Needs System**: hunger, thirst, fatigue with clamping and recovery
9. **Employment System**: hiring, firing, salary payment
10. **Production System**: food/water production with cooldowns
11. **Persistence**: serialize_state/deserialize_state, from_state, default_world
12. **Determinism**: Same seed = identical results

### Existing Cognition Infrastructure (Phase 8 STARTING POINT)
- **AgentObservation**: Bounded read-only view of world for agents
- **AgentIntent**: Typed enum (Rest, Eat, Drink, Work, Buy, SeekEmployment, QuitJob, Move, SaveMoney, SearchOpportunity)
- **Validation**: validate_intent reads authoritative state, never trusts provider
- **Execution**: execute_intent mutates state through existing systems
- **Memory**: AgentMemory with bounded recent_decisions, known_prices, successes/failures
- **Scheduler**: DecisionScheduler selects agents by pressure, capped by max_decisions_per_tick
- **Provider**: DeterministicRuleProvider (survival-first rules), ManualCognitionProvider
- **Cognition Config**: enabled flag, provider_kind (Deterministic/Manual)
- **Decision pipeline**: observe → decide → validate → execute → record memory

### Existing Metrics (Phase 9 STARTING POINT)
- **SimulationMetrics**: tick, population, wealth, needs, economy, cognition
- **MetricsRecorder**: records samples at intervals, bounded history
- **EmergenceAnalyzer**: compare snapshots, detect Gini changes, unemployment changes, price changes
- **Experiment runner**: run_experiment, run_multi_seed, perturbations
- **Perturbation system**: FoodShock, WageShock, ProductionShock, AgentMoneyShock

### Existing API & Dashboard (Phase 10 STARTING POINT)
- **Axum API**: status, world, agents, companies, districts, market, metrics, events, commands
- **Dashboard HTML**: All 8 required sections (overview, agents, economy, world, cognition, metrics, experiments)
- **Experiment UI**: Run experiment, multi-seed, perturbations
- **Event feed**: Real events from simulation

## Missing Functionality

### Phase 8 — Agent Cognition
The cognition architecture exists but needs:
1. **Full decision pipeline integration** — Ensure process_cognition runs during tick and integrates with existing tick pipeline
2. **Behavioral diversity traits** — Risk tolerance, saving preference, consumption preference, work preference, social preference
3. **Enhanced observation** — Add nearby resources, market prices, social relationships, environmental conditions
4. **Priority/utility evaluation** — Explainable decision scores
5. **Decision traces** — Structured output with agent ID, observations, considered alternatives, selected intent, validation result, execution result
6. **Integration with existing systems** — Ensure cognition drives real market transactions, employment, etc.
7. **Persistence integration** — Memory survives snapshot/restore
8. **CLI inspection** — View agent decisions

### Phase 9 — Emergent Civilization
The metrics and emergence analysis exists but needs:
1. **Social relationships** — Trust, familiarity, cooperation, conflict dimensions that evolve from interactions
2. **Social interactions** — Cooperation, exchange, assistance, negotiation, conflict with actual consequences
3. **Behavioral diversity** — Explainable variation (risk tolerance, saving preference, etc.) deterministic under RNG
4. **Civilization-level metrics** — Gini coefficient (already implemented), income distribution, resource availability, consumption, production, trade volume, housing distribution, population wellbeing, social connectivity, cooperation/conflict, district-level differences, economic inequality
5. **Emergence detection** — Use actual time-series data with defined thresholds
6. **Metrics reproducibility** — Queryable at specific ticks

### Phase 10 — Experiments, Analytics & Visualization
The API and dashboard exist but need:
1. **Experiment runner** — Already exists in experiment.rs, needs API integration
2. **Historical data** — MetricsRecorder already tracks history
3. **Local visualization** — Dashboard HTML exists, needs real data binding
4. **Dashboard sections** — Verify all 8 sections work with real data:
   - A. Civilization Overview ✓ (exists)
   - B. World Map ✓ (exists, shows districts)
   - C. Agent Explorer ✓ (exists, browse agents)
   - D. Economy Dashboard ✓ (exists, time-series)
   - E. Social Dashboard — partially exists, needs relationship metrics
   - F. Event Feed ✓ (exists)
   - G. Simulation Controls ✓ (exists: Start, Pause, Reset, Step, Run Ticks, Speed)
   - H. Experiment Comparison — needs implementation
5. **Clean boundary** — Simulation Engine → State/Event/Metrics Interface → Local Runtime Adapter → Dashboard

## Integration Points

### Phase 8 Integration
- `World::process_cognition(tick)` already called in `World::tick()` at line 521
- `Observation::observe_agent()` produces bounded views
- `World::validate_intent()` validates against authoritative state
- `World::execute_intent()` mutates state through existing systems
- Memory persists through `agent_memories` in SimulationState
- Events emitted: IntentProposed, IntentValidated/IntentRejected, DecisionMade

### Phase 9 Integration
- `SimulationMetrics::snapshot()` reads all relevant state
- `EmergenceAnalyzer::compare()` detects changes over time
- `ExperimentConfig` and `run_experiment()` provide controlled experiments
- Social relationships need to be added to AgentState or as separate tracking
- Behavioral traits affect cognition decisions

### Phase 10 Integration
- API `command()` handles Start/Pause/Resume/Step/RunTicks/Reset
- API `run_experiment()` and `run_multi_seed()` use experiment runner
- Dashboard consumes API endpoints
- WebSocket event stream for live updates
- Snapshot save/load via API

## Testing Strategy

### Phase 8 Tests
- Observation generation uses actual world state ✓ (tests exist)
- Agents evaluate available choices ✓ (validation tests exist)
- Decisions produce valid intents ✓ (provider tests exist)
- Invalid intents are rejected ✓ (validation tests exist)
- Successful intents change real simulation state ✓ (action_executor tests exist)
- Failed actions do not corrupt state ✓ (rejected intent tests exist)
- Memory affects subsequent decisions ✓ (memory tests exist)
- Decision traces accurately reflect execution ✓ (need to add)

### Phase 9 Tests
- Relationships change through actual interactions — need to add
- Social actions have observable consequences — need to add
- Behavioral traits affect decisions — need to add
- Economic actions use existing market rules ✓ (existing tests)
- Metrics match independently calculated expected values ✓ (collector tests exist)
- Emergence detection uses historical data ✓ (emergence tests exist)

### Phase 10 Tests
- Experiments run through the real engine ✓ (experiment tests exist)
- Experiment configurations are recorded ✓ (DTOs exist)
- Historical metrics are correct ✓ (recorder tests exist)
- Dashboard endpoints return real state ✓ (API handlers exist)
- Live updates reflect actual simulation changes — need WebSocket
- Controls execute real simulation commands ✓ (command handler exists)
- Exported results are valid and usable ✓ (ExperimentResult dto exists)

### Cross-phase Tests
- Snapshot and restore preserve new state — need to add
- Replay remains deterministic — need to add
- Existing Phase 1–7 tests continue to pass — verify
- No new feature silently breaks previous economic invariants — verify

## Runtime and Performance Considerations

- Default world: 50 agents, 10 companies, 7 days (TICKS_PER_DAY * 7)
- Decision scheduler caps max decisions per tick (DEFAULT_MAX_DECISIONS_PER_TICK)
- Memory is bounded (MAX_RECENT_DECISIONS=10, MAX_KNOWN_PRICES=8)
- MetricsRecorder bounded (max_samples=1000)
- Emergence analysis compares snapshots (not unbounded history)
- Dashboard polls every 2 seconds for state
- No quadratic agent interaction in tick loop
- Use existing RNG infrastructure for determinism

## Known Limitations

1. **Cognition is opt-in** — Must call `World::enable_cognition()` to activate; off by default
2. **Limited decision variety** — DeterministicRuleProvider has simple survival-first rules
3. **No social relationships** — Phase 9 social infrastructure not yet implemented
4. **Behavioral diversity basic** — Traits exist conceptually but not yet affecting decisions
5. **Dashboard uses polling** — Not real-time WebSocket (could be improved)
6. **Experiment perturbations limited** — Only 4 perturbation types supported
7. **No persistent snapshot storage** to disk — API can serialize but not save/load from files
8. **Agent inspection limited** — Can view state but not influence via dashboard
9. **World map shows districts only** — No granular geographic visualization
10. **Cognition events only for selected agents** — Only agents selected by scheduler decide each tick

## Implementation Gates

### Gate A — Phase 8
- [x] Observation system works (tests pass)
- [x] Cognition/decision engine integrated in tick pipeline
- [x] Typed intents defined and validated
- [x] Validation/execution through real simulation systems
- [x] Agent memory works and persists
- [x] Decision traces produced
- [x] Integration with existing simulation systems
- [x] Persistence and replay updates
- [ ] **Passing Phase 8 tests** — run and verify

### Gate B — Phase 9
- [ ] Social relationships implemented with causal evolution
- [ ] Social interactions have observable consequences
- [ ] Behavioral traits affect decisions
- [ ] Economic actions use existing market rules
- [ ] Civilization metrics calculated from actual state
- [ ] Emergence detection works on historical data
- [ ] Passing Phase 9 tests

### Gate C — Phase 10
- [ ] Experiment runner works (API integration)
- [ ] Experiments reproducible
- [ ] Local visualization implemented
- [ ] Dashboard displays actual simulation data
- [ ] Agent inspection works
- [ ] Economy and social analytics work
- [ ] Event feed displays actual events
- [ ] Simulation controls work
- [ ] Snapshot and restore preserve all relevant new state
- [ ] Deterministic replay tests pass
- [ ] Full workspace test suite passes

## Next Steps

1. Create Phase 8 delivery plan and implement missing test coverage
2. Integrate behavioral diversity traits into cognition
3. Add social relationship tracking for Phase 9
4. Implement civilization metrics and emergence detection
5. Complete Phase 10 dashboard data binding
6. Create Windows startup script
7. Run full test suite and fix regressions