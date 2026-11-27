use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio::sync::Mutex;

use n_simulation::{
    metrics::{
        run_experiment, run_multi_seed, aggregate, ExperimentConfig, MetricsRecorder, Perturbation,
        TrajectoryTracker,
    },
    metrics::distribution::sorted_counts,
    AgentIntent, CognitionConfig, ProviderKind, World,
};

use crate::dto::{
    agent_dto, agent_detail_dto, CommandDto, CommandResultDto, CompanyDto, CognitionDto,
    DistrictDto, EventDto, MarketDto, MetricsDto, PageDto, PerturbationDto, StatusDto,
};

/// Maximum ticks a single run-ticks command may advance (safety bound).
pub const MAX_RUN_TICKS: u64 = 10_000;

/// The authoritative simulation session.
///
/// The session owns the [`World`] and is the only entity allowed to mutate
/// it. All external mutation flows through [`SimulationSession::command`],
/// which is serialized by an [`Mutex`] so concurrent API handlers can never
/// corrupt authoritative state. Read-only queries borrow the world without
/// mutating it.
///
/// The session is deterministic: given the same seed, initial state, command
/// sequence, and configuration, it produces identical results whether driven
/// directly or through the API.
#[derive(Debug)]
pub struct SimulationSession {
    pub world: World,
    pub running: bool,
    pub speed: f64,
    pub seed: u64,
    pub num_agents: u32,
    pub num_companies: u32,
    pub next_event_index: usize,
    pub event_tx: broadcast::Sender<EventDto>,
    pub metrics_recorder: MetricsRecorder,
    pub trajectory_tracker: Option<TrajectoryTracker>,
}

impl SimulationSession {
    /// Create a new session for a freshly initialized world.
    pub fn new(seed: u64, num_agents: u32, num_companies: u32) -> Self {
        let world = World::initialize(seed, num_agents, num_companies);
        let num_agents = num_agents.max(1);
        let num_companies = num_companies.max(1);
        let (event_tx, _rx) = broadcast::channel(4096);
        let metrics_recorder = MetricsRecorder::new(n_simulation::clock::TICKS_PER_DAY);
        // Track a small bounded set of agents for trajectory observation.
        let tracked: Vec<String> = (0..3usize.min(num_agents as usize))
            .map(|i| format!("agent-{:04}", i))
            .collect();
        let trajectory_tracker = Some(TrajectoryTracker::new(
            tracked,
            500,
            n_simulation::clock::TICKS_PER_HOUR,
        ));

        let mut s = Self {
            world,
            running: false,
            speed: 1.0,
            seed,
            num_agents,
            num_companies,
            next_event_index: 0,
            event_tx,
            metrics_recorder,
            trajectory_tracker,
        };
        s.record_metrics();
        s
    }

    /// Seed used to initialize this session.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Whether the session is in "running" mode (client may auto-step).
    pub fn running(&self) -> bool {
        self.running
    }

    /// Current tick.
    pub fn current_tick(&self) -> u64 {
        self.world.state.tick
    }

    /// Advance the simulation by one tick, broadcasting new events and
    /// recording metrics/trajectory samples.
    pub fn tick(&mut self) {
        let tick = self.world.state.tick;
        self.world.tick();

        // Broadcast new events produced by this tick.
        let events = &self.world.state.events;
        while self.next_event_index < events.len() {
            let e = &events[self.next_event_index];
            let _ = self.event_tx.send(EventDto::from(e));
            self.next_event_index += 1;
        }

        self.record_metrics();
        self.record_trajectory(tick + 1);
    }

    /// Advance by `n` ticks.
    pub fn run_ticks(&mut self, n: u64) {
        for _ in 0..n {
            self.tick();
        }
    }

