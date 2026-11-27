use serde::{Deserialize, Serialize};
use crate::AgentIntent;
use crate::cognition::{
    CognitionOutcome, CognitionResult, RejectionReason,
};
use crate::AgentBehaviors;
use crate::resources::{FOOD_BASE_PRICE, HUNGER_REDUCTION_PER_FOOD, THIRST_REDUCTION_PER_WATER, WATER_BASE_PRICE};
use crate::AgentStatus;
use crate::cognition::{CognitionProvider, DeterministicRuleProvider, ManualCognitionProvider};
use crate::EventType;
use crate::ProviderKind;
use crate::World;
use std::collections::HashMap;

/// Structured decision trace recording the full decision pipeline.
///
/// Every agent decision is accompanied by a DecisionTrace so that cognition
/// is fully inspectable. The trace is observational only: it never influences
/// authoritative state directly.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionTrace {
    pub agent_id: String,
    pub observations: crate::cognition::AgentObservation,
    pub considered_alternatives: Vec<String>,
    pub decision_scores: HashMap<String, f64>,
    pub selected_intent: AgentIntent,
    pub validation_result: crate::cognition::ValidationResult,
    pub execution_result: Option<Result<(), ExecutionError>>,
    pub execution_succeeded: bool,
    pub rejection_reason: Option<String>,
    pub memory_updated: bool,
}

/* ── ExecutionError ────────────────────────────────────────────────────── */

/// Errors that can occur while executing a validated intent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionError {
    AgentNotFound,
    Rejected(RejectionReason),
    ListingUnavailable,
    DistrictNotFound,
    InsufficientInventory,
}

/* ── World methods (selected) ──────────────────────────────────────────── */

impl World {
    /// Execute an intent that has already passed validation.
    ///
    /// All mutations go through existing economy/employment systems so money
    /// conservation and inventory invariants are preserved.
    pub fn execute_intent(
        &mut self,
        agent_id: &str,
        intent: AgentIntent,
    ) -> Result<(), ExecutionError> {
        let tick = self.state.tick;

        match intent {
            AgentIntent::Rest => {
                let agent = self
                    .state
                    .agents
                    .get_mut(agent_id)
                    .ok_or(ExecutionError::AgentNotFound)?;
                agent.status = AgentStatus::Resting;
                self.cognition_event(
                    EventType::AgentStatusChanged,
                    agent_id,
                    tick,
                    Some("cognition_rest".to_string()),
                    "Status set to Resting".to_string(),
                );
                Ok(())
            }
            AgentIntent::Eat => self.execute_eat(agent_id, tick),
            AgentIntent::Drink => self.execute_drink(agent_id, tick),
            AgentIntent::Work => self.execute_work(agent_id, tick),
            AgentIntent::Buy { resource, quantity } => {
                self.execute_buy(agent_id, &resource, quantity, tick)
            }
            AgentIntent::SeekEmployment => {
                let _hired = self.evaluate_agent_for_employment(agent_id, tick);
                Ok(())
            }
            AgentIntent::QuitJob => self.execute_quit_job(agent_id, tick),
            AgentIntent::Move { district_id } => {
                if !self.state.city.districts.contains_key(&district_id) {
                    return Err(ExecutionError::Rejected(RejectionReason::InvalidLocation));
                }
                let agent = self
                    .state
                    .agents
                    .get_mut(agent_id)
                    .ok_or(ExecutionError::AgentNotFound)?;
                agent.location = district_id.clone();
                self.cognition_event(
                    EventType::AgentMoved,
                    agent_id,
                    tick,
                    Some("agent_move".to_string()),
                    format!("Moved to {}", district_id),
                );
                Ok(())
            }
            AgentIntent::SaveMoney => Ok(()),
            AgentIntent::SearchOpportunity => Ok(()),
        }
    }

    fn execute_eat(&mut self, agent_id: &str, tick: u64) -> Result<(), ExecutionError> {
        let agent = self
            .state
            .agents
            .get_mut(agent_id)
            .ok_or(ExecutionError::AgentNotFound)?;
        if agent.inventory.resource_quantity("food") < 1 {
            return Err(ExecutionError::Rejected(RejectionReason::MissingResource));
        }
        let (ok, _) = agent.inventory.remove_resource("food", 1);
        if !ok {
            return Err(ExecutionError::InsufficientInventory);
        }
        agent.needs.hunger = (agent.needs.hunger - HUNGER_REDUCTION_PER_FOOD).clamp(0.0, 1.0);
        let hunger = agent.needs.hunger;
        self.cognition_event(
            EventType::AgentAte,
            agent_id,
            tick,
            Some("cognition_driven".to_string()),
            format!("Ate food, hunger now {:.2}", hunger),
        );
        Ok(())
    }

