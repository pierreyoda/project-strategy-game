// Its goals: what it wants held or taken, and how much of its army that takes.
import "ai/common/weights" as weights;
import "ai/common/threat" as threat;

// What it wants held, what is in the most danger first: `[#{ kind: "hold", key, tile, needs, pressure }]`, `needs` being
// what the divisions there have to count for when they are attacked, and `settlement` its ID if it is one. Each of its
// settlements has somebody in it at all times, since a lone scout takes an empty one; its outposts, only when someone
// comes for them.
fn to_hold(view, survey) {
    let goals = [];
    for seat in view.settlements {
        let goal = hold(`settlement ${seat.id}`, seat.tile, survey, weights::settlement());
        goal.settlement = seat.id;
        goals.push(goal);
    }
    for outpost in view.outposts {
        let goal = hold(`outpost ${outpost.id}`, outpost.tile, survey, weights::outpost());
        if goal.pressure > 0 {
            goals.push(goal);
        }
    }
    goals.sort(|a, b| b.worth * (b.pressure + 1) - a.worth * (a.pressure + 1));
    goals
}

fn hold(key, tile, survey, worth) {
    let pressure = survey.pressure.at(tile);
    let needs = 1 + pressure * weights::held_by() / 100;
    #{ kind: "hold", key: key, tile: tile, needs: needs, pressure: pressure, worth: worth }
}

// Whether more could come for its settlements than it has around to hold them.
fn is_pressed(view, survey) {
    let coming = 0;
    for seat in view.settlements {
        coming += survey.pressure.at(seat.tile) * weights::held_by() / 100;
    }
    let ready = 0;
    for unit in view.units {
        ready += threat::defence_of(unit, threat::division_of(unit, survey));
    }
    coming > ready
}

// What it wants to take next with its `army`: `#{ kind: "take", key, tile, worth, needs, strength, why }`, `needs` being
// what the divisions sent there have to count for when they attack, and `strength` what they do for now. The one it was
// after already, unless another is worth much more, and `()` for nothing.
fn to_take(view, survey, army) {
    let goals = [];
    for seat in view.foreign_settlements {
        goals.push(take(view, `settlement ${seat.id}`, seat.tile, survey, weights::settlement(), weights::unseen_guard(), weights::attack_by()));
    }
    let spared = threat::spared(view);
    for outpost in view.foreign_outposts {
        if spared.contains(outpost.owner) {
            continue;
        }
        goals.push(if outpost.lair {
            take(view, `lair ${outpost.id}`, outpost.tile, survey, weights::lair(), weights::lair_guard(), weights::clear_by())
        } else {
            take(view, `outpost ${outpost.id}`, outpost.tile, survey, weights::outpost(), 0, weights::attack_by())
        });
    }
    if goals.is_empty() {
        return ();
    }
    let strength = 0;
    for unit in army {
        strength += threat::attack_of(unit, threat::division_of(unit, survey));
    }
    // how far beyond its supply each is
    let ways = view.ways_from(view.supply, 2 * weights::farthest(), false);
    let best = pick(goals, view.memory.goal, weights::commitment(), |goal| {
        let left = ways.at(goal.tile);
        let chance = 100 * strength / goal.needs;
        #{
            worth: goal.worth,
            // it is worth getting ready for what it has not the army for yet
            chance: if chance > 100 { 100 } else if chance < weights::hope() { weights::hope() } else { chance },
            nearness: if left == () { 0 } else { 100 * weights::long_way() / (weights::long_way() + left) }
        }
    });
    if best == () {
        return ();
    }
    let goal = best.option;
    goal.why = best.why;
    goal.strength = strength;
    goal
}

// `guard` is who it takes to be there once it has not looked for long: the longer, the more of them. `by` is what it takes
// to attack with, for a hundred of what holds the place.
fn take(view, key, tile, survey, worth, guard, by) {
    let seen = view.turns_unseen.at(tile);
    let unseen = if seen == () || seen > weights::memory() { weights::memory() } else { seen };
    let holding = guard * unseen / weights::memory();
    for unit in view.sightings {
        if view.distance(unit.tile, tile) <= 1 {
            holding += threat::defence_of(unit, threat::division_of(unit, survey)) * threat::trust(unit) / 100;
        }
    }
    let needs = 1 + holding * by / 100;
    #{ kind: "take", key: key, tile: tile, worth: worth, needs: needs }
}
