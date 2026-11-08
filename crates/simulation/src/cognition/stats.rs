use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Cumulative, observational counters for cognition decisions.
///
/// These counters are incremented by the simulation during
/// [`crate::World::process_cognition`] and never influence authoritative
/// state. They exist solely so the metrics layer can observe cognition
/// behaviour without parsing event strings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CognitionStats {
    pub decisions_attempted: u64,
    pub decisions_accepted: u64,
    pub decisions_rejected: u64,
    pub decisions_by_intent: HashMap<String, u64>,
    pub rejections_by_reason: HashMap<String, u64>,
}

impl CognitionStats {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_decision(&mut self, intent_name: &str, accepted: bool) {
        self.decisions_attempted += 1;
        if accepted {
            self.decisions_accepted += 1;
            *self
                .decisions_by_intent
                .entry(intent_name.to_string())
                .or_insert(0) += 1;
        } else {
            self.decisions_rejected += 1;
        }
    }

    pub fn record_rejection(&mut self, reason: &str) {
        *self
            .rejections_by_reason
            .entry(reason.to_string())
            .or_insert(0) += 1;
    }
}

/// The outcome of the most recent cognition decision for one agent.
///
/// Observational only: records what was proposed and whether it was accepted,
/// without influencing authoritative state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CognitionOutcome {
    pub intent: String,
    pub accepted: bool,
    pub rejection_reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_decision_tracks_counts() {
        let mut s = CognitionStats::new();
        s.record_decision("buy", true);
        s.record_decision("buy", true);
        s.record_decision("work", false);
        assert_eq!(s.decisions_attempted, 3);
        assert_eq!(s.decisions_accepted, 2);
        assert_eq!(s.decisions_rejected, 1);
        assert_eq!(s.decisions_by_intent.get("buy"), Some(&2));
    }

    #[test]
    fn record_rejection_tracks_counts() {
        let mut s = CognitionStats::new();
        s.record_rejection("insufficient funds");
        s.record_rejection("insufficient funds");
        s.record_rejection("no available job");
        assert_eq!(s.rejections_by_reason.get("insufficient funds"), Some(&2));
        assert_eq!(s.rejections_by_reason.get("no available job"), Some(&1));
    }
}
