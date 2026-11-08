use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{
    metrics::distribution::{gini, histogram, sorted_counts, Distribution, HistogramBucket},
    SimulationState,
};

/// Metrics for the agent population at a given tick.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PopulationMetrics {
    pub total_agents: usize,
    pub employed_agents: usize,
    pub unemployed_agents: usize,
    pub housed_agents: usize,
    pub agents_by_district: Vec<(String, usize)>,
    pub agents_by_status: Vec<(String, usize)>,
}

/// Metrics for wealth and money distribution.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WealthMetrics {
    pub total_money: f64,
    pub company_cash_total: f64,
    pub total_world_money: f64,
    pub average_money: f64,
    pub median_money: f64,
    pub min_money: f64,
    pub max_money: f64,
    pub gini: f64,
    pub distribution: Distribution,
    pub wealth_buckets: Vec<HistogramBucket>,
    pub companies_profitable: usize,
    pub companies_unprofitable: usize,
    pub companies_closed: usize,
}

/// Metrics for aggregate agent needs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NeedsMetrics {
    pub average_hunger: f64,
    pub average_thirst: f64,
    pub average_fatigue: f64,
    pub agents_critical_hunger: usize,
    pub agents_critical_thirst: usize,
    pub agents_critical_fatigue: usize,
}

/// Metrics for the economy (markets, production, consumption).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EconomyMetrics {
    pub total_transactions: usize,
    pub transaction_volume: f64,
    pub food_price: f64,
    pub water_price: f64,
    pub food_listed: u32,
    pub water_listed: u32,
    pub active_companies: usize,
}

/// Metrics for agent cognition.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CognitionMetrics {
    pub decisions_attempted: u64,
    pub decisions_accepted: u64,
    pub decisions_rejected: u64,
    pub acceptance_rate: f64,
    pub decisions_by_intent: Vec<(String, u64)>,
    pub rejections_by_reason: Vec<(String, u64)>,
}

/// Complete deterministic metrics snapshot for one tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimulationMetrics {
    pub tick: u64,
    pub population: PopulationMetrics,
    pub wealth: WealthMetrics,
    pub needs: NeedsMetrics,
    pub economy: EconomyMetrics,
    pub cognition: CognitionMetrics,
}

/// Default wealth histogram buckets (in N).
const WEALTH_BUCKETS: [(f64, f64); 6] = [
    (0.0, 50.0),
    (50.0, 100.0),
    (100.0, 250.0),
    (250.0, 500.0),
    (500.0, 1000.0),
    (1000.0, f64::INFINITY),
];

const WEALTH_BUCKET_LABELS: [&str; 6] = ["0–49", "50–99", "100–249", "250–499", "500–999", "1000+"];