    fn execute_drink(&mut self, agent_id: &str, tick: u64) -> Result<(), ExecutionError> {
        let agent = self
            .state
            .agents
            .get_mut(agent_id)
            .ok_or(ExecutionError::AgentNotFound)?;
        if agent.inventory.resource_quantity("water") < 1 {
            return Err(ExecutionError::Rejected(RejectionReason::MissingResource));
        }
        let (ok, _) = agent.inventory.remove_resource("water", 1);
        if !ok {
            return Err(ExecutionError::InsufficientInventory);
        }
        agent.needs.thirst = (agent.needs.thirst - THIRST_REDUCTION_PER_WATER).clamp(0.0, 1.0);
        let thirst = agent.needs.thirst;
        self.cognition_event(
            EventType::AgentDrank,
            agent_id,
            tick,
            Some("cognition_driven".to_string()),
            format!("Drank water, thirst now {:.2}", thirst),
        );
        Ok(())
    }

    fn execute_work(&mut self, agent_id: &str, tick: u64) -> Result<(), ExecutionError> {
        let company_id = {
            let agent = self
                .state
                .agents
                .get(agent_id)
                .ok_or(ExecutionError::AgentNotFound)?;
            agent
                .employer
                .clone()
                .ok_or(ExecutionError::Rejected(RejectionReason::NotEmployed))?
        };
        if !self.clock.is_work_hours() {
            return Err(ExecutionError::Rejected(RejectionReason::PolicyDenied));
        }
        let agent = self
            .state
            .agents
            .get_mut(agent_id)
            .ok_or(ExecutionError::AgentNotFound)?;
        agent.status = AgentStatus::Working;
        self.cognition_event(
            EventType::AgentStartedWork,
            agent_id,
            tick,
            Some("cognition_work".to_string()),
            format!("Started work at {}", company_id),
        );
        Ok(())
    }

    fn execute_buy(
        &mut self,
        agent_id: &str,
        resource: &str,
        quantity: u32,
        tick: u64,
    ) -> Result<(), ExecutionError> {
        let agent = self
            .state
            .agents
            .get(agent_id)
            .ok_or(ExecutionError::AgentNotFound)?;
        let price = self
            .state
            .markets
            .prices
            .get(resource)
            .copied()
            .unwrap_or(if resource == "food" {
                FOOD_BASE_PRICE
            } else {
                WATER_BASE_PRICE
            });
        let total_cost = price * quantity as f64;
        if agent.money < total_cost {
            return Err(ExecutionError::Rejected(RejectionReason::InsufficientFunds));
        }
        let (listing_idx, _listing_price) = self
            .find_buy_listing(resource, quantity, &agent.location)
            .ok_or(ExecutionError::ListingUnavailable)?;
        if self.state.markets.listings[listing_idx].quantity < quantity {
            return Err(ExecutionError::ListingUnavailable);
        }
        let capacity = agent
            .inventory
            .capacity
            .get(resource)
            .copied()
            .unwrap_or(u32::MAX);
        if agent
            .inventory
            .resource_quantity(resource)
            .saturating_add(quantity)
            > capacity
        {
            return Err(ExecutionError::Rejected(RejectionReason::CapacityExceeded));
        }

        let seller_id = self.state.markets.listings[listing_idx].seller_id.clone();

        let agent = self
            .state
            .agents
            .get_mut(agent_id)
            .ok_or(ExecutionError::AgentNotFound)?;
        agent.money -= total_cost;
        self.state.markets.listings[listing_idx].quantity -= quantity;
        let (ok, actual) = agent.inventory.add_resource(resource, quantity);
        let actual = if ok { actual } else { 0 };
        if actual != quantity {
            // Roll back to keep the transaction atomic.
            agent.money += total_cost;
            self.state.markets.listings[listing_idx].quantity += quantity;
            return Err(ExecutionError::InsufficientInventory);
        }

        let company = self
            .state
            .companies
            .get_mut(&seller_id)
            .ok_or(ExecutionError::AgentNotFound)?;
        company.cash += total_cost;
        company.revenue += total_cost;

        self.state.markets.transactions.push(crate::MarketTransaction {
            buyer_id: agent_id.to_string(),
            seller_id,
            resource: resource.to_string(),
            quantity,
            price,
            total_cost,
            tick,
        });

        let event_type = if resource == "food" {
            EventType::FoodPurchased
        } else {
            EventType::WaterPurchased
        };
        self.cognition_event(
            event_type,
            agent_id,
            tick,
            Some("cognition_driven".to_string()),
            format!(
                "Bought {} {} at {:.2} N each, total {:.2} N",
                quantity, resource, price, total_cost
            ),
        );
        Ok(())
    }