    /// Execute a typed command. Returns a structured result.
    ///
    /// Commands are the only supported mutation path. This method is
    /// deterministic: the same command on the same state produces the same
    /// state transition.
    pub fn command(&mut self, cmd: CommandDto) -> CommandResultDto {
        match cmd {
            CommandDto::Start => {
                self.running = true;
                CommandResultDto::Ok {
                    detail: "simulation started".to_string(),
                }
            }
            CommandDto::Pause => {
                self.running = false;
                CommandResultDto::Ok {
                    detail: "simulation paused".to_string(),
                }
            }
            CommandDto::Resume => {
                self.running = true;
                CommandResultDto::Ok {
                    detail: "simulation resumed".to_string(),
                }
            }
            CommandDto::Step { ticks } => {
                let n = ticks.unwrap_or(1).clamp(1, MAX_RUN_TICKS);
                self.run_ticks(n);
                CommandResultDto::Ok {
                    detail: format!("advanced {} tick(s)", n),
                }
            }
            CommandDto::RunTicks { ticks } => {
                let n = ticks.clamp(1, MAX_RUN_TICKS);
                self.run_ticks(n);
                CommandResultDto::Ok {
                    detail: format!("advanced {} tick(s)", n),
                }
            }
            CommandDto::SetSpeed { speed } => {
                self.speed = speed.clamp(0.1, 60.0);
                CommandResultDto::Ok {
                    detail: format!("speed set to {}", self.speed),
                }
            }
            CommandDto::Reset {
                seed,
                num_agents,
                num_companies,
            } => {
                let seed = seed.unwrap_or(self.seed);
                let num_agents = num_agents.unwrap_or(self.num_agents).max(1);
                let num_companies = num_companies.unwrap_or(self.num_companies).max(1);
                let mut new_session = Self::new(seed, num_agents, num_companies);
                new_session.running = self.running;
                new_session.speed = self.speed;
                *self = new_session;
                CommandResultDto::Ok {
                    detail: format!("world reset (seed={})", seed),
                }
            }
            CommandDto::SaveSnapshot { label: _ } => {
                // Persistence is handled by the API layer; the session can
                // serialize on demand via snapshot_json().
                CommandResultDto::Ok {
                    detail: format!("snapshot ready at tick {}", self.current_tick()),
                }
            }
            CommandDto::LoadSnapshot { snapshot } => {
                match n_simulation::deserialize_state(&snapshot) {
                    Some(state) => {
                        let tick = state.tick;
                        let seed = state.metadata.seed;
                        let num_agents = state.agents.len() as u32;
                        let num_companies = state.companies.len() as u32;
                        let clock = n_simulation::clock::SimulationClock::new(seed, 1.0);
                        let mut world = World { state, clock };
                        if self.world.state.cognition_config.enabled {
                            world.enable_cognition();
                        }
                        let (event_tx, _rx) = broadcast::channel(4096);
                        let metrics_recorder = MetricsRecorder::new(
                            n_simulation::clock::TICKS_PER_DAY,
                        );
                        let tracked: Vec<String> = (0..3usize.min(num_agents as usize))
                            .map(|i| format!("agent-{:04}", i))
                            .collect();
                        let trajectory_tracker = Some(TrajectoryTracker::new(
                            tracked,
                            500,
                            n_simulation::clock::TICKS_PER_HOUR,
                        ));
                        *self = Self {
                            world,
                            running: self.running,
                            speed: self.speed,
                            seed,
                            num_agents,
                            num_companies,
                            next_event_index: 0,
                            event_tx,
                            metrics_recorder,
                            trajectory_tracker,
                        };
                        self.record_metrics();
                        CommandResultDto::Ok {
                            detail: format!("snapshot loaded at tick {}", tick),
                        }
                    }
                    None => CommandResultDto::Rejected {
                        code: "INVALID_SNAPSHOT".to_string(),
                        message: "could not deserialize snapshot".to_string(),
                    },
                }
            }
            CommandDto::EnableCognition { enabled } => {
                if enabled {
                    self.world.enable_cognition();
                } else {
                    self.world.state.cognition_config.enabled = false;
                }
                CommandResultDto::Ok {
                    detail: format!("cognition {}", if enabled { "enabled" } else { "disabled" }),
                }
            }
            CommandDto::SetProviderKind { kind } => {
                let kind = match kind.to_lowercase().as_str() {
                    "deterministic" => ProviderKind::Deterministic,
                    "manual" => ProviderKind::Manual,
                    _ => {
                        return CommandResultDto::Rejected {
                            code: "INVALID_PROVIDER".to_string(),
                            message: "provider must be 'deterministic' or 'manual'".to_string(),
                        };
                    }
                };
                self.world.state.cognition_config.provider_kind = kind;
                CommandResultDto::Ok {
                    detail: "provider kind set".to_string(),
                }
            }
            CommandDto::InjectManualDecision { agent_id, intent } => {
                if !self.world.state.cognition_config.enabled {
                    return CommandResultDto::Rejected {
                        code: "COGNITION_DISABLED".to_string(),
                        message: "cognition is disabled".to_string(),
                    };
                }
                let intent = match intent.to_lowercase().as_str() {
                    "rest" => AgentIntent::Rest,
                    "eat" => AgentIntent::Eat,
                    "drink" => AgentIntent::Drink,
                    "work" => AgentIntent::Work,
                    "seek_employment" => AgentIntent::SeekEmployment,
                    "quit_job" => AgentIntent::QuitJob,
                    "save_money" => AgentIntent::SaveMoney,
                    "search_opportunity" => AgentIntent::SearchOpportunity,
                    "move" => AgentIntent::Move {
                        district_id: "district-0".to_string(),
                    },
                    _ => {
                        return CommandResultDto::Rejected {
                            code: "INVALID_INTENT".to_string(),
                            message: "unknown intent".to_string(),
                        };
                    }
                };
                self.world
                    .state
                    .manual_cognition_decisions
                    .insert(agent_id.clone(), intent);
                CommandResultDto::Ok {
                    detail: format!("manual decision injected for {}", agent_id),
                }
            }
            CommandDto::ApplyPerturbation { perturbation } => {
                let p = match dto_perturbation_to_simulation(perturbation) {
                    Some(p) => p,
                    None => {
                        return CommandResultDto::Rejected {
                            code: "INVALID_PERTURBATION".to_string(),
                            message: "could not build perturbation".to_string(),
                        };
                    }
                };
                // Apply immediately at the next tick boundary.
                p.apply(&mut self.world);
                CommandResultDto::Ok {
                    detail: format!(
                        "perturbation applied at tick {}",
                        self.world.state.tick
                    ),
                }
            }
        }
    }

