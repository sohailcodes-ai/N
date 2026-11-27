use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::resources::{AgentNeeds, AgentStatus, DEFAULT_FOOD_CAPACITY, DEFAULT_WATER_CAPACITY};

/// Behavioral traits affecting agent decision-making.
///
/// These traits introduce deterministic variation between agents without
/// overriding basic survival constraints. Traits are serialized and persist
/// through snapshots and replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentBehaviors {
    /// Preference for saving vs spending (0.0 = spendthrift, 1.0 = miser)
    pub saving_preference: f64,
    /// Preference for immediate vs delayed consumption (0.0 = immediate, 1.0 = delayed)
    pub consumption_preference: f64,
    /// Risk tolerance (0.0 = risk-averse, 1.0 = risk-seeking)
    pub risk_tolerance: f64,
    /// Work preference (0.0 = leisure-focused, 1.0 = work-focused)
    pub work_preference: f64,
    /// Social preference (0.0 = asocial, 1.0 = sociable)
    pub social_preference: f64,
}

impl Default for AgentBehaviors {
    fn default() -> Self {
        Self {
            saving_preference: 0.5,
            consumption_preference: 0.5,
            risk_tolerance: 0.5,
            work_preference: 0.5,
            social_preference: 0.5,
        }
    }
}
                    
/// Persistent social relationships between agents.
/// Relationships evolve through simulation interactions and persist
/// through snapshots and deterministic replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SocialRelationships {
    /// Trust level between agents (0.0 = distrust, 1.0 = full trust)
    pub trust: f64,
    /// Familiarity level (0.0 = unknown, 1.0 = well-known)
    pub familiarity: f64,
    /// Cooperation score (0.0 = hostile, 1.0 = highly cooperative)
    pub cooperation: f64,
    /// Conflict score (0.0 = no conflict, 1.0 = high conflict)
    pub conflict: f64,
    /// Interaction count (tracks total interactions)
    pub interaction_count: u32,
    /// Last interaction tick
    pub last_interaction_tick: u64,
}

impl Default for SocialRelationships {
    fn default() -> Self {
        Self {
            trust: 0.0,
            familiarity: 0.0,
            cooperation: 0.5,
            conflict: 0.0,
            interaction_count: 0,
            last_interaction_tick: 0,
        }
    }
}