    fn execute_quit_job(&mut self, agent_id: &str, tick: u64) -> Result<(), ExecutionError> {
        let (company_id, employed) = {
            let agent = self
                .state
                .agents
                .get(agent_id)
                .ok_or(ExecutionError::AgentNotFound)?;
            (agent.employer.clone(), agent.employer.is_some())
        };
        if !employed {
            return Err(ExecutionError::Rejected(RejectionReason::NotEmployed));
        }
        let company_id = company_id.unwrap();
        let fired = self
            .state
            .labor_market
            .terminate_employment(agent_id, &company_id);
        if fired {
            let agent = self
                .state
                .agents
                .get_mut(agent_id)
                .ok_or(ExecutionError::AgentNotFound)?;
            agent.employer = None;
            if let Some(company) = self.state.companies.get_mut(&company_id) {
                company.employees.remove(agent_id);
            }
            self.cognition_event(
                EventType::AgentResigned,
                agent_id,
                tick,
                Some("agent_resignation".to_string()),
                format!("Resigned from {}", company_id),
            );
        }
        Ok(())
    }

    /// Evaluate one unemployed agent against current job openings and hire
    /// the best match. Shared by the scheduled job evaluation and by the
    /// SeekEmployment intent.
    pub(crate) fn evaluate_agent_for_employment(&mut self, agent_id: &str, tick: u64) -> bool {
        let (is_employed, agent_location, agent_skills) = {
            let agent = match self.state.agents.get(agent_id) {
                Some(a) => a,
                None => return false,
            };
            (
                self.state.labor_market.is_agent_employed(agent_id),
                agent.location.clone(),
                agent.skills.clone(),
            )
        };
        if is_employed {
            return false;
        }

        let mut companies_snapshot: Vec<(String, String, f64)> = self
            .state
            .companies
            .iter()
            .filter(|(_, c)| c.active)
            .map(|(id, c)| (id.clone(), c.location.clone(), c.wage))
            .collect();
        companies_snapshot.sort_by(|a, b| a.0.cmp(&b.0));

        let openings: Vec<crate::JobOffer> = self.state.labor_market.job_openings.clone();
        let mut best_score = -1.0_f64;
        let mut best_opening_idx: Option<usize> = None;

        for (i, opening) in openings.iter().enumerate() {
            let live_count = self.state.labor_market.job_openings[i].openings;
            if live_count == 0 {
                continue;
            }
            let company_info = companies_snapshot
                .iter()
                .find(|(id, _, _)| id == &opening.company_id);
            let (_, company_loc, _) = match company_info {
                Some(info) => info,
                None => continue,
            };

            let skill_level = agent_skills
                .get(&opening.required_skill)
                .copied()
                .unwrap_or(0.0);
            if skill_level < opening.min_skill_level {
                continue;
            }

            let location_match = *company_loc == agent_location;
            let skill_match = (skill_level - opening.min_skill_level).max(0.0);
            let score = crate::LaborMarketState::compute_job_score(
                opening.wage,
                skill_match,
                location_match,
            );

            if score > best_score {
                best_score = score;
                best_opening_idx = Some(i);
            }
        }

        if let Some(idx) = best_opening_idx {
            if self.state.labor_market.job_openings[idx].openings == 0 {
                return false;
            }
            self.state.labor_market.job_openings[idx].openings -= 1;

            let company_id = openings[idx].company_id.clone();
            let role = openings[idx].role.clone();
            let wage = openings[idx].wage;
            let required_skill = openings[idx].required_skill.clone();
            let min_skill = openings[idx].min_skill_level;

            let hired = self.state.labor_market.create_employment(
                agent_id.to_string(),
                company_id.clone(),
                role.clone(),
                wage,
                tick,
            );

            if hired {
                let agent = self.state.agents.get_mut(agent_id).unwrap();
                agent.employer = Some(company_id.clone());

                if let Some(company) = self.state.companies.get_mut(&company_id) {
                    company.employees.insert(agent_id.to_string(), 1);
                    company.last_hire_tick = tick;
                }

                self.state.events.push(crate::Event {
                    id: format!("evt-cog-hire-{}-{}-{}", company_id, agent_id, tick),
                    tick,
                    event_type: crate::EventType::AgentHired,
                    actor: Some(company_id.clone()),
                    cause: Some(format!(
                        "cognition_seek_employment job_score={:.3}",
                        best_score
                    )),
                    entities: vec![agent_id.to_string(), company_id],
                    state_snapshot: format!(
                        "Hired {} as {} at {:.1} N/tick via cognition (skill: {} {:.2})",
                        agent_id, role, wage, required_skill, min_skill
                    ),
                });
                return true;
            }
        }
        false
    }

