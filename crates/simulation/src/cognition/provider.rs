use serde::{Deserialize, Serialize};

use crate::cognition::{
    AgentIntent, AgentObservation, CognitionResult, CRITICAL_NEED_THRESHOLD,
    FATIGUE_REST_THRESHOLD, SAFETY_MONEY_THRESHOLD,
};
use crate::resources::{FOOD_BASE_PRICE, WATER_BASE_PRICE};
use crate::AgentBehaviors;

/// Abstraction boundary between the authoritative simulation and agent
/// decision-making.
///
/// The simulation owns state; a provider only observes and proposes.
/// Providers are deterministic by default and require no network, API key,
/// or external service. An LLM adapter would implement this same trait in a
/// later phase without changing the simulation's authority model.
pub trait CognitionProvider {
    fn name(&self) -> &str;

    /// Decide what the agent intends to do, given a bounded observation and behavioral traits.
    /// Returns a proposal; the simulation still validates and executes.
    /// Behaviors influence decision boundaries and risk assessment.
    fn decide(&mut self, observation: &AgentObservation, behaviors: &AgentBehaviors) -> CognitionResult;
}

/// Default deterministic rule-based cognition provider.
///
/// Implements survival-first, economy-aware rules with behavioral trait
/// variation. This is the baseline used for testing, offline operation, and
/// as a fallback. It is intentionally unsophisticated: it exists to prove the
/// architecture, not to simulate intelligence. Decisions are influenced by
/// the agent's behaviors, producing explainable variation between agents with
/// different traits.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeterministicRuleProvider;

impl Default for DeterministicRuleProvider {
    fn default() -> Self {
        Self
    }
}

impl CognitionProvider for DeterministicRuleProvider {
    fn name(&self) -> &str {
        "deterministic-rules"
    }

    fn decide(&mut self, obs: &AgentObservation, behaviors: &AgentBehaviors) -> CognitionResult {
        let food_price = obs.market.food_price.max(FOOD_BASE_PRICE);
        let water_price = obs.market.water_price.max(WATER_BASE_PRICE);
        // Behavioral traits influence decision boundaries and risk assessment.
        let saving_pref = behaviors.saving_preference;
        let consumption_pref = behaviors.consumption_preference;
        let risk_tolerance = behaviors.risk_tolerance;
        let work_pref = behaviors.work_preference;
        let social_pref = behaviors.social_preference;
        // 1. Critical survival: buy what is missing when we can afford it.
        // If saving preference is high and this is not a critical survival situation,
        // the agent may choose to save rather than spend. However, critical needs
        // always take precedence over saving preferences.
        if obs.needs.hunger > CRITICAL_NEED_THRESHOLD
            && obs.inventory.food == 0
            && obs.money >= food_price
        {
            return CognitionResult {
                intent: AgentIntent::Buy {
                    resource: "food".to_string(),
                    quantity: 1,
                },
                reasoning: format!(
                    "critical hunger ({:.2}), no food, {} N available for food at {:.2} N",
                    obs.needs.hunger, obs.money, food_price
                ),
            };
        }

        if obs.needs.thirst > CRITICAL_NEED_THRESHOLD
            && obs.inventory.water == 0
            && obs.money >= water_price
        {
            return CognitionResult {
                intent: AgentIntent::Buy {
                    resource: "water".to_string(),
                    quantity: 1,
                },
                reasoning: format!(
                    "critical thirst ({:.2}), no water, {} N available for water at {:.2} N",
                    obs.needs.thirst, obs.money, water_price
                ),
            };
        }

        // 2. Employment decisions.
        // Work preference influences likelihood of seeking employment
        let work_influence = work_pref; // 0.0 = asocial, 1.0 = highly motivated to work
        
        if !obs.employment.is_employed {
            // High work preference makes seeking employment more likely
            let seek_employment_likelihood = if work_pref > 0.5 {
                1.0
            } else if work_pref > 0.0 {
                work_pref
            } else {
                0.5  // default baseline
            };
            
            if seek_employment_likelihood > 0.5 && obs.market.job_openings > 0 && obs.money < SAFETY_MONEY_THRESHOLD {
                return CognitionResult {
                    intent: AgentIntent::SeekEmployment,
                    reasoning: format!(
                        "unemployed, {} N savings, {} job openings available (work_pref={:.2})",
                        obs.money, obs.market.job_openings, work_influence
                    ),
                };
            }
            if obs.money >= SAFETY_MONEY_THRESHOLD {
                // High saving preference makes saving more likely when above threshold
                let saving_influence = saving_pref;
                if saving_influence > 0.5 && obs.needs.hunger <= CRITICAL_NEED_THRESHOLD {
                    return CognitionResult {
                        intent: AgentIntent::SaveMoney,
                        reasoning: format!(
                            "unemployed but holding {} N above safety threshold (saving_pref={:.2})",
                            obs.money, saving_influence
                        ),
                    };
                }
            }
            return CognitionResult {
                intent: AgentIntent::SearchOpportunity,
                reasoning: format!(
                    "unemployed, no affordable path to employment yet (work_pref={:.2})",
                    work_influence
                ),
            };
        }

        // 3. Employed: rest when fatigued off-hours, otherwise maintain.
        if obs.needs.fatigue > FATIGUE_REST_THRESHOLD && !obs.is_work_hours {
            return CognitionResult {
                intent: AgentIntent::Rest,
                reasoning: format!(
                    "fatigue {:.2} above rest threshold {:.2}, off-hours",
                    obs.needs.fatigue, FATIGUE_REST_THRESHOLD
                ),
            };
        }

        CognitionResult {
            intent: AgentIntent::SearchOpportunity,
            reasoning: "needs satisfied and employed; maintain status quo".to_string(),
        }
    }
}