    // ─────────────────────────────────────────────────────────────────────
    // Read-only queries
    // ─────────────────────────────────────────────────────────────────────

    pub fn status(&self) -> StatusDto {
        let state = &self.world.state;
        let metrics = n_simulation::SimulationMetrics::snapshot(state);
        StatusDto {
            tick: self.current_tick(),
            running: self.running,
            speed: self.speed,
            seed: self.seed,
            num_agents: self.num_agents,
            num_companies: self.num_companies,
            total_agents: state.agents.len(),
            employed_agents: metrics.population.employed_agents,
            unemployed_agents: metrics.population.unemployed_agents,
            active_companies: metrics.economy.active_companies,
            total_world_money: metrics.wealth.total_world_money,
            food_price: metrics.economy.food_price,
            water_price: metrics.economy.water_price,
            cognition_enabled: state.cognition_config.enabled,
            cognition_decisions_attempted: state.cognition_stats.decisions_attempted,
            cognition_decisions_accepted: state.cognition_stats.decisions_accepted,
            cognition_decisions_rejected: state.cognition_stats.decisions_rejected,
        }
    }

    pub fn agents(&self, page: u64, limit: u64) -> PageDto<crate::dto::AgentDto> {
        let mut items: Vec<crate::dto::AgentDto> = self
            .world
            .state
            .agents
            .iter()
            .map(|(id, a)| {
                let outcome = self.world.state.agent_last_cognition.get(id);
                agent_dto(a, outcome)
            })
            .collect();
        items.sort_by(|a, b| a.id.cmp(&b.id));
        PageDto::paginate(items, page, limit)
    }

    pub fn agent(&self, id: &str) -> Option<crate::dto::AgentDetailDto> {
        self.world
            .state
            .agents
            .get(id)
            .map(|a| {
                let outcome = self.world.state.agent_last_cognition.get(id);
                agent_detail_dto(a, outcome)
            })
    }

    pub fn companies(&self) -> Vec<CompanyDto> {
        let mut items: Vec<CompanyDto> = self
            .world
            .state
            .companies
            .values()
            .map(CompanyDto::from)
            .collect();
        items.sort_by(|a, b| a.id.cmp(&b.id));
        items
    }

