use serde::{Deserialize, Serialize};

use crate::metrics::collector::SimulationMetrics;

/// The result of comparing two metrics snapshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetricChange {
    pub metric: String,
    pub before: f64,
    pub after: f64,
    pub absolute_change: f64,
    pub relative_change: f64,
}

/// Deterministic analysis helpers for detecting emergent phenomena.
///
/// These are observations only: they compare metrics snapshots and report
/// directional changes. They never claim grand conclusions or mutate state.
pub struct EmergenceAnalyzer;

impl EmergenceAnalyzer {
    /// Compare `before` and `after` snapshots and produce a list of metric
    /// changes. Results are sorted by metric name for determinism.
    pub fn compare(before: &SimulationMetrics, after: &SimulationMetrics) -> Vec<MetricChange> {
        let mut changes = Vec::new();

        changes.push(metric_change(
            "total_world_money",
            before.wealth.total_world_money,
            after.wealth.total_world_money,
        ));
        changes.push(metric_change(
            "average_money",
            before.wealth.average_money,
            after.wealth.average_money,
        ));
        changes.push(metric_change("gini", before.wealth.gini, after.wealth.gini));
        changes.push(metric_change(
            "median_money",
            before.wealth.median_money,
            after.wealth.median_money,
        ));
        changes.push(metric_change(
            "employed_agents",
            before.population.employed_agents as f64,
            after.population.employed_agents as f64,
        ));
        changes.push(metric_change(
            "unemployed_agents",
            before.population.unemployed_agents as f64,
            after.population.unemployed_agents as f64,
        ));
        changes.push(metric_change(
            "active_companies",
            before.economy.active_companies as f64,
            after.economy.active_companies as f64,
        ));
        changes.push(metric_change(
            "food_price",
            before.economy.food_price,
            after.economy.food_price,
        ));
        changes.push(metric_change(
            "water_price",
            before.economy.water_price,
            after.economy.water_price,
        ));
        changes.push(metric_change(
            "average_hunger",
            before.needs.average_hunger,
            after.needs.average_hunger,
        ));
        changes.push(metric_change(
            "average_thirst",
            before.needs.average_thirst,
            after.needs.average_thirst,
        ));
        changes.push(metric_change(
            "average_fatigue",
            before.needs.average_fatigue,
            after.needs.average_fatigue,
        ));
        changes.push(metric_change(
            "total_transactions",
            before.economy.total_transactions as f64,
            after.economy.total_transactions as f64,
        ));
        changes.push(metric_change(
            "transaction_volume",
            before.economy.transaction_volume,
            after.economy.transaction_volume,
        ));
        changes.push(metric_change(
            "decisions_attempted",
            before.cognition.decisions_attempted as f64,
            after.cognition.decisions_attempted as f64,
        ));
        changes.push(metric_change(
            "acceptance_rate",
            before.cognition.acceptance_rate,
            after.cognition.acceptance_rate,
        ));

        changes.sort_by(|a, b| a.metric.cmp(&b.metric));
        changes
    }

    /// Whether wealth inequality (Gini) increased between snapshots.
    pub fn wealth_inequality_increased(
        before: &SimulationMetrics,
        after: &SimulationMetrics,
    ) -> bool {
        after.wealth.gini > before.wealth.gini + 1e-6
    }

    /// Whether wealth inequality decreased between snapshots.
    pub fn wealth_inequality_decreased(
        before: &SimulationMetrics,
        after: &SimulationMetrics,
    ) -> bool {
        after.wealth.gini < before.wealth.gini - 1e-6
    }

    /// Whether unemployment increased between snapshots.
    pub fn unemployment_increased(before: &SimulationMetrics, after: &SimulationMetrics) -> bool {
        after.population.unemployed_agents > before.population.unemployed_agents
    }

    /// Whether food price increased between snapshots.
    pub fn food_price_increased(before: &SimulationMetrics, after: &SimulationMetrics) -> bool {
        after.economy.food_price > before.economy.food_price + 1e-6
    }

    /// Whether average hunger increased between snapshots.
    pub fn hunger_increased(before: &SimulationMetrics, after: &SimulationMetrics) -> bool {
        after.needs.average_hunger > before.needs.average_hunger + 1e-6
    }

    /// Whether cognition acceptance rate changed meaningfully.
    pub fn acceptance_rate_changed(
        before: &SimulationMetrics,
        after: &SimulationMetrics,
        threshold: f64,
    ) -> bool {
        (after.cognition.acceptance_rate - before.cognition.acceptance_rate).abs() > threshold
    }
}

fn metric_change(metric: &str, before: f64, after: f64) -> MetricChange {
    let absolute_change = after - before;
    let relative_change = if before.abs() > 1e-9 {
        absolute_change / before
    } else if absolute_change.abs() > 1e-9 {
        // Baseline near zero but changed: report the absolute as relative.
        1.0
    } else {
        0.0
    };
    MetricChange {
        metric: metric.to_string(),
        before,
        after,
        absolute_change,
        relative_change,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    fn make_metrics(tick: u64, money: f64, gini: f64, unemployed: usize) -> SimulationMetrics {
        SimulationMetrics {
            tick,
            population: crate::metrics::collector::PopulationMetrics {
                total_agents: 10,
                employed_agents: 10 - unemployed,
                unemployed_agents: unemployed,
                housed_agents: 5,
                agents_by_district: vec![],
                agents_by_status: vec![],
            },
            wealth: crate::metrics::collector::WealthMetrics {
                total_money: money * 10.0,
                company_cash_total: 0.0,
                total_world_money: money * 10.0,
                average_money: money,
                median_money: money,
                min_money: money,
                max_money: money,
                gini,
                distribution: Default::default(),
                wealth_buckets: vec![],
                companies_profitable: 0,
                companies_unprofitable: 0,
                companies_closed: 0,
            },
            needs: Default::default(),
            economy: Default::default(),
            cognition: Default::default(),
        }
    }

    #[test]
    fn compare_is_deterministic_and_sorted() {
        let w1 = World::initialize(1234, 10, 3);
        let w2 = World::initialize(1234, 10, 3);
        let b = SimulationMetrics::snapshot(&w1.state);
        let a = SimulationMetrics::snapshot(&w2.state);
        let changes = EmergenceAnalyzer::compare(&b, &a);
        let names: Vec<&str> = changes.iter().map(|c| c.metric.as_str()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        assert!(!changes.is_empty());
    }

    #[test]
    fn gini_increase_detected() {
        let before = make_metrics(0, 100.0, 0.1, 0);
        let after = make_metrics(10, 100.0, 0.5, 0);
        assert!(EmergenceAnalyzer::wealth_inequality_increased(
            &before, &after
        ));
        assert!(!EmergenceAnalyzer::wealth_inequality_decreased(
            &before, &after
        ));
    }

    #[test]
    fn unemployment_increase_detected() {
        let before = make_metrics(0, 100.0, 0.0, 0);
        let after = make_metrics(10, 100.0, 0.0, 3);
        assert!(EmergenceAnalyzer::unemployment_increased(&before, &after));
    }

    #[test]
    fn no_change_reports_zero() {
        let before = make_metrics(0, 100.0, 0.0, 0);
        let after = make_metrics(10, 100.0, 0.0, 0);
        let changes = EmergenceAnalyzer::compare(&before, &after);
        for c in &changes {
            assert!(
                c.absolute_change.abs() < 1e-9,
                "{} changed unexpectedly",
                c.metric
            );
        }
    }
}