/// Programmable cognition boundary for tests and future external engines.
///
/// Holds a map of pre-decided intents keyed by agent id. When no decision is
/// queued for an agent it falls back to `SearchOpportunity`. No network,
/// API keys, or external services are involved — this is purely an injection
/// point for harness-driven or future external cognition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualCognitionProvider {
    pub decisions: std::collections::HashMap<String, AgentIntent>,
}

impl ManualCognitionProvider {
    pub fn new() -> Self {
        Self {
            decisions: std::collections::HashMap::new(),
        }
    }

    pub fn with_decisions(decisions: Vec<(String, AgentIntent)>) -> Self {
        Self {
            decisions: decisions.into_iter().collect(),
        }
    }
}

impl Default for ManualCognitionProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl CognitionProvider for ManualCognitionProvider {
    fn name(&self) -> &str {
        "manual"
    }

    fn decide(&mut self, observation: &AgentObservation, _behaviors: &AgentBehaviors) -> CognitionResult {
        let intent = self
            .decisions
            .remove(&observation.agent_id)
            .unwrap_or(AgentIntent::SearchOpportunity);
        CognitionResult {
            reasoning: format!(
                "manual decision injected for agent {}",
                observation.agent_id
            ),
            intent,
        }
    }
}

/// Provider kind stored in persistent simulation state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProviderKind {
    #[default]
    Deterministic,
    Manual,
}

/// Cognition configuration stored in authoritative state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CognitionConfig {
    pub enabled: bool,
    pub provider_kind: ProviderKind,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cognition::{
        EmploymentSnapshot, InventorySnapshot, MarketSnapshot, MemorySnapshot, NeedsSnapshot,
        SkillSnapshot,
    };

    fn critical_obs() -> AgentObservation {
        AgentObservation {
            agent_id: "agent-0000".into(),
            name: "Agent-0".into(),
            age: 25,
            tick: 0,
            hour_of_day: 12,
            day: 1,
            is_night: false,
            is_work_hours: false,
            location: "district-0".into(),
            needs: NeedsSnapshot {
                hunger: 0.8,
                thirst: 0.1,
                fatigue: 0.1,
            },
            money: 10.0,
            inventory: InventorySnapshot {
                food: 0,
                water: 5,
                food_capacity: 10,
                water_capacity: 5,
            },
            employment: EmploymentSnapshot {
                employer_id: None,
                wage: 0.0,
                is_employed: false,
            },
            skills: SkillSnapshot {
                productivity: 0.5,
                social: 0.5,
            },
            housing_id: None,
            market: MarketSnapshot {
                food_price: FOOD_BASE_PRICE,
                water_price: WATER_BASE_PRICE,
                food_available: 100,
                water_available: 100,
                job_openings: 0,
                best_wage: None,
            },
            goals: vec![],
            memory: MemorySnapshot {
                last_intent: None,
                last_rejection: None,
                successes: 0,
                failures: 0,
            },
        }
    }

    #[test]
    fn deterministic_provider_buys_food_when_starving() {
        let obs = critical_obs();
        let mut provider = DeterministicRuleProvider;
        let behaviors = &AgentBehaviors::default();
        let result = provider.decide(&obs, behaviors);
        assert!(
            matches!(result.intent, AgentIntent::Buy { ref resource, quantity } if resource == "food" && quantity == 1),
            "expected buy food, got {:?}",
            result.intent
        );
    }

    #[test]
    fn deterministic_provider_does_not_buy_without_money() {
        let mut obs = critical_obs();
        obs.money = 0.0;
        let mut provider = DeterministicRuleProvider;
        let behaviors = &AgentBehaviors::default();
        let result = provider.decide(&obs, behaviors);
        assert!(!matches!(result.intent, AgentIntent::Buy { .. }));
    }

    #[test]
    fn deterministic_provider_seeks_employment_when_unemployed() {
        let mut obs = critical_obs();
        obs.needs.hunger = 0.1;
        obs.needs.thirst = 0.1;
        obs.money = 10.0;
        obs.market.job_openings = 3;
        let mut provider = DeterministicRuleProvider;
        let behaviors = &AgentBehaviors::default();
        let result = provider.decide(&obs, behaviors);
        assert!(matches!(result.intent, AgentIntent::SeekEmployment));
    }

    #[test]
    fn deterministic_provider_defaults_to_search_opportunity() {
        let mut obs = critical_obs();
        obs.needs.hunger = 0.1;
        obs.needs.thirst = 0.1;
        obs.employment.is_employed = true;
        obs.employment.employer_id = Some("company-000".into());
        obs.needs.fatigue = 0.1;
        let mut provider = DeterministicRuleProvider;
        let behaviors = &AgentBehaviors::default();
        let result = provider.decide(&obs, behaviors);
        assert!(matches!(result.intent, AgentIntent::SearchOpportunity));
    }

    #[test]
    fn manual_provider_uses_injected_decision() {
        let obs = critical_obs();
        let behaviors = &AgentBehaviors::default();
        let mut provider = ManualCognitionProvider::with_decisions(vec![(
            "agent-0000".into(),
            AgentIntent::QuitJob,
        )]);
        let result = provider.decide(&obs, behaviors);
        assert!(matches!(result.intent, AgentIntent::QuitJob));
        let fallback = provider.decide(&obs, behaviors);
        assert!(matches!(fallback.intent, AgentIntent::SearchOpportunity));
    }

    #[test]
    fn deterministic_provider_is_pure() {
        let obs = critical_obs();
        let mut p1 = DeterministicRuleProvider;
        let mut p2 = DeterministicRuleProvider;
        assert_eq!(p1.decide(&obs, &AgentBehaviors::default()).intent, p2.decide(&obs, &AgentBehaviors::default()).intent);
    }
}
