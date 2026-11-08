use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A single observation of one agent at a tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentTrajectoryPoint {
    pub tick: u64,
    pub money: f64,
    pub food: u32,
    pub water: u32,
    pub hunger: f64,
    pub thirst: f64,
    pub fatigue: f64,
    pub employer: Option<String>,
    pub district: String,
    pub intent: Option<String>,
    pub rejected: bool,
    pub rejection_reason: Option<String>,
}

/// Bounded per-agent trajectory history.
///
/// History is capped per agent so memory growth is O(1) per tracked agent.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentTrajectory {
    pub agent_id: String,
    pub points: Vec<AgentTrajectoryPoint>,
    pub max_points: usize,
}

impl AgentTrajectory {
    pub fn new(agent_id: String, max_points: usize) -> Self {
        Self {
            agent_id,
            points: Vec::new(),
            max_points,
        }
    }

    pub fn push(&mut self, point: AgentTrajectoryPoint) {
        if self.points.len() >= self.max_points {
            self.points.remove(0);
        }
        self.points.push(point);
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn first(&self) -> Option<&AgentTrajectoryPoint> {
        self.points.first()
    }

    pub fn last(&self) -> Option<&AgentTrajectoryPoint> {
        self.points.last()
    }
}

/// Tracks trajectories for a bounded set of agents.
///
/// Only tracked agents are recorded; all others are ignored. Memory is
/// bounded by `tracked_agents.len() * max_points`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrajectoryTracker {
    pub tracked: HashMap<String, AgentTrajectory>,
    pub max_points: usize,
    pub record_interval: u64, // record every N ticks
}

impl TrajectoryTracker {
    pub fn new(tracked_agent_ids: Vec<String>, max_points: usize, record_interval: u64) -> Self {
        let tracked = tracked_agent_ids
            .into_iter()
            .map(|id| (id.clone(), AgentTrajectory::new(id, max_points)))
            .collect();
        Self {
            tracked,
            max_points,
            record_interval,
        }
    }

    pub fn should_record(&self, tick: u64) -> bool {
        tick > 0 && tick % self.record_interval == 0
    }

    /// Record a point for each tracked agent at the current tick. No-ops for
    /// untracked agents.
    pub fn record(&mut self, tick: u64, world: &crate::World) {
        if !self.should_record(tick) {
            return;
        }
        for agent in world.state.agents.values() {
            if let Some(traj) = self.tracked.get_mut(&agent.id) {
                let outcome = world.state.agent_last_cognition.get(&agent.id);
                traj.push(AgentTrajectoryPoint {
                    tick,
                    money: agent.money,
                    food: agent.inventory.resource_quantity("food"),
                    water: agent.inventory.resource_quantity("water"),
                    hunger: agent.needs.hunger,
                    thirst: agent.needs.thirst,
                    fatigue: agent.needs.fatigue,
                    employer: agent.employer.clone(),
                    district: agent.location.clone(),
                    intent: outcome.map(|o| o.intent.clone()),
                    rejected: outcome.map_or(false, |o| !o.accepted),
                    rejection_reason: outcome.and_then(|o| o.rejection_reason.clone()),
                });
            }
        }
    }

    pub fn tracked_count(&self) -> usize {
        self.tracked.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    #[test]
    fn records_only_tracked_agents() {
        let mut w = World::initialize(42, 3, 1);
        let mut tracker = TrajectoryTracker::new(vec!["agent-0000".to_string()], 100, 1);
        w.tick();
        tracker.record(1, &w);
        assert_eq!(tracker.tracked_count(), 1);
        let traj = tracker.tracked.get("agent-0000").unwrap();
        assert_eq!(traj.len(), 1);
        // agent-0001 is not tracked
        assert!(!tracker.tracked.contains_key("agent-0001"));
    }

    #[test]
    fn trajectory_is_bounded() {
        let mut w = World::initialize(42, 1, 0);
        let mut tracker = TrajectoryTracker::new(vec!["agent-0000".to_string()], 3, 1);
        for tick in 1..=6 {
            w.tick();
            tracker.record(tick, &w);
        }
        let traj = tracker.tracked.get("agent-0000").unwrap();
        assert_eq!(traj.len(), 3);
        assert_eq!(traj.first().unwrap().tick, 4);
        assert_eq!(traj.last().unwrap().tick, 6);
    }

    #[test]
    fn record_interval_respected() {
        let mut w = World::initialize(42, 1, 0);
        let mut tracker = TrajectoryTracker::new(vec!["agent-0000".to_string()], 100, 5);
        for tick in 1..=12 {
            w.tick();
            tracker.record(tick, &w);
        }
        let ticks: Vec<u64> = tracker
            .tracked
            .values()
            .flat_map(|t| t.points.iter().map(|p| p.tick))
            .collect();
        assert_eq!(ticks, vec![5, 10]);
    }
}
