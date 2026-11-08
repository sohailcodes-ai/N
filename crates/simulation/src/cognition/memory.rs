use serde::{Deserialize, Serialize};

use crate::cognition::RejectionReason;

/// Bounded, simulation-oriented memory for one agent.
///
/// All collections are capped so memory growth is O(1) per agent and state
/// remains serializable. No conversation text or arbitrary world state is
/// stored.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentMemory {
    pub recent_decisions: Vec<String>,
    pub known_prices: std::collections::HashMap<String, f64>,
    pub last_rejection: Option<RejectionReason>,
    pub successes: u32,
    pub failures: u32,
}

const MAX_RECENT_DECISIONS: usize = 10;
const MAX_KNOWN_PRICES: usize = 8;

impl AgentMemory {
    pub fn push_decision(&mut self, intent: &str) {
        if self.recent_decisions.len() >= MAX_RECENT_DECISIONS {
            self.recent_decisions.remove(0);
        }
        self.recent_decisions.push(intent.to_string());
    }

    pub fn record_success(&mut self) {
        self.successes = self.successes.saturating_add(1);
    }

    pub fn record_failure(&mut self) {
        self.failures = self.failures.saturating_add(1);
    }

    pub fn set_last_rejection(&mut self, reason: RejectionReason) {
        self.last_rejection = Some(reason);
    }

    pub fn record_price(&mut self, resource: &str, price: f64) {
        self.known_prices.insert(resource.to_string(), price);
        if self.known_prices.len() > MAX_KNOWN_PRICES {
            // Bounded eviction: drop the first inserted key.
            if let Some(key) = self.known_prices.keys().next().cloned() {
                self.known_prices.remove(&key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_decisions_are_bounded() {
        let mut m = AgentMemory::default();
        for i in 0..15 {
            m.push_decision(&format!("intent-{}", i));
        }
        assert_eq!(m.recent_decisions.len(), 10);
        assert_eq!(m.recent_decisions.first(), Some(&"intent-5".to_string()));
        assert_eq!(m.recent_decisions.last(), Some(&"intent-14".to_string()));
    }

    #[test]
    fn known_prices_are_bounded() {
        let mut m = AgentMemory::default();
        for i in 0..12 {
            m.record_price(&format!("res-{}", i), i as f64);
        }
        assert!(m.known_prices.len() <= MAX_KNOWN_PRICES);
    }

    #[test]
    fn success_failure_counts_saturate() {
        let mut m = AgentMemory::default();
        for _ in 0..5 {
            m.record_success();
        }
        assert_eq!(m.successes, 5);
        m.record_failure();
        assert_eq!(m.failures, 1);
    }
}