    pub fn company(&self, id: &str) -> Option<CompanyDto> {
        self.world.state.companies.get(id).map(CompanyDto::from)
    }

    pub fn districts(&self) -> Vec<DistrictDto> {
        let state = &self.world.state;
        let agent_counts = self.agents_per_district();
        let mut items: Vec<DistrictDto> = state
            .city
            .districts
            .values()
            .map(|d| DistrictDto {
                name: d.name.clone(),
                area: d.area,
                residents: d.residents,
                businesses: d.businesses,
                average_income: d.average_income,
                parcel_count: d.parcel_ids.len(),
                residential_capacity: d.residential_capacity,
                commercial_capacity: d.commercial_capacity,
                industrial_capacity: d.industrial_capacity,
                total_property_value: d.total_property_value,
                agents: *agent_counts.get(&d.name).unwrap_or(&0),
            })
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    pub fn market(&self) -> MarketDto {
        let state = &self.world.state;
        let mut listed_by_resource: HashMap<String, u32> = HashMap::new();
        for l in &state.markets.listings {
            *listed_by_resource
                .entry(l.resource.clone())
                .or_insert(0) += l.quantity;
        }
        let tx_count = state.markets.transactions.len();
        let tx_volume: f64 = state
            .markets
            .transactions
            .iter()
            .map(|t| t.total_cost)
            .sum();
        let food_price = state
            .markets
            .prices
            .get("food")
            .copied()
            .unwrap_or(n_simulation::resources::FOOD_BASE_PRICE);
        let water_price = state
            .markets
            .prices
            .get("water")
            .copied()
            .unwrap_or(n_simulation::resources::WATER_BASE_PRICE);
        let food_listed = listed_by_resource.get("food").copied().unwrap_or(0);
        let water_listed = listed_by_resource.get("water").copied().unwrap_or(0);
        let resources: Vec<crate::dto::MarketResourceDto> = listed_by_resource
            .into_iter()
            .map(|(resource, listed)| {
                let price = state
                    .markets
                    .prices
                    .get(&resource)
                    .copied()
                    .unwrap_or(0.0);
                crate::dto::MarketResourceDto {
                    resource,
                    price,
                    listed,
                }
            })
            .collect();
        MarketDto {
            food_price,
            water_price,
            food_listed,
            water_listed,
            transaction_count: tx_count,
            transaction_volume: tx_volume,
            resources,
            depth: state.markets.depth.clone(),
        }
    }

    pub fn metrics(&mut self) -> MetricsDto {
        self.record_metrics();
        MetricsDto::from(&n_simulation::SimulationMetrics::snapshot(&self.world.state))
    }

    pub fn metrics_history(&self) -> Vec<MetricsDto> {
        self.metrics_recorder
            .samples
            .iter()
            .map(MetricsDto::from)
            .collect()
    }

    pub fn cognition(&self) -> CognitionDto {
        let state = &self.world.state;
        let s = &state.cognition_stats;
        let attempts = s.decisions_attempted;
        let accepted = s.decisions_accepted;
        let rate = if attempts > 0 {
            accepted as f64 / attempts as f64
        } else {
            0.0
        };
        CognitionDto {
            enabled: state.cognition_config.enabled,
            provider_kind: format!("{:?}", state.cognition_config.provider_kind),
            decisions_attempted: attempts,
            decisions_accepted: accepted,
            decisions_rejected: s.decisions_rejected,
            acceptance_rate: rate,
            decisions_by_intent: sorted_counts(&s.decisions_by_intent),
            rejections_by_reason: sorted_counts(&s.rejections_by_reason),
        }
    }

    pub fn events(&self, page: u64, limit: u64) -> PageDto<EventDto> {
        let mut items: Vec<EventDto> = self
            .world
            .state
            .events
            .iter()
            .rev()
            .map(EventDto::from)
            .collect();
        PageDto::paginate(items, page, limit)
    }

    pub fn run_experiment(&self, config: crate::dto::ExperimentConfigDto) -> n_simulation::metrics::ExperimentResult {
        let sim_config = ExperimentConfig {
            seed: config.seed.unwrap_or(self.seed),
            num_agents: config.num_agents.unwrap_or(self.num_agents),
            num_companies: config.num_companies.unwrap_or(self.num_companies),
            ticks: config.ticks.unwrap_or(200),
            cognition_enabled: config.cognition_enabled.unwrap_or(true),
            sample_every: config.sample_every.unwrap_or(n_simulation::clock::TICKS_PER_DAY),
            perturbations: config
                .perturbation
                .map(dto_perturbation_to_simulation)
                .flatten()
                .into_iter()
                .collect(),
            tracked_agents: config.tracked_agents.unwrap_or_default(),
            trajectory_record_every: n_simulation::clock::TICKS_PER_HOUR,
            trajectory_max_points: 500,
        };
        run_experiment(&sim_config)
    }

    pub fn run_multi_seed(
        &self,
        seeds: Vec<u64>,
        config: crate::dto::ExperimentConfigDto,
    ) -> n_simulation::metrics::AggregatedMetrics {
        let mut base = ExperimentConfig {
            seed: config.seed.unwrap_or(self.seed),
            num_agents: config.num_agents.unwrap_or(self.num_agents),
            num_companies: config.num_companies.unwrap_or(self.num_companies),
            ticks: config.ticks.unwrap_or(200),
            cognition_enabled: config.cognition_enabled.unwrap_or(true),
            sample_every: config.sample_every.unwrap_or(n_simulation::clock::TICKS_PER_DAY),
            perturbations: config
                .perturbation
                .map(dto_perturbation_to_simulation)
                .flatten()
                .into_iter()
                .collect(),
            tracked_agents: config.tracked_agents.unwrap_or_default(),
            trajectory_record_every: n_simulation::clock::TICKS_PER_HOUR,
            trajectory_max_points: 500,
        };
        let mut results = Vec::new();
        for &seed in &seeds {
            base.seed = seed;
            results.push(run_experiment(&base));
        }
        aggregate(&results)
    }

    pub fn snapshot_json(&self) -> String {
        n_simulation::serialize_state(&self.world)
    }

    // ─────────────────────────────────────────────────────────────────────
    // Internals
    // ─────────────────────────────────────────────────────────────────────

    fn record_metrics(&mut self) {
        self.metrics_recorder
            .maybe_record(&self.world.state);
    }

    fn record_trajectory(&mut self, tick: u64) {
        if let Some(tracker) = self.trajectory_tracker.as_mut() {
            tracker.record(tick, &self.world);
        }
    }

    fn agents_per_district(&self) -> HashMap<String, usize> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for a in self.world.state.agents.values() {
            *counts.entry(a.location.clone()).or_insert(0) += 1;
        }
        counts
    }
}

