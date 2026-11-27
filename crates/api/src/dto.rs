use serde::{Deserialize, Serialize};

use n_simulation::metrics::SimulationMetrics;

// ────────────────────────────────────────────────────────────────────────────
// Status / overview
// ────────────────────────────────────────────────────────────────────────────

/// Maximum number of agents returned in a single list page.
pub const MAX_PAGE_SIZE: u64 = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusDto {
    pub tick: u64,
    pub running: bool,
    pub speed: f64,
    pub seed: u64,
    pub num_agents: u32,
    pub num_companies: u32,
    pub total_agents: usize,
    pub employed_agents: usize,
    pub unemployed_agents: usize,
    pub active_companies: usize,
    pub total_world_money: f64,
    pub food_price: f64,
    pub water_price: f64,
    pub cognition_enabled: bool,
    pub cognition_decisions_attempted: u64,
    pub cognition_decisions_accepted: u64,
    pub cognition_decisions_rejected: u64,
}

/// Paginated wrapper.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PageDto<T> {
    pub items: Vec<T>,
    pub total: usize,
    pub page: u64,
    pub limit: u64,
    pub has_more: bool,
}

impl<T> PageDto<T> {
    pub fn paginate(mut items: Vec<T>, page: u64, limit: u64) -> Self {
        let total = items.len();
        let limit = limit.clamp(1, MAX_PAGE_SIZE);
        let page = page.max(1);
        let start = ((page - 1) * limit) as usize;
        let end = start.min(total).saturating_add(limit as usize).min(total);
        let page_items = items.drain(start..end).collect();
        Self {
            items: page_items,
            total,
            page,
            limit,
            has_more: end < total,
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Agents
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDto {
    pub id: String,
    pub name: String,
    pub age: u8,
    pub location: String,
    pub status: String,
    pub money: f64,
    pub hunger: f64,
    pub thirst: f64,
    pub fatigue: f64,
    pub food: u32,
    pub water: u32,
    pub employer: Option<String>,
    pub housing_id: Option<String>,
    pub employed: bool,
    pub critical_need: bool,
    pub last_intent: Option<String>,
    pub last_intent_accepted: Option<bool>,
    pub last_rejection_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentDetailDto {
    pub id: String,
    pub name: String,
    pub age: u8,
    pub location: String,
    pub status: String,
    pub money: f64,
    pub hunger: f64,
    pub thirst: f64,
    pub fatigue: f64,
    pub food: u32,
    pub water: u32,
    pub food_capacity: u32,
    pub water_capacity: u32,
    pub employer: Option<String>,
    pub housing_id: Option<String>,
    pub skills: Vec<(String, f64)>,
    pub goals: Vec<String>,
    pub memories: Vec<String>,
    pub last_intent: Option<String>,
    pub last_intent_accepted: Option<bool>,
    pub last_rejection_reason: Option<String>,
}

// ────────────────────────────────────────────────────────────────────────────
// Companies
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyDto {
    pub id: String,
    pub name: String,
    pub company_type: String,
    pub status: String,
    pub location: String,
    pub cash: f64,
    pub revenue: f64,
    pub expenses: f64,
    pub profit_loss: f64,
    pub wage: f64,
    pub employee_count: usize,
    pub desired_workforce: usize,
    pub active: bool,
    pub food: u32,
    pub water: u32,
    pub raw_food: u32,
    pub raw_water: u32,
    pub job_openings: usize,
}

// ────────────────────────────────────────────────────────────────────────────
// Districts
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistrictDto {
    pub name: String,
    pub area: f64,
    pub residents: u32,
    pub businesses: u32,
    pub average_income: f64,
    pub parcel_count: usize,
    pub residential_capacity: u32,
    pub commercial_capacity: u32,
    pub industrial_capacity: u32,
    pub total_property_value: f64,
    pub agents: usize,
}

// ────────────────────────────────────────────────────────────────────────────
// Markets
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketResourceDto {
    pub resource: String,
    pub price: f64,
    pub listed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketDto {
    pub food_price: f64,
    pub water_price: f64,
    pub food_listed: u32,
    pub water_listed: u32,
    pub transaction_count: usize,
    pub transaction_volume: f64,
    pub resources: Vec<MarketResourceDto>,
    pub depth: n_simulation::markets::MarketDepth,
}

// ────────────────────────────────────────────────────────────────────────────
// Metrics
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsDto {
    pub tick: u64,
    pub population: PopulationMetricsDto,
    pub wealth: WealthMetricsDto,
    pub needs: NeedsMetricsDto,
    pub economy: EconomyMetricsDto,
    pub cognition: CognitionMetricsDto,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PopulationMetricsDto {
    pub total_agents: usize,
    pub employed_agents: usize,
    pub unemployed_agents: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WealthMetricsDto {
    pub total_money: f64,
    pub average_money: f64,
    pub median_money: f64,
    pub gini: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeedsMetricsDto {
    pub average_hunger: f64,
    pub average_thirst: f64,
    pub average_fatigue: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EconomyMetricsDto {
    pub food_price: f64,
    pub water_price: f64,
    pub food_listed: u32,
    pub water_listed: u32,
    pub transaction_count: usize,
    pub transaction_volume: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CognitionMetricsDto {
    pub decisions_attempted: u64,
    pub decisions_accepted: u64,
    pub decisions_rejected: u64,
    pub acceptance_rate: f64,
    pub decisions_by_intent: Vec<(String, u64)>,
    pub rejections_by_reason: Vec<(String, u64)>,
}

impl From<&n_simulation::metrics::SimulationMetrics> for MetricsDto {
    fn from(m: &n_simulation::metrics::SimulationMetrics) -> Self {
        Self {
            tick: m.tick,
            population: PopulationMetricsDto {
                total_agents: m.population.total_agents,
                employed_agents: m.population.employed_agents,
                unemployed_agents: m.population.unemployed_agents,
            },
            wealth: WealthMetricsDto {
                total_money: m.wealth.total_money,
                average_money: m.wealth.average_money,
                median_money: m.wealth.median_money,
                gini: m.wealth.gini,
            },
            needs: NeedsMetricsDto {
                average_hunger: m.needs.average_hunger,
                average_thirst: m.needs.average_thirst,
                average_fatigue: m.needs.average_fatigue,
            },
            economy: EconomyMetricsDto {
                food_price: m.economy.food_price,
                water_price: m.economy.water_price,
                food_listed: m.economy.food_listed,
                water_listed: m.economy.water_listed,
                transaction_count: m.economy.total_transactions,
                transaction_volume: m.economy.transaction_volume,
            },
            cognition: CognitionMetricsDto {
                decisions_attempted: m.cognition.decisions_attempted,
                decisions_accepted: m.cognition.decisions_accepted,
                decisions_rejected: m.cognition.decisions_rejected,
                acceptance_rate: m.cognition.acceptance_rate,
                decisions_by_intent: m.cognition.decisions_by_intent.clone(),
                rejections_by_reason: m.cognition.rejections_by_reason.clone(),
            },
        }
    }
}

// ────────────────────────────────────────────────────────────────────────────
// Cognition
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CognitionDto {
    pub enabled: bool,
    pub provider_kind: String,
    pub decisions_attempted: u64,
    pub decisions_accepted: u64,
    pub decisions_rejected: u64,
    pub acceptance_rate: f64,
    pub decisions_by_intent: Vec<(String, u64)>,
    pub rejections_by_reason: Vec<(String, u64)>,
}

// ────────────────────────────────────────────────────────────────────────────
// Events
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventDto {
    pub id: String,
    pub tick: u64,
    pub event_type: String,
    pub actor: Option<String>,
    pub cause: Option<String>,
    pub entities: Vec<String>,
    pub state_snapshot: String,
}

// ────────────────────────────────────────────────────────────────────────────
// Commands
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "command", content = "args")]
pub enum CommandDto {
    Start,
    Pause,
    Resume,
    Step { ticks: Option<u64> },
    RunTicks { ticks: u64 },
    SetSpeed { speed: f64 },
    Reset {
        seed: Option<u64>,
        num_agents: Option<u32>,
        num_companies: Option<u32>,
    },
    SaveSnapshot { label: Option<String> },
    LoadSnapshot { snapshot: String },
    EnableCognition { enabled: bool },
    SetProviderKind { kind: String },
    InjectManualDecision { agent_id: String, intent: String },
    ApplyPerturbation { perturbation: PerturbationDto },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CommandResultDto {
    Ok { detail: String },
    Rejected { code: String, message: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerturbationDto {
    pub kind: String,
    pub tick: Option<u64>,
    pub destruction: Option<f64>,
    pub company_id: Option<String>,
    pub wage_multiplier: Option<f64>,
    pub input_fraction: Option<f64>,
    pub agent_id: Option<String>,
    pub delta: Option<f64>,
}

// ────────────────────────────────────────────────────────────────────────────
// Experiments
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentConfigDto {
    pub seed: Option<u64>,
    pub num_agents: Option<u32>,
    pub num_companies: Option<u32>,
    pub ticks: Option<u64>,
    pub cognition_enabled: Option<bool>,
    pub sample_every: Option<u64>,
    pub tracked_agents: Option<Vec<String>>,
    pub perturbation: Option<PerturbationDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentRunDto {
    pub seed: u64,
    pub num_agents: u32,
    pub num_companies: u32,
    pub ticks: u64,
    pub cognition_enabled: bool,
    pub final_metrics: n_simulation::metrics::SimulationMetrics,
    pub time_series_points: usize,
    pub perturbations_applied: Vec<(u64, String)>,
}

// ────────────────────────────────────────────────────────────────────────────
// Snapshots
// ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotInfoDto {
    pub label: String,
    pub tick: u64,
    pub seed: u64,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotLoadBody {
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotLoadResultDto {
    pub restored: bool,
    pub tick: u64,
    pub seed: u64,
    pub num_agents: usize,
    pub num_companies: usize,
}
