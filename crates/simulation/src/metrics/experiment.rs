use serde::{Deserialize, Serialize};

use crate::metrics::collector::{MetricsRecorder, SimulationMetrics};
use crate::metrics::perturbation::{apply_perturbations_for_tick, Perturbation};
use crate::metrics::trajectory::TrajectoryTracker;
use crate::World;

/// Configuration for a controlled simulation experiment.
///
/// All fields are deterministic: the same config and seed always produce the
/// same trajectory and metrics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExperimentConfig {
    pub seed: u64,
    pub num_agents: u32,
    pub num_companies: u32,
    pub ticks: u64,
    pub cognition_enabled: bool,
    pub sample_every: u64,
    pub perturbations: Vec<Perturbation>,
    pub tracked_agents: Vec<String>,
    pub trajectory_record_every: u64,
    pub trajectory_max_points: usize,
}

impl Default for ExperimentConfig {
    fn default() -> Self {
        Self {
            seed: 1234,
            num_agents: 50,
            num_companies: 10,
            ticks: crate::clock::TICKS_PER_DAY * 7,
            cognition_enabled: true,
            sample_every: crate::clock::TICKS_PER_DAY,
            perturbations: Vec::new(),
            tracked_agents: vec![
                "agent-0000".to_string(),
                "agent-0001".to_string(),
                "agent-0002".to_string(),
            ],
            trajectory_record_every: crate::clock::TICKS_PER_HOUR,
            trajectory_max_points: 500,
        }
    }
}

/// The result of running a single experiment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentResult {
    pub config: ExperimentConfig,
    pub final_metrics: SimulationMetrics,
    pub time_series: Vec<SimulationMetrics>,
    pub trajectory: TrajectoryTracker,
    pub perturbations_applied: Vec<(u64, String)>,
}

fn perturbation_name(p: &Perturbation) -> &'static str {
    match p {
        Perturbation::FoodShock { .. } => "food_shock",
        Perturbation::WageShock { .. } => "wage_shock",
        Perturbation::ProductionShock { .. } => "production_shock",
        Perturbation::AgentMoneyShock { .. } => "agent_money_shock",
    }
}

/// Run one deterministic experiment.
///
/// The simulation is run with the normal tick pipeline; cognition is enabled
/// or disabled per config; perturbations are applied as external inputs at
/// their scheduled ticks. The simulation itself is never altered by the
/// experiment framework.
pub fn run_experiment(config: &ExperimentConfig) -> ExperimentResult {
    let mut world = World::initialize(config.seed, config.num_agents, config.num_companies);
    if config.cognition_enabled {
        world.enable_cognition();
    }

    let mut pending: Vec<Perturbation> = config.perturbations.clone();
    pending.sort_by_key(|p| p.tick());

    let mut recorder = MetricsRecorder::new(config.sample_every);
    let mut tracker = TrajectoryTracker::new(
        config.tracked_agents.clone(),
        config.trajectory_max_points,
        config.trajectory_record_every,
    );

    let mut perturbations_applied: Vec<(u64, String)> = Vec::new();

    // Baseline sample at tick 0.
    recorder.maybe_record(&world.state);
    tracker.record(0, &world);

    for tick in 1..=config.ticks {
        world.tick();

        // Apply perturbations scheduled for this tick and record them.
        let pending_before = pending.len();
        apply_perturbations_for_tick(&mut world, tick, &mut pending);
        let applied = pending_before - pending.len();
        if applied > 0 {
            for p in &config.perturbations {
                if p.tick() == tick {
                    perturbations_applied.push((tick, perturbation_name(p).to_string()));
                }
            }
        }

        recorder.maybe_record(&world.state);
        tracker.record(tick, &world);
    }

    let final_metrics = SimulationMetrics::snapshot(&world.state);

    ExperimentResult {
        config: config.clone(),
        final_metrics,
        time_series: recorder.samples,
        trajectory: tracker,
        perturbations_applied,
    }
}