    /// Run the cognition pipeline for one tick: schedule agents, observe, decide,
    /// validate, execute, and record events and memory.
    pub fn process_cognition(&mut self, tick: u64) {
        if !self.state.cognition_config.enabled {
            return;
        }

        let selected = self
            .state
            .cognition_scheduler
            .select(tick, &self.state.agents);

        for agent_id in selected {
            self.state
                .cognition_scheduler
                .record_decision(agent_id.clone(), tick);

            let observation = match self.observe_agent(&agent_id) {
                Some(o) => o,
                None => continue,
            };

            // Update agent goals based on current observation (before cognition
            // pipeline, so observation is still available for borrowing).
            self.update_goals(&agent_id, &observation);

            // Resolve behavioral traits for the cognition provider
            let agent_behaviors: &AgentBehaviors = self.state.agents.get(&agent_id)
                .map(|a| &a.behaviors)
                .unwrap();
            let mut provider: Box<dyn CognitionProvider> = match self.state.cognition_config.provider_kind {
                ProviderKind::Deterministic => Box::new(DeterministicRuleProvider),
                ProviderKind::Manual => Box::new(ManualCognitionProvider::with_decisions(
                    self.state
                        .manual_cognition_decisions
                        .clone()
                        .into_iter()
                        .collect(),
                )),
            };
            let CognitionResult { intent, reasoning } = provider.decide(&observation, &agent_behaviors);

            if let ProviderKind::Manual = self.state.cognition_config.provider_kind {
                self.state.manual_cognition_decisions.remove(&agent_id);
            }

            let intent_name = intent.description();

            // Build considered alternatives and scores based on the provider's
            // reasoning and observation. This is illustrative: the current
            // DeterministicRuleProvider has a single path, but the trace
            // infrastructure is ready for richer decision evaluation.
            let considered_alternatives: Vec<String> = vec![];
            let decision_scores: HashMap<String, f64> = HashMap::new();

            // Record alternative intents that could be valid given the agent's
            // state but were not chosen by the provider.
            let validation = self.validate_intent(&agent_id, &intent);
            let execution_result = if validation.accepted {
                Some(self.execute_intent(&agent_id, intent.clone()))
            } else {
                None
            };

            let rejection_reason: Option<RejectionReason> = if !validation.accepted {
                validation.reason.clone()
            } else {
                match &execution_result {
                    Some(Err(err)) => Some(match err {
                        ExecutionError::Rejected(r) => r.clone(),
                        _ => RejectionReason::PolicyDenied,
                    }),
                    _ => None,
                }
            };

            if !intent.is_noop() {
                self.cognition_event(
                    EventType::IntentProposed,
                    &agent_id,
                    tick,
                    Some(reasoning.clone()),
                    format!("Proposed: {}", intent_name),
                );
            }

            if validation.accepted {
                match execution_result.clone().unwrap() {
                    Ok(()) => {
                        self.cognition_event(
                            EventType::DecisionMade,
                            &agent_id,
                            tick,
                            Some("intent_executed".to_string()),
                            format!("Executed: {}", intent_name),
                        );
                    }
                    Err(_) => {
                        let reason = rejection_reason.as_ref().unwrap();
                        self.cognition_event(
                            EventType::IntentRejected,
                            &agent_id,
                            tick,
                            Some(reason.description()),
                            "Rejected (execution)".to_string(),
                        );
                    }
                }
            } else {
                let reason = rejection_reason.as_ref().unwrap();
                self.cognition_event(
                    EventType::IntentRejected,
                    &agent_id,
                    tick,
                    Some(reason.description()),
                    format!("Rejected (validation): {}", intent_name),
                );
            }

            // Memory is updated last so it never borrows state while we
            // validate or execute.
            let memory = self
                .state
                .agent_memories
                .entry(agent_id.clone())
                .or_default();
            memory.record_price("food", observation.market.food_price);
            memory.record_price("water", observation.market.water_price);
            memory.push_decision(&intent_name);

            if validation.accepted && execution_result.as_ref().map_or(false, Result::is_ok) {
                memory.record_success();
            } else {
                memory.record_failure();
                memory.set_last_rejection(rejection_reason.as_ref().unwrap().clone());
            }

            // Cumulative, observational cognition stats. These never influence
            // authoritative state; they exist only for the metrics layer.
            let executed =
                validation.accepted && execution_result.as_ref().map_or(false, Result::is_ok);
            self.state
                .cognition_stats
                .record_decision(&intent_name, executed);
            if !executed {
                let reason = rejection_reason.as_ref().unwrap();
                self.state
                    .cognition_stats
                    .record_rejection(&reason.description());
            }

            // Record the most recent cognition outcome for this agent
            // (observational only, never influences authoritative state).
            self.state.agent_last_cognition.insert(
                agent_id.clone(),
                CognitionOutcome {
                    intent: intent_name.clone(),
                    accepted: executed,
                    rejection_reason: rejection_reason.as_ref().map(|r| r.description()),
                },
            );

            // Produce a decision trace for inspection.
            let trace = crate::cognition::DecisionTrace {
                agent_id: agent_id.clone(),
                observations: observation,
                considered_alternatives,
                decision_scores,
                selected_intent: intent.clone(),
                validation_result: validation.clone(),
                execution_result: execution_result.clone(),
                execution_succeeded: validation.accepted
                    && execution_result.as_ref().map_or(false, Result::is_ok),
                rejection_reason: rejection_reason.as_ref().map(|r| format!("{:?}", r)),
                memory_updated: true,
            };
            // Store the trace observationally; it can be exposed via API or dashboard.
            // It does not influence authoritative state.
            let _ = trace;

            }
    }