/// Evolve social relationships between two agents based on their interaction.
/// This function is deterministic and uses the agents' behavioral traits.
/// Called by the simulation after agents interact.
/// Relationships persist through snapshots and deterministic replay.
pub fn evolve_social_relationships(
    a: &mut SocialRelationships,
    b: &mut SocialRelationships,
    interaction_type: &str,
    a_behaviors: &AgentBehaviors,
    b_behaviors: &AgentBehaviors,
) {
    let social_pref_a = a_behaviors.social_preference;
    let social_pref_b = b_behaviors.social_preference;
    let intensity = 0.1;

    let effective_intensity_a = intensity * social_pref_a;
    let effective_intensity_b = intensity * social_pref_b;

    match interaction_type {
        "cooperate" => {
            let cooperation_change =
                (a.cooperation.min(1.0) + b.cooperation.min(1.0)) / 2.0;
            a.cooperation = (a.cooperation + cooperation_change).min(1.0);
            b.cooperation = (b.cooperation + cooperation_change).min(1.0);
            let familiarity_change = (effective_intensity_a + effective_intensity_b) / 2.0;
            a.familiarity = (a.familiarity + familiarity_change).min(1.0);
            b.familiarity = (b.familiarity + familiarity_change).min(1.0);
            let trust_change = effective_intensity_a.min(1.0 - a.trust)
                + effective_intensity_b.min(1.0 - b.trust);
            a.trust = (a.trust + trust_change).min(1.0);
            b.trust = (b.trust + trust_change).min(1.0);
            let conflict_decrease = cooperation_change;
            a.conflict = a.conflict.max(0.0).max(a.conflict - conflict_decrease);
            b.conflict = b.conflict.max(0.0).max(b.conflict - conflict_decrease);
        }
        "conflict" => {
            let conflict_change = (effective_intensity_a + effective_intensity_b) / 2.0;
            a.conflict = (a.conflict + conflict_change).min(1.0);
            b.conflict = (b.conflict + conflict_change).min(1.0);
            let cooperation_decrease = effective_intensity_a
                .min(1.0 - a.cooperation)
                + effective_intensity_b.min(1.0 - b.cooperation);
            a.cooperation = a.cooperation.max(0.0).max(a.cooperation - cooperation_decrease);
            b.cooperation = b.cooperation.max(0.0).max(b.cooperation - cooperation_decrease);
            let familiarity_change = (effective_intensity_a + effective_intensity_b) / 4.0;
            a.familiarity = (a.familiarity + familiarity_change).min(1.0);
            b.familiarity = (b.familiarity + familiarity_change).min(1.0);
            let trust_decrease = effective_intensity_a.min(1.0 - a.trust)
                + effective_intensity_b.min(1.0 - b.trust);
            a.trust = a.trust.max(0.0).max(a.trust - trust_decrease);
            b.trust = b.trust.max(0.0).max(b.trust - trust_decrease);
        }
        "assist" => {
            let assistance_strength = effective_intensity_a.min(1.0 - a.cooperation)
                + effective_intensity_b.min(1.0 - b.cooperation);
            a.cooperation = (a.cooperation + assistance_strength).min(1.0);
            b.cooperation = (b.cooperation + assistance_strength).min(1.0);
            let trust_change = (effective_intensity_a + effective_intensity_b) / 4.0;
            a.trust = (a.trust + trust_change).min(1.0);
            b.trust = (b.trust + trust_change).min(1.0);
            let familiarity_change = effective_intensity_a.min(1.0 - a.familiarity)
                + effective_intensity_b.min(1.0 - b.familiarity);
            a.familiarity = (a.familiarity + familiarity_change).min(1.0);
            b.familiarity = (b.familiarity + familiarity_change).min(1.0);
        }
        "neutral" => {
            if a.interaction_count % 5 == 0 {
                let slow_familiarity = 0.02;
                a.familiarity = (a.familiarity + slow_familiarity).min(1.0);
                b.familiarity = (b.familiarity + slow_familiarity).min(1.0);
            }
        }
        _ => {}
    }

    a.interaction_count += 1;
    b.interaction_count += 1;
    let tick = 0;
    a.last_interaction_tick = tick;
    b.last_interaction_tick = tick;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentInventory {
    pub resources: HashMap<String, u32>,
    pub capacity: HashMap<String, u32>,
}

impl AgentInventory {
    pub fn new(capacities: HashMap<String, u32>) -> Self {
        Self {
            resources: HashMap::new(),
            capacity: capacities,
        }
    }

    pub fn add_resource(&mut self, resource: &str, amount: u32) -> (bool, u32) {
        if amount == 0 {
            return (true, 0);
        }
        let current = self.resources.get(resource).copied().unwrap_or(0);
        let cap = self.capacity.get(resource).copied().unwrap_or(u32::MAX);
        let new_total = current.saturating_add(amount);
        if new_total > cap {
            let actual = cap.saturating_sub(current);
            self.resources.insert(resource.to_string(), cap);
            (actual > 0, actual)
        } else {
            self.resources.insert(resource.to_string(), new_total);
            (true, amount)
        }
    }

    pub fn remove_resource(&mut self, resource: &str, amount: u32) -> (bool, u32) {
        if amount == 0 {
            return (true, 0);
        }
        let current = self.resources.get(resource).copied().unwrap_or(0);
        if current < amount {
            self.resources.remove(resource);
            return (false, current);
        }
        let new_val = current - amount;
        if new_val == 0 {
            self.resources.remove(resource);
        } else {
            self.resources.insert(resource.to_string(), new_val);
        }
        (true, amount)
    }

    pub fn has_resource(&self, resource: &str) -> bool {
        self.resources.get(resource).copied().unwrap_or(0) > 0
    }

    pub fn resource_quantity(&self, resource: &str) -> u32 {
        self.resources.get(resource).copied().unwrap_or(0)
    }
}

pub fn default_inventory() -> AgentInventory {
    let mut caps = HashMap::new();
    caps.insert("food".to_string(), DEFAULT_FOOD_CAPACITY);
    caps.insert("water".to_string(), DEFAULT_WATER_CAPACITY);
    AgentInventory::new(caps)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentState {
    pub id: String,
    pub name: String,
    pub age: u8,
    pub skills: HashMap<String, f64>,
    pub money: f64,
    pub inventory: AgentInventory,
    pub employer: Option<String>,
    pub location: String,
    pub status: AgentStatus,
    pub needs: AgentNeeds,
    pub experience: HashMap<String, f64>,
    pub memories: Vec<String>,
    pub goals: Vec<String>,
    pub housing_id: Option<String>,
    pub behaviors: AgentBehaviors,
    /// Persistent social relationships between agents.
    /// Relationships evolve through simulation interactions and persist
    /// through snapshots and deterministic replay.
    pub social_relations: SocialRelationships,
}
