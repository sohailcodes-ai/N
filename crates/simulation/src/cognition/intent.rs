use serde::{Deserialize, Serialize};

/// A typed, explicit intent proposed by an agent's cognition provider.
///
/// Intents are proposals only: the simulation validates and executes them.
/// Agents never mutate authoritative state directly.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgentIntent {
    /// Do nothing strenuous this tick (recover fatigue slowly).
    Rest,
    /// Consume one unit of food from inventory.
    Eat,
    /// Consume one unit of water from inventory.
    Drink,
    /// Mark the agent as working this tick (employment + work hours required).
    Work,
    /// Purchase `quantity` of `resource` from the market.
    Buy { resource: String, quantity: u32 },
    /// Apply for the best available job opening.
    SeekEmployment,
    /// Resign from current employment.
    QuitJob,
    /// Relocate to another district.
    Move { district_id: String },
    /// Deliberately spend nothing this tick.
    SaveMoney,
    /// Gather information; no state-changing action.
    SearchOpportunity,
}

impl AgentIntent {
    pub fn description(&self) -> String {
        match self {
            AgentIntent::Rest => "rest".to_string(),
            AgentIntent::Eat => "eat".to_string(),
            AgentIntent::Drink => "drink".to_string(),
            AgentIntent::Work => "work".to_string(),
            AgentIntent::Buy { resource, quantity } => {
                format!("buy {} x{}", resource, quantity)
            }
            AgentIntent::SeekEmployment => "seek_employment".to_string(),
            AgentIntent::QuitJob => "quit_job".to_string(),
            AgentIntent::Move { district_id } => format!("move to {}", district_id),
            AgentIntent::SaveMoney => "save_money".to_string(),
            AgentIntent::SearchOpportunity => "search_opportunity".to_string(),
        }
    }

    /// Whether the intent changes authoritative state when executed.
    /// SearchOpportunity is purely informational.
    pub fn is_noop(&self) -> bool {
        matches!(self, AgentIntent::SearchOpportunity)
    }
}

/// The result of a cognition provider's decision.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CognitionResult {
    pub intent: AgentIntent,
    pub reasoning: String,
}

/// Structured reason why an intent was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RejectionReason {
    AgentNotFound,
    InsufficientFunds,
    MissingResource,
    UnavailableResource,
    InvalidLocation,
    NotEmployed,
    NoAvailableJob,
    AlreadySatisfied,
    CapacityExceeded,
    PolicyDenied,
    UnknownIntent,
}

impl RejectionReason {
    pub fn description(&self) -> String {
        match self {
            RejectionReason::AgentNotFound => "agent does not exist".to_string(),
            RejectionReason::InsufficientFunds => "insufficient funds".to_string(),
            RejectionReason::MissingResource => "agent lacks the required resource".to_string(),
            RejectionReason::UnavailableResource => {
                "resource is unavailable on the market".to_string()
            }
            RejectionReason::InvalidLocation => "invalid location".to_string(),
            RejectionReason::NotEmployed => "agent is not employed".to_string(),
            RejectionReason::NoAvailableJob => "no job openings available".to_string(),
            RejectionReason::AlreadySatisfied => "goal is already satisfied".to_string(),
            RejectionReason::CapacityExceeded => "inventory capacity would be exceeded".to_string(),
            RejectionReason::PolicyDenied => "denied by simulation policy".to_string(),
            RejectionReason::UnknownIntent => "unknown intent".to_string(),
        }
    }
}

/// Result of intent validation against authoritative state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationResult {
    pub accepted: bool,
    pub reason: Option<RejectionReason>,
}

impl ValidationResult {
    pub fn accepted() -> Self {
        Self {
            accepted: true,
            reason: None,
        }
    }

    pub fn rejected(reason: RejectionReason) -> Self {
        Self {
            accepted: false,
            reason: Some(reason),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intent_descriptions() {
        assert_eq!(AgentIntent::Rest.description(), "rest");
        assert_eq!(AgentIntent::Eat.description(), "eat");
        assert_eq!(
            AgentIntent::Buy {
                resource: "food".into(),
                quantity: 3
            }
            .description(),
            "buy food x3"
        );
        assert_eq!(
            AgentIntent::Move {
                district_id: "district-2".into()
            }
            .description(),
            "move to district-2"
        );
    }

    #[test]
    fn validation_result_helpers() {
        assert!(ValidationResult::accepted().accepted);
        assert!(ValidationResult::accepted().reason.is_none());
        let r = ValidationResult::rejected(RejectionReason::InsufficientFunds);
        assert!(!r.accepted);
        assert_eq!(r.reason, Some(RejectionReason::InsufficientFunds));
    }

    #[test]
    fn intent_serialization_roundtrip() {
        let intent = AgentIntent::Buy {
            resource: "water".into(),
            quantity: 2,
        };
        let json = serde_json::to_string(&intent).unwrap();
        let back: AgentIntent = serde_json::from_str(&json).unwrap();
        assert_eq!(intent, back);
    }
}
