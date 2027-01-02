// What is worth it, and what gives what.
import "ai/default/means" as means;

// Never, in turns: further than it looks.
fn endless() {
    1000
}

// The turns until a settlement can be raised to its next level: until enough people live there, as fast
// as they come now, or until its nation can pay for it, whichever is later - `cost` paid for on the way,
// and `current` turned into `next`.
fn turns_to_raise(view, settlement, upkeep, cost, current, next) {
    let goal = settlement.next_level;
    let turns = 0;
    let people = settlement.people;
    while people < goal.people && turns < endless() {
        people += people * settlement.change / settlement.people;
        // a hundred turns ahead is as good as never, and so is a settlement that does not grow
        turns = if settlement.change <= 0 || turns == 100 { endless() } else { turns + 1 };
    }
    for resource in goal.cost.keys() {
        let missing = goal.cost[resource] + means::amount(cost, resource)
            + means::reserve_turns() * means::amount(upkeep, resource) - means::held(view, resource);
        let income = means::amount(view.income, resource)
            + means::amount(next.production, resource) - means::amount(current.production, resource)
            - means::amount(next.maintenance, resource) + means::amount(current.maintenance, resource);
        if missing > 0 {
            let wait = if income <= 0 { endless() } else { (missing + income - 1) / income };
            if wait > turns {
                turns = wait;
            }
        }
    }
    turns
}

// The turns until its settlements are raised to their next levels, one after the other, with a building's
// `level` paid for and built.
fn turns_with(view, upkeep, level) {
    let turns = 0;
    for settlement in view.settlements {
        if settlement.next_level != () && settlement.works == () && settlement.people > 0 {
            turns += turns_to_raise(view, settlement, upkeep, level.cost, means::unbuilt(), level);
        }
    }
    turns
}

// Whether taking a building from `current` to `next` keeps no settlement waiting longer for its next
// level: what it costs is no longer there for that, what it makes is.
fn is_worth_it(view, upkeep, current, next) {
    delays_by_at_most(view, upkeep, current, next, 0)
}

// Whether an industry is worth taking from `current` to `next`: likewise, but for what a laboratory may delay.
fn is_industry_worth_it(view, upkeep, template, current, next) {
    let turns = if is_laboratory(template) { means::laboratory_delay() } else { 0 };
    delays_by_at_most(view, upkeep, current, next, turns)
}

// Whether no settlement waits more than `turns` longer for its next level, for the same.
fn delays_by_at_most(view, upkeep, current, next, turns) {
    for settlement in view.settlements {
        if settlement.next_level == () || settlement.works != () || settlement.people == 0 {
            continue;
        }
        let before = turns_to_raise(view, settlement, upkeep, #{}, current, current);
        if turns_to_raise(view, settlement, upkeep, next.cost, current, next) > before + turns {
            return false;
        }
    }
    true
}

// Whether a settlement would be raised to its next level sooner without what a building's `level` makes
// and uses.
fn is_better_without(view, upkeep, level) {
    for settlement in view.settlements {
        if settlement.next_level == () || settlement.works != () || settlement.people == 0 {
            continue;
        }
        let as_it_is = turns_to_raise(view, settlement, upkeep, #{}, level, level);
        if turns_to_raise(view, settlement, upkeep, #{}, level, means::unbuilt()) < as_it_is {
            return true;
        }
    }
    false
}

// A level that is paid for already.
fn free_of_charge(level) {
    #{ cost: #{}, maintenance: level.maintenance, production: level.production }
}

// What a level of a building on `tile` gives of a resource, or of "housing". A deposit that springs
// back yields no more than it does, whatever is built on it.
fn gives(view, template, level, tile, what) {
    if what == "housing" {
        return level.housing;
    }
    let made = means::amount(level.production, what);
    if made > 0 && template.deposit == what {
        let deposit = view.deposit(tile);
        if deposit != () && deposit.recharge > 0 && deposit.recharge < made {
            return deposit.recharge;
        }
    }
    made
}

// Whether a building is there for its people: a farm, a pump or a habitat, say. It builds and raises
// those when they are wanted, and only then.
fn is_homely(template) {
    let first = template.levels[0];
    first.housing > 0 || means::amount(first.production, "food") > 0 || means::amount(first.production, "water") > 0
}

// Whether a building is an industry: what a district takes for its nation's sake, but for a plant.
fn is_industry(template) {
    template.deposit == () && !means::is_plant(template) && !is_homely(template)
}

// Whether a building is there to learn: what it makes is points for `research`.
fn is_laboratory(template) {
    means::amount(template.levels[0].production, "research") > 0
}

// Whether what a building makes is of any use: a laboratory is of none once there is nothing left to learn.
fn is_of_use(view, template) {
    // it picks what to learn ahead of time
    !is_laboratory(template) || (view.research != () && !view.research.queue.is_empty())
}

// What a point of research counts for, in credits.
fn point() {
    3
}

// What an industry's `level` earns a turn, in credits.
fn earned(level) {
    means::amount(level.production, "credits") + point() * means::amount(level.production, "research")
        - means::amount(level.maintenance, "credits")
}

// Whether an outpost is there to hold the ground.
fn is_fort(template) {
    let does = template.levels[0].outpost;
    does != () && does.stops_rivals
}