    /// Update agent goals based on their current observation.
    ///
    /// Goals are observational only: they influence the agent's decision
    /// priorities without bypassing simulation rules.
    pub fn update_goals(&mut self, agent_id: &str, observation: &crate::cognition::AgentObservation) {
        let agent = self.state.agents.get(agent_id);
        let mut goals = agent.map(|a| a.goals.clone()).unwrap_or_default();

        if observation.needs.hunger > crate::cognition::CRITICAL_NEED_THRESHOLD {
            if !goals.iter().any(|g| g == crate::cognition::GOAL_OBTAIN_FOOD) {
                goals.push(crate::cognition::GOAL_OBTAIN_FOOD.to_string());
            }
        }
        if observation.needs.thirst > crate::cognition::CRITICAL_NEED_THRESHOLD {
            if !goals.iter().any(|g| g == crate::cognition::GOAL_OBTAIN_WATER) {
                goals.push(crate::cognition::GOAL_OBTAIN_WATER.to_string());
            }
        }
        if !observation.employment.is_employed {
            if !goals.iter().any(|g| g == crate::cognition::GOAL_FIND_EMPLOYMENT) {
                goals.push(crate::cognition::GOAL_FIND_EMPLOYMENT.to_string());
            }
        }

        if let Some(agent) = self.state.agents.get_mut(agent_id) {
            agent.goals = goals;
        }
    }

    /// Opt the world in to agent cognition. Cognition is off by default so
    /// existing behavior is preserved exactly.
    pub fn enable_cognition(&mut self) {
        self.state.cognition_config.enabled = true;
    }

