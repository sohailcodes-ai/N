use crate::cognition::{AgentIntent, RejectionReason, ValidationResult};
use crate::resources::{FOOD_BASE_PRICE, WATER_BASE_PRICE};
use crate::World;

impl World {
    /// Validate a proposed intent against the authoritative simulation state.
    ///
    /// The validator never trusts the cognition provider: every check reads
    /// authoritative state (money, inventory, market listings, employment,
    /// location) and ignores anything the provider claimed.
    pub fn validate_intent(&self, agent_id: &str, intent: &AgentIntent) -> ValidationResult {
        let agent = match self.state.agents.get(agent_id) {
            Some(a) => a,
            None => {
                return ValidationResult::rejected(RejectionReason::AgentNotFound);
            }
        };

        match intent {
            AgentIntent::Rest => ValidationResult::accepted(),
            AgentIntent::Eat => {
                if agent.inventory.resource_quantity("food") >= 1 {
                    ValidationResult::accepted()
                } else {
                    ValidationResult::rejected(RejectionReason::MissingResource)
                }
            }
            AgentIntent::Drink => {
                if agent.inventory.resource_quantity("water") >= 1 {
                    ValidationResult::accepted()
                } else {
                    ValidationResult::rejected(RejectionReason::MissingResource)
                }
            }
            AgentIntent::Work => {
                if agent.employer.is_none() {
                    ValidationResult::rejected(RejectionReason::NotEmployed)
                } else if !self.clock.is_work_hours() {
                    ValidationResult::rejected(RejectionReason::PolicyDenied)
                } else {
                    ValidationResult::accepted()
                }
            }
            AgentIntent::Buy { resource, quantity } => {
                if *quantity == 0 {
                    return ValidationResult::rejected(RejectionReason::AlreadySatisfied);
                }
                if resource != "food" && resource != "water" {
                    return ValidationResult::rejected(RejectionReason::UnavailableResource);
                }
                let price = self.state.markets.prices.get(resource).copied().unwrap_or(
                    if resource == "food" {
                        FOOD_BASE_PRICE
                    } else {
                        WATER_BASE_PRICE
                    },
                );
                let total_cost = price * *quantity as f64;
                if agent.money < total_cost {
                    return ValidationResult::rejected(RejectionReason::InsufficientFunds);
                }
                let listing_available = self
                    .state
                    .markets
                    .listings
                    .iter()
                    .any(|l| l.resource == *resource && l.quantity >= *quantity);
                if !listing_available {
                    return ValidationResult::rejected(RejectionReason::UnavailableResource);
                }
                let capacity = agent
                    .inventory
                    .capacity
                    .get(resource)
                    .copied()
                    .unwrap_or(u32::MAX);
                let current = agent.inventory.resource_quantity(resource);
                if current.saturating_add(*quantity) > capacity {
                    return ValidationResult::rejected(RejectionReason::CapacityExceeded);
                }
                ValidationResult::accepted()
            }
            AgentIntent::SeekEmployment => {
                if agent.employer.is_some() {
                    ValidationResult::rejected(RejectionReason::AlreadySatisfied)
                } else if self.state.labor_market.job_openings.is_empty() {
                    ValidationResult::rejected(RejectionReason::NoAvailableJob)
                } else {
                    ValidationResult::accepted()
                }
            }
            AgentIntent::QuitJob => {
                if agent.employer.is_none() {
                    ValidationResult::rejected(RejectionReason::NotEmployed)
                } else {
                    ValidationResult::accepted()
                }
            }
            AgentIntent::Move { district_id } => {
                if self.state.city.districts.contains_key(district_id) {
                    ValidationResult::accepted()
                } else {
                    ValidationResult::rejected(RejectionReason::InvalidLocation)
                }
            }
            AgentIntent::SaveMoney => ValidationResult::accepted(),
            AgentIntent::SearchOpportunity => ValidationResult::accepted(),
        }
    }

    /// Find the best market listing for a purchase: same-district sellers
    /// preferred, then lowest price, then deterministic seller id order.
    pub(crate) fn find_buy_listing(
        &self,
        resource: &str,
        quantity: u32,
        agent_location: &str,
    ) -> Option<(usize, f64)> {
        let mut candidates: Vec<(usize, f64, u8, String)> = self
            .state
            .markets
            .listings
            .iter()
            .enumerate()
            .filter(|(_, l)| l.resource == resource && l.quantity >= quantity)
            .map(|(i, l)| {
                let same_district = self
                    .state
                    .companies
                    .get(&l.seller_id)
                    .map(|c| c.location == agent_location)
                    .unwrap_or(false);
                (
                    i,
                    l.price,
                    if same_district { 0u8 } else { 1u8 },
                    l.seller_id.clone(),
                )
            })
            .collect();
        candidates.sort_by(|a, b| {
            a.2.cmp(&b.2)
                .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.3.cmp(&b.3))
        });
        candidates
            .into_iter()
            .map(|(i, price, _, _)| (i, price))
            .next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AgentIntent;