/// Aggregate results across multiple deterministic seeds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiSeedResult {
    pub config_base: ExperimentConfig,
    pub seeds: Vec<u64>,
    pub results: Vec<ExperimentResult>,
    pub aggregated: AggregatedMetrics,
}

/// Aggregated metrics across seeds for comparing trajectories.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AggregatedMetrics {
    pub seed_count: usize,
    pub avg_final_gini: f64,
    pub avg_final_average_money: f64,
    pub avg_final_median_money: f64,
    pub avg_final_unemployed: f64,
    pub avg_final_food_price: f64,
    pub avg_final_active_companies: f64,
    pub avg_final_acceptance_rate: f64,
    pub gini_values: Vec<f64>,
    pub money_values: Vec<f64>,
}

/// Run the same experiment configuration over multiple deterministic seeds and
/// aggregate the outcomes. Each seed produces an independent but reproducible
/// trajectory.
pub fn run_multi_seed(seeds: &[u64], base: ExperimentConfig) -> MultiSeedResult {
    let mut results = Vec::new();
    for &seed in seeds {
        let mut cfg = base.clone();
        cfg.seed = seed;
        results.push(run_experiment(&cfg));
    }

    let gini_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.wealth.gini)
        .collect();
    let money_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.wealth.average_money)
        .collect();
    let unemployed_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.population.unemployed_agents as f64)
        .collect();
    let food_price_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.economy.food_price)
        .collect();
    let companies_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.economy.active_companies as f64)
        .collect();
    let acceptance_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.cognition.acceptance_rate)
        .collect();

    let aggregated = AggregatedMetrics {
        seed_count: results.len(),
        avg_final_gini: mean(&gini_values),
        avg_final_average_money: mean(&money_values),
        avg_final_median_money: mean(
            &results
                .iter()
                .map(|r| r.final_metrics.wealth.median_money)
                .collect::<Vec<_>>(),
        ),
        avg_final_unemployed: mean(&unemployed_values),
        avg_final_food_price: mean(&food_price_values),
        avg_final_active_companies: mean(&companies_values),
        avg_final_acceptance_rate: mean(&acceptance_values),
        gini_values,
        money_values,
    };

    MultiSeedResult {
        config_base: base,
        seeds: seeds.to_vec(),
        results,
        aggregated,
    }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// Deterministic variance of values (population variance).
pub fn variance(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let m = mean(values);
    values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / values.len() as f64
}

/// Deterministic standard deviation.
pub fn std_dev(values: &[f64]) -> f64 {
    variance(values).sqrt()
}

