use serde::{Deserialize, Serialize};

use crate::resources::{FOOD_BASE_PRICE, WATER_BASE_PRICE};
use crate::World;

/// Bounded, immutable snapshot of everything an agent is allowed to perceive.
///
/// The observation is a pure value type: it holds no references into the
/// authoritative world state and cannot be used to mutate it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentObservation {
    pub agent_id: String,
    pub name: String,
    pub age: u8,
    pub tick: u64,
    pub hour_of_day: u64,
    pub day: u64,
    pub is_night: bool,
    pub is_work_hours: bool,
    pub location: String,
    pub needs: NeedsSnapshot,
    pub money: f64,
    pub inventory: InventorySnapshot,
    pub employment: EmploymentSnapshot,
    pub skills: SkillSnapshot,
    pub housing_id: Option<String>,
    pub market: MarketSnapshot,
    pub goals: Vec<String>,
    pub memory: MemorySnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeedsSnapshot {
    pub hunger: f64,
    pub thirst: f64,
    pub fatigue: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventorySnapshot {
    pub food: u32,
    pub water: u32,
    pub food_capacity: u32,
    pub water_capacity: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmploymentSnapshot {
    pub employer_id: Option<String>,
    pub wage: f64,
    pub is_employed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSnapshot {
    pub productivity: f64,
    pub social: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketSnapshot {
    pub food_price: f64,
    pub water_price: f64,
    pub food_available: u32,
    pub water_available: u32,
    pub job_openings: u32,
    pub best_wage: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySnapshot {
    pub last_intent: Option<String>,
    pub last_rejection: Option<String>,
    pub successes: u32,
    pub failures: u32,
}

/// Structured decision trace recording the full decision pipeline.
///
/// Every agent decision is accompanied by a DecisionTrace so that cognition
/// is fully inspectable. The trace is observational only: it never influences
/// authoritative state directly.
impl AgentObservation {
    /// Critical survival pressure: any need above the critical threshold.
    pub fn has_critical_need(&self) -> bool {
        self.needs.hunger > crate::cognition::CRITICAL_NEED_THRESHOLD
            || self.needs.thirst > crate::cognition::CRITICAL_NEED_THRESHOLD
            || self.needs.fatigue > crate::cognition::FATIGUE_CRITICAL_THRESHOLD
    }
}

impl World {
    /// Produce a bounded, read-only observation of the world from one agent's
    /// perspective. The agent cannot see the whole world and cannot mutate
    /// authoritative state through the observation.
    pub fn observe_agent(&self, agent_id: &str) -> Option<AgentObservation> {
        let agent = self.state.agents.get(agent_id)?;
        let memory = self.state.agent_memories.get(agent_id);

        let food_price = self
            .state
            .markets
            .prices
            .get("food")
            .copied()
            .unwrap_or(FOOD_BASE_PRICE);
        let water_price = self
            .state
            .markets
            .prices
            .get("water")
            .copied()
            .unwrap_or(WATER_BASE_PRICE);

        let food_available: u32 = self
            .state
            .markets
            .listings
            .iter()
            .filter(|l| l.resource == "food")
            .map(|l| l.quantity)
            .sum();
        let water_available: u32 = self
            .state
            .markets
            .listings
            .iter()
            .filter(|l| l.resource == "water")
            .map(|l| l.quantity)
            .sum();

        let job_openings = self.state.labor_market.job_openings.len() as u32;
        let best_wage = self
            .state
            .labor_market
            .job_openings
            .iter()
            .map(|o| o.wage)
            .fold(None::<f64>, |acc, w| Some(acc.map_or(w, |a| a.max(w))));

        let wage = agent
            .employer
            .as_deref()
            .and_then(|cid| {
                self.state
                    .labor_market
                    .employments_for_agent(agent_id)
                    .iter()
                    .find(|e| e.company_id == cid)
                    .map(|e| e.wage)
            })
            .unwrap_or(0.0);

        Some(AgentObservation {
            agent_id: agent.id.clone(),
            name: agent.name.clone(),
            age: agent.age,
            tick: self.clock.tick,
            hour_of_day: self.clock.hour_of_day(),
            day: self.clock.day(),
            is_night: self.clock.is_night(),
            is_work_hours: self.clock.is_work_hours(),
            location: agent.location.clone(),
            needs: NeedsSnapshot {
                hunger: agent.needs.hunger,
                thirst: agent.needs.thirst,
                fatigue: agent.needs.fatigue,
            },
            money: agent.money,
            inventory: InventorySnapshot {
                food: agent.inventory.resource_quantity("food"),
                water: agent.inventory.resource_quantity("water"),
                food_capacity: agent
                    .inventory
                    .capacity
                    .get("food")
                    .copied()
                    .unwrap_or(u32::MAX),
                water_capacity: agent
                    .inventory
                    .capacity
                    .get("water")
                    .copied()
                    .unwrap_or(u32::MAX),
            },
            employment: EmploymentSnapshot {
                employer_id: agent.employer.clone(),
                wage,
                is_employed: agent.employer.is_some(),
            },
            skills: SkillSnapshot {
                productivity: agent.skills.get("productivity").copied().unwrap_or(0.0),
                social: agent.skills.get("social").copied().unwrap_or(0.0),
            },
            housing_id: agent.housing_id.clone(),
            market: MarketSnapshot {
                food_price,
                water_price,
                food_available,
                water_available,
                job_openings,
                best_wage,
            },
            goals: agent.goals.clone(),
            memory: MemorySnapshot {
                last_intent: memory
                    .as_ref()
                    .and_then(|m| m.recent_decisions.last().cloned()),
                last_rejection: memory
                    .as_ref()
                    .and_then(|m| m.last_rejection.as_ref().map(|r| format!("{:?}", r))),
                successes: memory.map_or(0, |m| m.successes),
                failures: memory.map_or(0, |m| m.failures),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observation_reflects_authoritative_state() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        {
            let agent = w.state.agents.get_mut(&agent_id).unwrap();
            agent.money = 42.0;
            agent.needs.hunger = 0.7;
            agent.inventory.add_resource("food", 3);
            agent.employer = Some("company-000".into());
        }
        let obs = w.observe_agent(&agent_id).unwrap();
        assert_eq!(obs.agent_id, "agent-0000");
        assert_eq!(obs.money, 42.0);
        assert!((obs.needs.hunger - 0.7).abs() < f64::EPSILON);
        assert_eq!(obs.inventory.food, 3);
        assert!(obs.employment.is_employed);
        assert_eq!(obs.employment.employer_id.as_deref(), Some("company-000"));
    }

    #[test]
    fn observation_is_immutable_value_type() {
        let w = World::initialize(42, 1, 0);
        let agent_id = w.state.agents.keys().next().unwrap().clone();
        let mut obs = w.observe_agent(&agent_id).unwrap();
        obs.money = 999999.0;
        let obs2 = w.observe_agent(&agent_id).unwrap();
        assert!((obs2.money - obs.money).abs() > 1.0);
        let agent = w.state.agents.get(&agent_id).unwrap();
        assert!((agent.money - obs2.money).abs() < f64::EPSILON);
    }

    #[test]
    fn observation_is_deterministic() {
        let mut w1 = World::initialize(1234, 5, 2);
        let mut w2 = World::initialize(1234, 5, 2);
        w1.advance(100);
        w2.advance(100);
        let id1 = w1.state.agents.keys().next().unwrap().clone();
        let id2 = w2.state.agents.keys().next().unwrap().clone();
        let o1 = w1.observe_agent(&id1).unwrap();
        let o2 = w2.observe_agent(&id2).unwrap();
        assert_eq!(o1.money, o2.money);
        assert_eq!(o1.inventory.food, o2.inventory.food);
        assert_eq!(o1.needs.hunger, o2.needs.hunger);
        assert_eq!(o1.tick, o2.tick);
    }

    #[test]
    fn observation_unknown_agent_is_none() {
        let w = World::initialize(42, 1, 0);
        assert!(w.observe_agent("agent-9999").is_none());
    }
}