impl SimulationMetrics {
    /// Compute a deterministic metrics snapshot from authoritative state.
    ///
    /// This function only reads state; it never mutates the simulation.
    pub fn snapshot(state: &SimulationState) -> Self {
        let tick = state.tick;

        let mut agent_moneys: Vec<f64> = Vec::new();
        let mut agent_hungers: Vec<f64> = Vec::new();
        let mut agent_thirsts: Vec<f64> = Vec::new();
        let mut agent_fatigues: Vec<f64> = Vec::new();
        let mut employed = 0usize;
        let mut housed = 0usize;
        let mut critical_hunger = 0usize;
        let mut critical_thirst = 0usize;
        let mut critical_fatigue = 0usize;
        let mut district_counts: HashMap<String, usize> = HashMap::new();
        let mut status_counts: HashMap<String, usize> = HashMap::new();

        for agent in state.agents.values() {
            agent_moneys.push(agent.money);
            agent_hungers.push(agent.needs.hunger);
            agent_thirsts.push(agent.needs.thirst);
            agent_fatigues.push(agent.needs.fatigue);

            if agent.employer.is_some() {
                employed += 1;
            }
            if agent.housing_id.is_some() {
                housed += 1;
            }
            if agent.needs.hunger > crate::cognition::CRITICAL_NEED_THRESHOLD {
                critical_hunger += 1;
            }
            if agent.needs.thirst > crate::cognition::CRITICAL_NEED_THRESHOLD {
                critical_thirst += 1;
            }
            if agent.needs.fatigue > crate::cognition::FATIGUE_CRITICAL_THRESHOLD {
                critical_fatigue += 1;
            }

            *district_counts.entry(agent.location.clone()).or_insert(0) += 1;
            *status_counts
                .entry(format!("{:?}", agent.status))
                .or_insert(0) += 1;
        }

        let total_agents = state.agents.len();
        let unemployed = total_agents.saturating_sub(employed);

        let wealth_dist = Distribution::from_values(&agent_moneys).unwrap_or_default();
        let wealth_gini = gini(&agent_moneys);

        let labels: Vec<String> = WEALTH_BUCKET_LABELS.iter().map(|s| s.to_string()).collect();
        let wealth_buckets = histogram(&agent_moneys, &WEALTH_BUCKETS, Some(&labels));

        let company_cash_total: f64 = state.companies.values().map(|c| c.cash).sum();
        let total_world_money = agent_moneys.iter().sum::<f64>() + company_cash_total;
        let average_money = if total_agents > 0 {
            agent_moneys.iter().sum::<f64>() / total_agents as f64
        } else {
            0.0
        };

        let mut profitable = 0usize;
        let mut unprofitable = 0usize;
        let mut closed = 0usize;
        for company in state.companies.values() {
            if !company.active {
                closed += 1;
            } else if company.profit_loss > 0.0 {
                profitable += 1;
            } else if company.profit_loss < 0.0 {
                unprofitable += 1;
            }
        }

        let food_price = state
            .markets
            .prices
            .get("food")
            .copied()
            .unwrap_or(crate::resources::FOOD_BASE_PRICE);
        let water_price = state
            .markets
            .prices
            .get("water")
            .copied()
            .unwrap_or(crate::resources::WATER_BASE_PRICE);

        let food_listed: u32 = state
            .markets
            .listings
            .iter()
            .filter(|l| l.resource == "food")
            .map(|l| l.quantity)
            .sum();
        let water_listed: u32 = state
            .markets
            .listings
            .iter()
            .filter(|l| l.resource == "water")
            .map(|l| l.quantity)
            .sum();

        let active_companies = state.companies.values().filter(|c| c.active).count();

        let total_transactions = state.markets.transactions.len();
        let transaction_volume: f64 = state
            .markets
            .transactions
            .iter()
            .map(|t| t.total_cost)
            .sum();

        // District metrics sorted deterministically by district id.
        let mut agents_by_district: Vec<(String, usize)> = district_counts.into_iter().collect();
        agents_by_district.sort_by(|a, b| a.0.cmp(&b.0));

        let mut agents_by_status: Vec<(String, usize)> = status_counts.into_iter().collect();
        agents_by_status.sort_by(|a, b| a.0.cmp(&b.0));

        let cognition = &state.cognition_stats;
        let decisions_attempted = cognition.decisions_attempted;
        let decisions_accepted = cognition.decisions_accepted;
        let decisions_rejected = cognition.decisions_rejected;
        let acceptance_rate = if decisions_attempted > 0 {
            decisions_accepted as f64 / decisions_attempted as f64
        } else {
            0.0
        };

        Self {
            tick,
            population: PopulationMetrics {
                total_agents,
                employed_agents: employed,
                unemployed_agents: unemployed,
                housed_agents: housed,
                agents_by_district,
                agents_by_status,
            },
            wealth: WealthMetrics {
                total_money: agent_moneys.iter().sum::<f64>(),
                company_cash_total,
                total_world_money,
                average_money,
                median_money: wealth_dist.median,
                min_money: wealth_dist.min,
                max_money: wealth_dist.max,
                gini: wealth_gini,
                distribution: wealth_dist,
                wealth_buckets,
                companies_profitable: profitable,
                companies_unprofitable: unprofitable,
                companies_closed: closed,
            },
            needs: NeedsMetrics {
                average_hunger: if !agent_hungers.is_empty() {
                    agent_hungers.iter().sum::<f64>() / agent_hungers.len() as f64
                } else {
                    0.0
                },
                average_thirst: if !agent_thirsts.is_empty() {
                    agent_thirsts.iter().sum::<f64>() / agent_thirsts.len() as f64
                } else {
                    0.0
                },
                average_fatigue: if !agent_fatigues.is_empty() {
                    agent_fatigues.iter().sum::<f64>() / agent_fatigues.len() as f64
                } else {
                    0.0
                },
                agents_critical_hunger: critical_hunger,
                agents_critical_thirst: critical_thirst,
                agents_critical_fatigue: critical_fatigue,
            },
            economy: EconomyMetrics {
                total_transactions,
                transaction_volume,
                food_price,
                water_price,
                food_listed,
                water_listed,
                active_companies,
            },
            cognition: CognitionMetrics {
                decisions_attempted,
                decisions_accepted,
                decisions_rejected,
                acceptance_rate,
                decisions_by_intent: sorted_counts(&cognition.decisions_by_intent),
                rejections_by_reason: sorted_counts(&cognition.rejections_by_reason),
            },
        }
    }
}

/// A bounded observer that records a metrics sample at a fixed tick interval.
///
/// The recorder never mutates the simulation; it only reads state and appends
/// samples to its own bounded history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsRecorder {
    pub sample_every: u64,
    pub samples: Vec<SimulationMetrics>,
    pub max_samples: usize,
}

impl Default for MetricsRecorder {
    fn default() -> Self {
        Self {
            sample_every: crate::clock::TICKS_PER_DAY,
            samples: Vec::new(),
            max_samples: 1000,
        }
    }
}

impl MetricsRecorder {
    pub fn new(sample_every: u64) -> Self {
        Self {
            sample_every,
            ..Default::default()
        }
    }

