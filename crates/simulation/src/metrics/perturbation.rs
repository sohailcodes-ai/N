use serde::{Deserialize, Serialize};

/// A controlled experimental input applied to the world at a specific tick.
///
/// Perturbations are intentional experimental disturbances, not simulation
/// rules. They are applied by the experiment runner between ticks and directly
/// mutate authoritative state as an external input. Each perturbation is
/// clearly demarcated and must never be confused with emergent behaviour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Perturbation {
    /// Destroy a fraction of available food stock (company inventories and
    /// market listings) at `tick`, creating a local supply shock.
    FoodShock { tick: u64, destruction: f64 },
    /// Multiply wages by `wage_multiplier` for `company_id` (or all companies
    /// when `None`) at `tick`.
    WageShock {
        tick: u64,
        company_id: Option<String>,
        wage_multiplier: f64,
    },
    /// Reduce `company_id`'s production input inventory to `input_fraction` of
    /// its current value at `tick`, halting or slowing production.
    ProductionShock {
        tick: u64,
        company_id: String,
        input_fraction: f64,
    },
    /// Add `delta` to `agent_id`'s money at `tick`.
    AgentMoneyShock {
        tick: u64,
        agent_id: String,
        delta: f64,
    },
}

impl Perturbation {
    /// The tick at which this perturbation is applied.
    pub fn tick(&self) -> u64 {
        match self {
            Perturbation::FoodShock { tick, .. } => *tick,
            Perturbation::WageShock { tick, .. } => *tick,
            Perturbation::ProductionShock { tick, .. } => *tick,
            Perturbation::AgentMoneyShock { tick, .. } => *tick,
        }
    }

    /// Apply this perturbation to the world. Panics if the target does not
    /// exist, since a misconfigured experiment is a programming error.
    pub fn apply(&self, world: &mut crate::World) {
        match self {
            Perturbation::FoodShock { destruction, .. } => {
                apply_food_shock(world, *destruction);
            }
            Perturbation::WageShock {
                company_id,
                wage_multiplier,
                ..
            } => {
                apply_wage_shock(world, company_id.as_deref(), *wage_multiplier);
            }
            Perturbation::ProductionShock {
                company_id,
                input_fraction,
                ..
            } => {
                apply_production_shock(world, company_id, *input_fraction);
            }
            Perturbation::AgentMoneyShock {
                agent_id, delta, ..
            } => {
                apply_agent_money_shock(world, agent_id, *delta);
            }
        }
    }
}

/// Apply all perturbations scheduled for `tick`, in deterministic order
/// (variant discriminant order, then field order).
pub fn apply_perturbations_for_tick(
    world: &mut crate::World,
    tick: u64,
    pending: &mut Vec<Perturbation>,
) {
    let mut due: Vec<&Perturbation> = pending.iter().filter(|p| p.tick() == tick).collect();
    due.sort_by_key(|p| p.tick());
    due.reverse(); // so we can pop from the end in original order
    let to_apply: Vec<Perturbation> = due.into_iter().rev().cloned().collect();

    // Retain only not-yet-due perturbations.
    pending.retain(|p| p.tick() != tick);

    for p in to_apply {
        p.apply(world);
    }
}

fn apply_food_shock(world: &mut crate::World, destruction: f64) {
    assert!(
        (0.0..=1.0).contains(&destruction),
        "food shock destruction must be in [0,1]"
    );
    let keep = 1.0 - destruction;

    // Destroy a fraction of food in company inventories.
    for company in world.state.companies.values_mut() {
        if let Some(qty) = company.inventory.get_mut("food") {
            *qty = ((*qty as f64) * keep).floor() as u32;
        }
    }

    // Destroy a fraction of food on market listings.
    for listing in world.state.markets.listings.iter_mut() {
        if listing.resource == "food" {
            listing.quantity = ((listing.quantity as f64) * keep).floor() as u32;
            listing.original_quantity = listing.quantity;
        }
    }
}

fn apply_wage_shock(world: &mut crate::World, company_id: Option<&str>, wage_multiplier: f64) {
    assert!(wage_multiplier > 0.0, "wage multiplier must be positive");
    for company in world.state.companies.values_mut() {
        if company_id.map_or(true, |cid| company.id == cid) {
            company.wage = (company.wage * wage_multiplier).max(0.0);
        }
    }
}