    #[test]
    fn buy_with_enough_money_and_listing_is_accepted() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.tick(); // company-000 lists food
        let intent = AgentIntent::Buy {
            resource: "food".into(),
            quantity: 1,
        };
        {
            let agent = w.state.agents.get_mut(&agent_id).unwrap();
            agent.money = 100.0;
        }
        let result = w.validate_intent(&agent_id, &intent);
        assert!(
            result.accepted,
            "buy should be accepted: {:?}",
            result.reason
        );
    }

    #[test]
    fn buy_without_money_is_rejected() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.tick();
        {
            let agent = w.state.agents.get_mut(&agent_id).unwrap();
            agent.money = 0.0;
        }
        let intent = AgentIntent::Buy {
            resource: "food".into(),
            quantity: 1,
        };
        let result = w.validate_intent(&agent_id, &intent);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::InsufficientFunds));
    }

    #[test]
    fn buy_unavailable_quantity_is_rejected() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.tick();
        {
            let agent = w.state.agents.get_mut(&agent_id).unwrap();
            agent.money = 1_000_000.0;
        }
        let intent = AgentIntent::Buy {
            resource: "food".into(),
            quantity: 100_000,
        };
        let result = w.validate_intent(&agent_id, &intent);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::UnavailableResource));
    }

    #[test]
    fn buy_unknown_resource_is_rejected() {
        let w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        let intent = AgentIntent::Buy {
            resource: "energy".into(),
            quantity: 1,
        };
        let result = w.validate_intent(&agent_id, &intent);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::UnavailableResource));
    }

    #[test]
    fn work_without_employment_is_rejected() {
        // agent-0000/agent-0001 are employed at genesis seed 42; use agent-0002.
        let w = World::initialize(42, 10, 3);
        let agent_id = "agent-0002".to_string();
        let result = w.validate_intent(&agent_id, &AgentIntent::Work);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::NotEmployed));
    }

    #[test]
    fn work_outside_work_hours_is_rejected() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        {
            let agent = w.state.agents.get_mut(&agent_id).unwrap();
            agent.employer = Some("company-000".into());
        }
        w.clock.tick = 23 * crate::clock::TICKS_PER_HOUR; // night
        let result = w.validate_intent(&agent_id, &AgentIntent::Work);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::PolicyDenied));
    }

    #[test]
    fn move_to_nonexistent_district_is_rejected() {
        let w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        let intent = AgentIntent::Move {
            district_id: "district-99".into(),
        };
        let result = w.validate_intent(&agent_id, &intent);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::InvalidLocation));
    }

    #[test]
    fn seek_employment_when_employed_is_rejected() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        {
            let agent = w.state.agents.get_mut(&agent_id).unwrap();
            agent.employer = Some("company-000".into());
        }
        let result = w.validate_intent(&agent_id, &AgentIntent::SeekEmployment);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::AlreadySatisfied));
    }

    #[test]
    fn quit_job_without_employment_is_rejected() {
        // agent-0000/agent-0001 are employed at genesis seed 42; use agent-0002.
        let w = World::initialize(42, 10, 3);
        let agent_id = "agent-0002".to_string();
        let result = w.validate_intent(&agent_id, &AgentIntent::QuitJob);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::NotEmployed));
    }

    #[test]
    fn eat_without_food_is_rejected() {
        let w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        let result = w.validate_intent(&agent_id, &AgentIntent::Eat);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::MissingResource));
    }

    #[test]
    fn unknown_agent_is_rejected() {
        let w = World::initialize(42, 1, 1);
        let result = w.validate_intent("agent-9999", &AgentIntent::Rest);
        assert!(!result.accepted);
        assert_eq!(result.reason, Some(RejectionReason::AgentNotFound));
    }

    #[test]
    fn rest_and_save_money_always_valid() {
        let w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000".to_string();
        assert!(w.validate_intent(&agent_id, &AgentIntent::Rest).accepted);
        assert!(
            w.validate_intent(&agent_id, &AgentIntent::SaveMoney)
                .accepted
        );
        assert!(
            w.validate_intent(&agent_id, &AgentIntent::SearchOpportunity)
                .accepted
        );
    }
}