    /// Record a sample if the current tick aligns with the sampling interval.
    /// Returns true if a sample was taken. Tick 0 is always recorded as the
    /// baseline.
    pub fn maybe_record(&mut self, state: &SimulationState) -> bool {
        if state.tick % self.sample_every != 0 {
            return false;
        }
        let sample = SimulationMetrics::snapshot(state);
        if self.samples.len() >= self.max_samples {
            self.samples.remove(0);
        }
        self.samples.push(sample);
        true
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn first(&self) -> Option<&SimulationMetrics> {
        self.samples.first()
    }

    pub fn last(&self) -> Option<&SimulationMetrics> {
        self.samples.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    fn metrics_world() -> SimulationState {
        let w = World::initialize(42, 5, 2);
        w.state
    }

    #[test]
    fn snapshot_is_deterministic() {
        let w1 = World::initialize(1234, 10, 3);
        let w2 = World::initialize(1234, 10, 3);
        let m1 = SimulationMetrics::snapshot(&w1.state);
        let m2 = SimulationMetrics::snapshot(&w2.state);
        assert_eq!(m1, m2);
    }

    #[test]
    fn snapshot_reads_authoritative_state() {
        let state = metrics_world();
        let m = SimulationMetrics::snapshot(&state);
        assert_eq!(m.population.total_agents, 5);
        assert_eq!(
            m.population.employed_agents + m.population.unemployed_agents,
            5
        );
        assert!(m.wealth.total_world_money > 0.0);
        assert!(m.economy.food_price > 0.0);
        assert!(m.economy.water_price > 0.0);
    }

    #[test]
    fn snapshot_population_matches_labor_market() {
        let w = World::initialize(1234, 20, 5);
        let state = &w.state;
        let employed_in_lm = state.labor_market.active_employments().len();
        let m = SimulationMetrics::snapshot(state);
        assert_eq!(m.population.employed_agents, employed_in_lm);
        assert_eq!(
            m.population.employed_agents + m.population.unemployed_agents,
            m.population.total_agents
        );
    }

    #[test]
    fn gini_zero_when_all_equal() {
        let mut w = World::initialize(42, 3, 1);
        for a in w.state.agents.values_mut() {
            a.money = 100.0;
        }
        let m = SimulationMetrics::snapshot(&w.state);
        assert!((m.wealth.gini - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn recorder_samples_at_interval() {
        let mut w = World::initialize(42, 5, 1);
        w.enable_cognition();
        let mut recorder = MetricsRecorder::new(10);
        for _ in 0..25 {
            w.tick();
            recorder.maybe_record(&w.state);
        }
        assert_eq!(recorder.sample_count(), 2); // ticks 10, 20
        assert_eq!(recorder.first().unwrap().tick, 10);
        assert_eq!(recorder.last().unwrap().tick, 20);
    }

    #[test]
    fn recorder_is_bounded() {
        let mut w = World::initialize(42, 5, 1);
        let mut recorder = MetricsRecorder::new(1);
        recorder.max_samples = 3;
        for _ in 0..10 {
            w.tick();
            recorder.maybe_record(&w.state);
        }
        assert_eq!(recorder.sample_count(), 3);
        assert_eq!(recorder.first().unwrap().tick, 8);
        assert_eq!(recorder.last().unwrap().tick, 10);
    }

    #[test]
    fn money_conservation_reflected_in_metrics() {
        let mut w = World::initialize(1234, 10, 5);
        let agent_ids: Vec<String> = w.state.agents.keys().cloned().collect();
        for id in &agent_ids {
            let agent = w.state.agents.get_mut(id).unwrap();
            agent.inventory.add_resource("food", 20);
            agent.inventory.add_resource("water", 10);
        }
        let initial = SimulationMetrics::snapshot(&w.state)
            .wealth
            .total_world_money;
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.advance(100);
        let final_money = SimulationMetrics::snapshot(&w.state)
            .wealth
            .total_world_money;
        assert!(
            (initial - final_money).abs() < 0.01,
            "money conserved: {} -> {}",
            initial,
            final_money
        );
    }

    #[test]
    fn cognition_metrics_zero_when_disabled() {
        let w = World::initialize(42, 5, 1);
        let m = SimulationMetrics::snapshot(&w.state);
        assert_eq!(m.cognition.decisions_attempted, 0);
        assert_eq!(m.cognition.decisions_accepted, 0);
        assert_eq!(m.cognition.decisions_rejected, 0);
        assert!((m.cognition.acceptance_rate - 0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn snapshot_does_not_mutate_state() {
        let mut w = World::initialize(42, 5, 1);
        let before_events = w.state.events.len();
        let before_money: f64 = w.state.agents.values().map(|a| a.money).sum();
        SimulationMetrics::snapshot(&w.state);
        SimulationMetrics::snapshot(&w.state);
        assert_eq!(w.state.events.len(), before_events);
        let after_money: f64 = w.state.agents.values().map(|a| a.money).sum();
        assert!((before_money - after_money).abs() < f64::EPSILON);
    }
}
