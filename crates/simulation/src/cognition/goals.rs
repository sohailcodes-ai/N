/// Lightweight goal representation reused from `AgentState.goals`.
///
/// Goals influence cognition but can never bypass simulation rules. They are
/// plain strings kept for compatibility with the existing agent model; no
/// planner or planner graph is involved.
pub const GOAL_OBTAIN_FOOD: &str = "obtain_food";
pub const GOAL_OBTAIN_WATER: &str = "obtain_water";
pub const GOAL_FIND_EMPLOYMENT: &str = "find_employment";
pub const GOAL_SAVE_MONEY: &str = "save_money";

/// Ensure a goal is present on the agent's goal list. Returns true if the
/// list changed.
pub fn ensure_goal(goals: &mut Vec<String>, goal: &str) -> bool {
    if goals.iter().any(|g| g == goal) {
        return false;
    }
    goals.push(goal.to_string());
    true
}

/// Remove a goal from the agent's goal list. Returns true if the list
/// changed.
pub fn remove_goal(goals: &mut Vec<String>, goal: &str) -> bool {
    if let Some(pos) = goals.iter().position(|g| g == goal) {
        goals.remove(pos);
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_goal_adds_when_absent() {
        let mut goals = vec!["survive".to_string()];
        assert!(ensure_goal(&mut goals, GOAL_FIND_EMPLOYMENT));
        assert!(goals.contains(&GOAL_FIND_EMPLOYMENT.to_string()));
        assert!(!ensure_goal(&mut goals, GOAL_FIND_EMPLOYMENT));
    }

    #[test]
    fn remove_goal_removes_when_present() {
        let mut goals = vec!["survive".to_string(), GOAL_OBTAIN_FOOD.to_string()];
        assert!(remove_goal(&mut goals, GOAL_OBTAIN_FOOD));
        assert!(!goals.iter().any(|g| g == GOAL_OBTAIN_FOOD));
        assert!(!remove_goal(&mut goals, GOAL_OBTAIN_FOOD));
    }
}