/// Convert a DTO perturbation into the simulation perturbation.
fn dto_perturbation_to_simulation(p: PerturbationDto) -> Option<Perturbation> {
    match p.kind.to_lowercase().as_str() {
        "food_shock" => Some(Perturbation::FoodShock {
            tick: p.tick.unwrap_or(0),
            destruction: p.destruction.unwrap_or(0.5).clamp(0.0, 1.0),
        }),
        "wage_shock" => Some(Perturbation::WageShock {
            tick: p.tick.unwrap_or(0),
            company_id: p.company_id,
            wage_multiplier: p.wage_multiplier.unwrap_or(1.0).max(0.0),
        }),
        "production_shock" => Some(Perturbation::ProductionShock {
            tick: p.tick.unwrap_or(0),
            company_id: p.company_id?,
            input_fraction: p.input_fraction.unwrap_or(0.5).clamp(0.0, 1.0),
        }),
        "agent_money_shock" => Some(Perturbation::AgentMoneyShock {
            tick: p.tick.unwrap_or(0),
            agent_id: p.agent_id?,
            delta: p.delta.unwrap_or(0.0),
        }),
        _ => None,
    }
}

impl Clone for SimulationSession {
    fn clone(&self) -> Self {
        Self {
            world: self.world.clone(),
            running: self.running,
            speed: self.speed,
            seed: self.seed,
            num_agents: self.num_agents,
            num_companies: self.num_companies,
            next_event_index: self.next_event_index,
            event_tx: self.event_tx.clone(),
            metrics_recorder: self.metrics_recorder.clone(),
            trajectory_tracker: self.trajectory_tracker.clone(),
        }
    }
}