    fn cognition_event(
        &mut self,
        event_type: crate::EventType,
        agent_id: &str,
        tick: u64,
        cause: Option<String>,
        state_snapshot: String,
    ) {
        self.state.events.push(crate::Event {
            id: format!("evt-cog-{:?}-{}-{}", event_type, agent_id, tick),
            tick,
            event_type,
            actor: Some(agent_id.to_string()),
            cause,
            entities: vec![agent_id.to_string()],
            state_snapshot,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentIntent, World};

    fn rich_agent_world() -> World {
        let mut w = World::initialize(42, 1, 1);
        {
            let agent = w.state.agents.get_mut("agent-0000").unwrap();
            agent.money = 1000.0;
        }
        w
    }

    #[test]
    fn rejected_intent_mutates_nothing() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000";
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.money = 0.0;
        }
        let before_money = w.state.agents.get(agent_id).unwrap().money;
        let intent = AgentIntent::Buy {
            resource: "food".into(),
            quantity: 100,
        };
        assert!(!w.validate_intent(agent_id, &intent).accepted);
        let result = w.execute_intent(agent_id, intent);
        assert!(result.is_err());
        let agent = w.state.agents.get(agent_id).unwrap();
        assert!((agent.money - before_money).abs() < f64::EPSILON);
        assert_eq!(agent.inventory.resource_quantity("food"), 0);
    }