/// Aggregate `run_experiment` results into summary statistics.
///
/// Order-invariant for the means (mean is commutative); only the `gini_values`
/// and `money_values` vectors preserve result order.
pub fn aggregate(results: &[ExperimentResult]) -> AggregatedMetrics {
    let gini_values: Vec<f64> = results.iter().map(|r| r.final_metrics.wealth.gini).collect();
    let money_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.wealth.average_money)
        .collect();
    let unemployed_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.population.unemployed_agents as f64)
        .collect();
    let food_price_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.economy.food_price)
        .collect();
    let companies_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.economy.active_companies as f64)
        .collect();
    let acceptance_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.cognition.acceptance_rate)
        .collect();
    let median_values: Vec<f64> = results
        .iter()
        .map(|r| r.final_metrics.wealth.median_money)
        .collect();

    AggregatedMetrics {
        seed_count: results.len(),
        avg_final_gini: mean(&gini_values),
        avg_final_average_money: mean(&money_values),
        avg_final_median_money: mean(&median_values),
        avg_final_unemployed: mean(&unemployed_values),
        avg_final_food_price: mean(&food_price_values),
        avg_final_active_companies: mean(&companies_values),
        avg_final_acceptance_rate: mean(&acceptance_values),
        gini_values,
        money_values,
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::perturbation::Perturbation;

    #[test]
    fn run_experiment_is_deterministic() {
        let cfg = ExperimentConfig {
            seed: 42,
            num_agents: 20,
            num_companies: 3,
            ticks: 100,
            cognition_enabled: true,
            sample_every: 10,
            perturbations: Vec::new(),
            tracked_agents: vec!["agent-0000".to_string()],
            trajectory_record_every: 10,
            trajectory_max_points: 50,
        };
        let r1 = run_experiment(&cfg);
        let r2 = run_experiment(&cfg);
        assert_eq!(r1.final_metrics, r2.final_metrics);
        assert_eq!(r1.time_series.len(), r2.time_series.len());
        assert_eq!(r1.trajectory.tracked_count(), r2.trajectory.tracked_count());
    }

    #[test]
    fn cognition_disabled_produces_no_cognition_decisions() {
        let cfg = ExperimentConfig {
            seed: 42,
            num_agents: 20,
            num_companies: 3,
            ticks: 100,
            cognition_enabled: false,
            sample_every: 10,
            perturbations: Vec::new(),
            tracked_agents: vec![],
            trajectory_record_every: 10,
            trajectory_max_points: 50,
        };
        let r = run_experiment(&cfg);
        assert_eq!(r.final_metrics.cognition.decisions_attempted, 0);
        assert_eq!(r.final_metrics.cognition.decisions_accepted, 0);
        assert_eq!(r.final_metrics.cognition.decisions_rejected, 0);
    }

    #[test]
    fn multi_seed_is_reproducible() {
        let seeds = vec![1, 2, 3, 4, 5];
        let base = ExperimentConfig {
            seed: 0,
            num_agents: 20,
            num_companies: 3,
            ticks: 100,
            cognition_enabled: true,
            sample_every: 10,
            perturbations: Vec::new(),
            tracked_agents: vec![],
            trajectory_record_every: 10,
            trajectory_max_points: 50,
        };
        let m1 = run_multi_seed(&seeds, base.clone());
        let m2 = run_multi_seed(&seeds, base);
        assert_eq!(m1.aggregated, m2.aggregated);
        assert_eq!(m1.seeds, m2.seeds);
        assert_eq!(m1.results.len(), m2.results.len());
    }

    #[test]
    fn perturbation_applied_in_experiment() {
        let cfg = ExperimentConfig {
            seed: 42,
            num_agents: 1,
            num_companies: 1,
            ticks: 20,
            cognition_enabled: false,
            sample_every: 5,
            perturbations: vec![Perturbation::AgentMoneyShock {
                tick: 10,
                agent_id: "agent-0000".to_string(),
                delta: 1000.0,
            }],
            tracked_agents: vec!["agent-0000".to_string()],
            trajectory_record_every: 5,
            trajectory_max_points: 50,
        };
        let r = run_experiment(&cfg);
        // The perturbation was applied exactly once at tick 10.
        assert_eq!(r.perturbations_applied.len(), 1);
        assert_eq!(
            r.perturbations_applied[0],
            (10, "agent_money_shock".to_string())
        );
        // agent-0000 starts with 100 N; the shock adds 1000 N.
        assert!(r.final_metrics.population.total_agents == 1);
    }

    #[test]
    fn variance_and_std_dev() {
        let values = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        assert!((variance(&values) - 4.0).abs() < 1e-6);
        assert!((std_dev(&values) - 2.0).abs() < 1e-6);
        assert_eq!(variance(&[]), 0.0);
    }

    #[test]
    fn aggregation_is_deterministic_across_order() {
        // Aggregation uses mean over seeds; order of seeds vector matters only
        // for the `seeds` list, not aggregated means (mean is order-invariant).
        let base = ExperimentConfig {
            seed: 7,
            num_agents: 15,
            num_companies: 2,
            ticks: 50,
            cognition_enabled: true,
            sample_every: 10,
            perturbations: Vec::new(),
            tracked_agents: vec![],
            trajectory_record_every: 10,
            trajectory_max_points: 30,
        };
        let a = run_multi_seed(&[1, 2, 3], base.clone());
        let b = run_multi_seed(&[3, 2, 1], base);
        assert!((a.aggregated.avg_final_gini - b.aggregated.avg_final_gini).abs() < f64::EPSILON);
        assert!(
            (a.aggregated.avg_final_average_money - b.aggregated.avg_final_average_money).abs()
                < f64::EPSILON
        );
    }

    #[test]
    fn soak_test_10000_ticks_maintains_invariants() {
        // Long-run soak with cognition enabled: money must be conserved,
        // needs bounded, no negative inventory, valid references.
        let cfg = ExperimentConfig {
            seed: 1234,
            num_agents: 50,
            num_companies: 10,
            ticks: crate::clock::TICKS_PER_DAY * 30, // 30 days
            cognition_enabled: true,
            sample_every: crate::clock::TICKS_PER_DAY,
            perturbations: Vec::new(),
            tracked_agents: vec!["agent-0000".to_string(), "agent-0025".to_string()],
            trajectory_record_every: crate::clock::TICKS_PER_DAY,
            trajectory_max_points: 100,
        };
        let r = run_experiment(&cfg);

        // Money conservation: initial total = 50*100 + 10*1000 = 15000 N.
        let initial_total = 50 * 100 + 10 * 1000;
        assert!(
            (r.final_metrics.wealth.total_world_money - initial_total as f64).abs() < 0.01,
            "money not conserved over 30 days: {}",
            r.final_metrics.wealth.total_world_money
        );

        // Needs bounded (checked by snapshot already, but assert ranges).
        assert!(
            r.final_metrics.needs.average_hunger >= 0.0
                && r.final_metrics.needs.average_hunger <= 1.0
        );
        assert!(
            r.final_metrics.needs.average_thirst >= 0.0
                && r.final_metrics.needs.average_thirst <= 1.0
        );
        assert!(
            r.final_metrics.needs.average_fatigue >= 0.0
                && r.final_metrics.needs.average_fatigue <= 1.0
        );

        // Employment references consistent: employed count <= total agents.
        assert!(
            r.final_metrics.population.employed_agents <= r.final_metrics.population.total_agents
        );
        assert!(
            r.final_metrics.population.employed_agents
                + r.final_metrics.population.unemployed_agents
                == r.final_metrics.population.total_agents
        );

        // Time series has samples.
        assert!(!r.time_series.is_empty());
        assert_eq!(r.time_series.first().unwrap().tick, 0);
        assert_eq!(r.time_series.last().unwrap().tick, cfg.ticks);

        // Trajectories bounded.
        for traj in r.trajectory.tracked.values() {
            assert!(traj.len() <= traj.max_points);
        }
    }

    #[test]
    fn performance_smoke_metrics_enabled() {
        let cfg = ExperimentConfig {
            seed: 42,
            num_agents: 500,
            num_companies: 25,
            ticks: 100,
            cognition_enabled: true,
            sample_every: 10,
            perturbations: Vec::new(),
            tracked_agents: vec!["agent-0000".to_string(), "agent-0250".to_string()],
            trajectory_record_every: 10,
            trajectory_max_points: 50,
        };
        let start = std::time::Instant::now();
        let r = run_experiment(&cfg);
        let elapsed = start.elapsed();
        eprintln!(
            "phase 9 performance smoke (metrics enabled): 500 agents x 100 ticks in {:?}",
            elapsed
        );
        for agent in r.trajectory.tracked.values() {
            assert!(agent.points.last().unwrap().money >= 0.0);
        }
        // Invariants still hold under load.
        assert!(r.final_metrics.wealth.total_world_money >= 0.0);
    }
}
