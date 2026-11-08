pub mod action_executor;
pub mod goals;
pub mod intent;
pub mod memory;
pub mod observation;
pub mod provider;
pub mod scheduler;
pub mod stats;
pub mod validation;

pub use action_executor::*;
pub use goals::*;
pub use intent::*;
pub use memory::*;
pub use observation::*;
pub use provider::*;
pub use scheduler::*;
pub use stats::*;

/// Threshold above which a need is considered critical.
pub const CRITICAL_NEED_THRESHOLD: f64 = 0.6;
/// Fatigue above which resting is considered during off-hours.
pub const FATIGUE_CRITICAL_THRESHOLD: f64 = 0.7;
/// Fatigue level at which the deterministic provider considers resting.
pub const FATIGUE_REST_THRESHOLD: f64 = 0.5;
/// Money below which an employed agent is under financial stress.
pub const MONEY_STRESS_THRESHOLD: f64 = 30.0;
/// Money above which an unemployed agent is considered to have savings.
pub const SAFETY_MONEY_THRESHOLD: f64 = 40.0;
/// Default maximum number of agent decisions processed per tick.
pub const DEFAULT_MAX_DECISIONS_PER_TICK: u32 = 10;
/// Default ticks between heartbeat re-evaluations for every agent (1 day).
pub const DEFAULT_HEARTBEAT_TICKS: u64 = crate::clock::TICKS_PER_DAY;