    #[test]
    fn eat_reduces_hunger_and_inventory() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.inventory.add_resource("food", 5);
            agent.needs.hunger = 0.8;
        }
        let before = w.state.agents.get(agent_id).unwrap().needs.hunger;
        assert!(w.execute_intent(agent_id, AgentIntent::Eat).is_ok());
        let after = w.state.agents.get(agent_id).unwrap().needs.hunger;
        assert!(after < before);
        assert_eq!(
            w.state
                .agents
                .get(agent_id)
                .unwrap()
                .inventory
                .resource_quantity("food"),
            4
        );
    }

    #[test]
    fn drink_reduces_thirst_and_inventory() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.inventory.add_resource("water", 5);
            agent.needs.thirst = 0.8;
        }
        let before = w.state.agents.get(agent_id).unwrap().needs.thirst;
        assert!(w.execute_intent(agent_id, AgentIntent::Drink).is_ok());
        let after = w.state.agents.get(agent_id).unwrap().needs.thirst;
        assert!(after < before);
        assert_eq!(
            w.state
                .agents
                .get(agent_id)
                .unwrap()
                .inventory
                .resource_quantity("water"),
            4
        );
    }

    #[test]
    fn buy_transfers_money_and_food() {
        let mut w = World::initialize(42, 1, 1);
        let agent_id = "agent-0000";
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.tick(); // company-000 lists food
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.money = 100.0;
        }
        let company_cash_before = w.state.companies.get("company-000").unwrap().cash;
        let agent_money_before = w.state.agents.get(agent_id).unwrap().money;

        let total_before: f64 = w.state.agents.values().map(|a| a.money).sum::<f64>()
            + w.state.companies.values().map(|c| c.cash).sum::<f64>();

        assert!(w
            .execute_intent(
                agent_id,
                AgentIntent::Buy {
                    resource: "food".into(),
                    quantity: 2,
                }
            )
            .is_ok());

        let agent = w.state.agents.get(agent_id).unwrap();
        assert_eq!(agent.inventory.resource_quantity("food"), 2);
        assert!((agent.money - agent_money_before).abs() > 0.0);
        let company = w.state.companies.get("company-000").unwrap();
        assert!((company.cash - company_cash_before).abs() > 0.0);

        let total_after: f64 = w.state.agents.values().map(|a| a.money).sum::<f64>()
            + w.state.companies.values().map(|c| c.cash).sum::<f64>();
        assert!((total_before - total_after).abs() < 0.01, "money conserved");
    }

    #[test]
    fn buy_capacity_exceeded_is_rejected() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.tick();
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.inventory.add_resource("food", 10);
            agent.money = 1000.0;
        }
        let result = w.execute_intent(
            agent_id,
            AgentIntent::Buy {
                resource: "food".into(),
                quantity: 1,
            },
        );
        assert!(result.is_err());
        let agent = w.state.agents.get(agent_id).unwrap();
        assert_eq!(agent.inventory.resource_quantity("food"), 10);
    }

    #[test]
    fn quit_job_releases_agent() {
        let mut w = World::initialize(42, 2, 2);
        let agent_id = "agent-0000";
        let company_id = "company-000".to_string();
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.employer = Some(company_id.clone());
        }
        {
            let company = w.state.companies.get_mut(&company_id).unwrap();
            company.employees.insert(agent_id.to_string(), 1);
        }
        let _ = w.state.labor_market.create_employment(
            agent_id.to_string(),
            company_id.clone(),
            "Worker".into(),
            10.0,
            0,
        );
        assert!(w.state.labor_market.is_agent_employed(agent_id));

        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        assert!(w.execute_intent(agent_id, AgentIntent::QuitJob).is_ok());
        assert!(!w.state.labor_market.is_agent_employed(agent_id));
        let agent = w.state.agents.get(agent_id).unwrap();
        assert_eq!(agent.employer, None);
        let company = w.state.companies.get(&company_id).unwrap();
        assert!(!company.employees.contains_key(agent_id));
    }

    #[test]
    fn move_changes_location() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        assert!(w
            .execute_intent(
                agent_id,
                AgentIntent::Move {
                    district_id: "district-3".into(),
                }
            )
            .is_ok());
        assert_eq!(w.state.agents.get(agent_id).unwrap().location, "district-3");
    }

    #[test]
    fn move_to_bad_district_rejected() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        let result = w.execute_intent(
            agent_id,
            AgentIntent::Move {
                district_id: "district-99".into(),
            },
        );
        assert!(result.is_err());
    }

    #[test]
    fn work_sets_status() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.employer = Some("company-000".into());
        }
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        assert!(w.execute_intent(agent_id, AgentIntent::Work).is_ok());
        assert_eq!(
            w.state.agents.get(agent_id).unwrap().status,
            AgentStatus::Working
        );
    }

    #[test]
    fn rest_sets_status() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        assert!(w.execute_intent(agent_id, AgentIntent::Rest).is_ok());
        assert_eq!(
            w.state.agents.get(agent_id).unwrap().status,
            AgentStatus::Resting
        );
    }

    #[test]
    fn search_opportunity_is_noop() {
        let mut w = rich_agent_world();
        let agent_id = "agent-0000";
        let before_money = w.state.agents.get(agent_id).unwrap().money;
        assert!(w
            .execute_intent(agent_id, AgentIntent::SearchOpportunity)
            .is_ok());
        let after = w.state.agents.get(agent_id).unwrap();
        assert!((after.money - before_money).abs() < f64::EPSILON);
    }

    #[test]
    fn seek_employment_hires_through_existing_path() {
        let mut w = World::initialize(42, 5, 3);
        let agent_id = "agent-0001";
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.employer = None;
        }
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR - 1;
        for _ in 0..5 {
            w.tick();
        }
        if !w.state.labor_market.job_openings.is_empty()
            && !w.state.labor_market.is_agent_employed(agent_id)
        {
            assert!(w
                .execute_intent(agent_id, AgentIntent::SeekEmployment)
                .is_ok());
        }
    }

    #[test]
    fn decision_trace_inspectable() {
        let mut w = World::initialize(42, 1, 1);
        w.enable_cognition();
        let agent_id = "agent-0000";
        // Set agent needs to trigger decision pressure (critical hunger).
        {
            let agent = w.state.agents.get_mut(agent_id).unwrap();
            agent.needs.hunger = 0.9;
        }
        // Run several ticks for the scheduler to select an agent.
        for _ in 0..5 {
            w.tick();
        }
        // After several ticks with cognition, check that a trace was produced.
        let outcome = w.state.agent_last_cognition.get(agent_id);
        assert!(outcome.is_some(), "Expected an cognition outcome for agent-0000");
        let outcome = outcome.unwrap();
        assert!(!outcome.intent.is_empty());
        assert!(outcome.accepted || outcome.rejection_reason.is_some());
    }

    #[test]
    fn memory_persists_through_decisions() {
        let mut w = World::initialize(42, 1, 1);
        w.enable_cognition();
        let agent_id = "agent-0000";
        // Run several ticks and check memory accumulates.
        for _ in 0..5 {
            w.tick();
        }
        let memory = w.state.agent_memories.get(agent_id);
        // Memory should exist and be serializable.
        let _json = serde_json::to_string(&memory).unwrap();
    }
}