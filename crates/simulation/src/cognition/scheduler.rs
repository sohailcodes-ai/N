use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{
    AgentState, DEFAULT_HEARTBEAT_TICKS, DEFAULT_MAX_DECISIONS_PER_TICK,
    FATIGUE_CRITICAL_THRESHOLD, MONEY_STRESS_THRESHOLD,
};

/// Decides which agents receive cognition each tick and in what order.
///
/// Not every agent decides every tick — that would destroy scalability.
/// Agents are selected only when decision pressure exists (critical needs,
/// unemployment, financial stress, or a periodic heartbeat). Selection is
/// fully deterministic: sorted by pressure descending, then agent id
/// ascending, capped by the decision budget.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionScheduler {
    pub max_decisions_per_tick: u32,
    pub heartbeat_ticks: u64,
    pub last_decision_tick: HashMap<String, u64>,
}

impl Default for DecisionScheduler {
    fn default() -> Self {
        Self {
            max_decisions_per_tick: DEFAULT_MAX_DECISIONS_PER_TICK,
            heartbeat_ticks: DEFAULT_HEARTBEAT_TICKS,
            last_decision_tick: HashMap::new(),
        }
    }
}

impl DecisionScheduler {
    /// Select agent ids that require a decision this tick.
    pub fn select(&mut self, tick: u64, agents: &HashMap<String, AgentState>) -> Vec<String> {
        let mut scored: Vec<(u32, String)> = agents
            .iter()
            .filter_map(|(id, agent)| {
                let pressure = decision_pressure(
                    tick,
                    self.last_decision_tick.get(id),
                    agent,
                    self.heartbeat_ticks,
                );
                if pressure > 0 {
                    Some((pressure, id.clone()))
                } else {
                    None
                }
            })
            .collect();

        // Deterministic order: highest pressure first, ties broken by agent id.
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        scored
            .into_iter()
            .take(self.max_decisions_per_tick as usize)
            .map(|(_, id)| id)
            .collect()
    }

    pub fn record_decision(&mut self, agent_id: String, tick: u64) {
        self.last_decision_tick.insert(agent_id, tick);
    }
}

fn decision_pressure(
    tick: u64,
    last_decision: Option<&u64>,
    agent: &AgentState,
    heartbeat_ticks: u64,
) -> u32 {
    let mut pressure: u32 = 0;

    // Critical survival needs dominate.
    if agent.needs.hunger > crate::cognition::CRITICAL_NEED_THRESHOLD
        || agent.needs.thirst > crate::cognition::CRITICAL_NEED_THRESHOLD
    {
        pressure = 100;
    }
    if agent.needs.fatigue > FATIGUE_CRITICAL_THRESHOLD {
        pressure = pressure.max(90);
    }

    // Employment and money pressure.
    if agent.employer.is_none() {
        pressure = pressure.max(70);
    } else if agent.money < MONEY_STRESS_THRESHOLD {
        pressure = pressure.max(50);
    }

    // Periodic heartbeat so agents re-evaluate even when stable.
    let last = last_decision.copied().unwrap_or(0);
    if tick >= last && tick - last >= heartbeat_ticks && pressure < 20 {
        pressure = 20;
    }

    pressure
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::AgentNeeds;
    use crate::World;

    fn scheduler_world() -> World {
        World::initialize(42, 3, 1)
    }

    #[test]
    fn critical_need_agents_selected_first() {
        let mut w = scheduler_world();
        let ids: Vec<String> = w.state.agents.keys().cloned().collect();
        {
            let a = w.state.agents.get_mut(&ids[0]).unwrap();
            a.needs.hunger = 0.9;
        }
        {
            let a = w.state.agents.get_mut(&ids[1]).unwrap();
            a.needs.fatigue = 0.8;
        }
        let mut sched = DecisionScheduler::default();
        let selected = sched.select(100, &w.state.agents);
        assert!(!selected.is_empty());
        assert_eq!(selected[0], ids[0]);
        assert!(selected.len() <= DecisionScheduler::default().max_decisions_per_tick as usize);
    }

    #[test]
    fn budget_respected() {
        let mut w = scheduler_world();
        let mut sched = DecisionScheduler {
            max_decisions_per_tick: 2,
            ..DecisionScheduler::default()
        };
        // Give all agents critical hunger so all have pressure.
        for a in w.state.agents.values_mut() {
            a.needs.hunger = 0.9;
        }
        let selected = sched.select(100, &w.state.agents);
        assert_eq!(selected.len(), 2);
    }

    #[test]
    fn same_order_is_deterministic() {
        let w1 = scheduler_world();
        let w2 = scheduler_world();
        let mut s1 = DecisionScheduler::default();
        let mut s2 = DecisionScheduler::default();
        let r1 = s1.select(500, &w1.state.agents);
        let r2 = s2.select(500, &w2.state.agents);
        assert_eq!(r1, r2);
    }

    #[test]
    fn agents_without_pressure_are_skipped() {
        let mut w = scheduler_world();
        // Everyone employed, well-fed, rested, wealthy: no decision pressure.
        for a in w.state.agents.values_mut() {
            a.employer = Some("company-000".into());
            a.needs = AgentNeeds::new();
            a.money = 1000.0;
        }
        let mut sched = DecisionScheduler {
            heartbeat_ticks: u64::MAX,
            ..DecisionScheduler::default()
        };
        let selected = sched.select(10, &w.state.agents);
        assert!(selected.is_empty());
    }

    #[test]
    fn heartbeat_eventually_selects_everyone() {
        let w = scheduler_world();
        let mut sched = DecisionScheduler {
            max_decisions_per_tick: 100,
            heartbeat_ticks: 1,
            ..DecisionScheduler::default()
        };
        let selected = sched.select(1440, &w.state.agents);
        assert_eq!(selected.len(), w.state.agents.len());
    }
}
