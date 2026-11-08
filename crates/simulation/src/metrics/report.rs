use serde::{Deserialize, Serialize};

use crate::metrics::experiment::{AggregatedMetrics, ExperimentResult, MultiSeedResult};

/// A machine-readable experiment report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentReport {
    pub experiment: ExperimentResultSummary,
    pub metrics: MetricSummary,
    pub time_series_points: usize,
    pub tracked_agents: usize,
    pub perturbations_applied: Vec<(u64, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperimentResultSummary {
    pub seed: u64,
    pub num_agents: u32,
    pub num_companies: u32,
    pub ticks: u64,
    pub cognition_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricSummary {
    pub total_world_money: f64,
    pub average_money: f64,
    pub median_money: f64,
    pub gini: f64,
    pub employed_agents: usize,
    pub unemployed_agents: usize,
    pub active_companies: usize,
    pub food_price: f64,
    pub water_price: f64,
    pub average_hunger: f64,
    pub average_thirst: f64,
    pub average_fatigue: f64,
    pub total_transactions: usize,
    pub transaction_volume: f64,
    pub decisions_attempted: u64,
    pub decisions_accepted: u64,
    pub decisions_rejected: u64,
    pub acceptance_rate: f64,
}

/// Produce a machine-readable JSON report from a single experiment result.
pub fn report(result: &ExperimentResult) -> ExperimentReport {
    ExperimentReport {
        experiment: ExperimentResultSummary {
            seed: result.config.seed,
            num_agents: result.config.num_agents,
            num_companies: result.config.num_companies,
            ticks: result.config.ticks,
            cognition_enabled: result.config.cognition_enabled,
        },
        metrics: MetricSummary {
            total_world_money: result.final_metrics.wealth.total_world_money,
            average_money: result.final_metrics.wealth.average_money,
            median_money: result.final_metrics.wealth.median_money,
            gini: result.final_metrics.wealth.gini,
            employed_agents: result.final_metrics.population.employed_agents,
            unemployed_agents: result.final_metrics.population.unemployed_agents,
            active_companies: result.final_metrics.economy.active_companies,
            food_price: result.final_metrics.economy.food_price,
            water_price: result.final_metrics.economy.water_price,
            average_hunger: result.final_metrics.needs.average_hunger,
            average_thirst: result.final_metrics.needs.average_thirst,
            average_fatigue: result.final_metrics.needs.average_fatigue,
            total_transactions: result.final_metrics.economy.total_transactions,
            transaction_volume: result.final_metrics.economy.transaction_volume,
            decisions_attempted: result.final_metrics.cognition.decisions_attempted,
            decisions_accepted: result.final_metrics.cognition.decisions_accepted,
            decisions_rejected: result.final_metrics.cognition.decisions_rejected,
            acceptance_rate: result.final_metrics.cognition.acceptance_rate,
        },
        time_series_points: result.time_series.len(),
        tracked_agents: result.trajectory.tracked_count(),
        perturbations_applied: result.perturbations_applied.clone(),
    }
}

/// A machine-readable report for a multi-seed experiment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiSeedReport {
    pub seeds: Vec<u64>,
    pub seed_count: usize,
    pub aggregated: AggregatedMetrics,
    pub individual: Vec<ExperimentReport>,
}

impl MultiSeedReport {
    pub fn from_result(multi: &MultiSeedResult) -> Self {
        Self {
            seeds: multi.seeds.clone(),
            seed_count: multi.aggregated.seed_count,
            aggregated: multi.aggregated.clone(),
            individual: multi.results.iter().map(report).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::experiment::{run_experiment, ExperimentConfig};

    #[test]
    fn report_is_serializable_and_deterministic() {
        let cfg = ExperimentConfig {
            seed: 42,
            num_agents: 10,
            num_companies: 2,
            ticks: 50,
            cognition_enabled: true,
            sample_every: 10,
            perturbations: vec![],
            tracked_agents: vec!["agent-0000".to_string()],
            trajectory_record_every: 10,
            trajectory_max_points: 30,
        };
        let r = run_experiment(&cfg);
        let rep = report(&r);
        let json = serde_json::to_string(&rep).unwrap();
        let rep2: ExperimentReport = serde_json::from_str(&json).unwrap();
        assert_eq!(rep.experiment.seed, rep2.experiment.seed);
        assert!((rep.metrics.gini - rep2.metrics.gini).abs() < f64::EPSILON);
        assert!(!json.is_empty());
    }

    #[test]
    fn multi_seed_report_aggregation() {
        let cfg = ExperimentConfig {
            seed: 1,
            num_agents: 10,
            num_companies: 2,
            ticks: 50,
            cognition_enabled: true,
            sample_every: 10,
            perturbations: vec![],
            tracked_agents: vec![],
            trajectory_record_every: 10,
            trajectory_max_points: 30,
        };
        let multi = crate::metrics::experiment::run_multi_seed(&[1, 2, 3], cfg);
        let rep = MultiSeedReport::from_result(&multi);
        let json = serde_json::to_string(&rep).unwrap();
        let rep2: MultiSeedReport = serde_json::from_str(&json).unwrap();
        assert_eq!(rep.seed_count, rep2.seed_count);
        assert!(
            (rep.aggregated.avg_final_gini - rep2.aggregated.avg_final_gini).abs() < f64::EPSILON
        );
        assert!(!json.is_empty());
    }
}