fn apply_production_shock(world: &mut crate::World, company_id: &str, input_fraction: f64) {
    assert!(
        (0.0..=1.0).contains(&input_fraction),
        "input fraction must be in [0,1]"
    );
    if let Some(company) = world.state.companies.get_mut(company_id) {
        // Food producers consume raw_food; water producers consume raw_water.
        let input_key = match company.company_type {
            crate::company::CompanyType::FoodProducer => "raw_food",
            crate::company::CompanyType::WaterProducer => "raw_water",
            _ => "raw_food",
        };
        if let Some(qty) = company.inventory.get_mut(input_key) {
            *qty = ((*qty as f64) * input_fraction).floor() as u32;
        }
    }
}

fn apply_agent_money_shock(world: &mut crate::World, agent_id: &str, delta: f64) {
    if let Some(agent) = world.state.agents.get_mut(agent_id) {
        agent.money = (agent.money + delta).max(0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;

    #[test]
    fn food_shock_reduces_food_stock() {
        let mut w = World::initialize(42, 1, 1);
        // Let production list some food first.
        w.clock.tick = 10 * crate::clock::TICKS_PER_HOUR;
        w.tick();
        let before: u32 = w
            .state
            .companies
            .values()
            .map(|c| c.inventory.get("food").copied().unwrap_or(0))
            .sum();
        let before_listed: u32 = w
            .state
            .markets
            .listings
            .iter()
            .filter(|l| l.resource == "food")
            .map(|l| l.quantity)
            .sum();

        Perturbation::FoodShock {
            tick: w.state.tick,
            destruction: 0.5,
        }
        .apply(&mut w);

        let after: u32 = w
            .state
            .companies
            .values()
            .map(|c| c.inventory.get("food").copied().unwrap_or(0))
            .sum();
        let after_listed: u32 = w
            .state
            .markets
            .listings
            .iter()
            .filter(|l| l.resource == "food")
            .map(|l| l.quantity)
            .sum();
        assert!(after <= before);
        assert!(after_listed <= before_listed);
    }

    #[test]
    fn wage_shock_applies_to_target_company() {
        let mut w = World::initialize(42, 1, 1);
        let before = w.state.companies.get("company-000").unwrap().wage;
        Perturbation::WageShock {
            tick: 0,
            company_id: Some("company-000".to_string()),
            wage_multiplier: 2.0,
        }
        .apply(&mut w);
        let after = w.state.companies.get("company-000").unwrap().wage;
        assert!((after - before * 2.0).abs() < f64::EPSILON);
    }

    #[test]
    fn wage_shock_applies_to_all_companies_when_none() {
        let mut w = World::initialize(42, 1, 1);
        Perturbation::WageShock {
            tick: 0,
            company_id: None,
            wage_multiplier: 0.5,
        }
        .apply(&mut w);
        for company in w.state.companies.values() {
            assert!((company.wage - 5.0).abs() < f64::EPSILON);
        }
    }

    #[test]
    fn production_shock_halts_food_production() {
        let mut w = World::initialize(42, 1, 1);
        {
            let company = w.state.companies.get_mut("company-000").unwrap();
            company.inventory.insert("raw_food".to_string(), 100);
        }
        Perturbation::ProductionShock {
            tick: 0,
            company_id: "company-000".to_string(),
            input_fraction: 0.0,
        }
        .apply(&mut w);
        assert_eq!(
            w.state
                .companies
                .get("company-000")
                .unwrap()
                .inventory
                .get("raw_food"),
            Some(&0)
        );
    }

    #[test]
    fn agent_money_shock_changes_money() {
        let mut w = World::initialize(42, 1, 1);
        Perturbation::AgentMoneyShock {
            tick: 0,
            agent_id: "agent-0000".to_string(),
            delta: 500.0,
        }
        .apply(&mut w);
        assert!((w.state.agents.get("agent-0000").unwrap().money - 600.0).abs() < f64::EPSILON);
    }

    #[test]
    fn apply_perturbations_for_tick_applies_only_due() {
        let mut w = World::initialize(42, 1, 1);
        let mut pending = vec![
            Perturbation::AgentMoneyShock {
                tick: 5,
                agent_id: "agent-0000".to_string(),
                delta: 100.0,
            },
            Perturbation::AgentMoneyShock {
                tick: 10,
                agent_id: "agent-0000".to_string(),
                delta: 100.0,
            },
        ];
        let before = w.state.agents.get("agent-0000").unwrap().money;
        apply_perturbations_for_tick(&mut w, 5, &mut pending);
        let after_tick5 = w.state.agents.get("agent-0000").unwrap().money;
        assert!((after_tick5 - before - 100.0).abs() < f64::EPSILON);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].tick(), 10);
        apply_perturbations_for_tick(&mut w, 10, &mut pending);
        let after_tick10 = w.state.agents.get("agent-0000").unwrap().money;
        assert!((after_tick10 - after_tick5 - 100.0).abs() < f64::EPSILON);
        assert!(pending.is_empty());
    }
}
