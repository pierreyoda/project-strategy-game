// Its groups: which divisions see to which goal, and how they go about it.
import "ai/common/weights" as weights;
import "ai/common/threat" as threat;
import "ai/common/moves" as moves;
import "ai/common/scouting" as scouting;

// Who holds what: `goals` as `goals::to_hold` lists them, each with the `units` it is given, the closest first. The best
// at looking around are left to it, unless a settlement has nobody: those not made for it hold one at all times, and
// the others when a rival could walk into it in its next turn.
fn holding(view, goals, units, scouts, survey) {
    let goals = goals.map(|goal| {
        // a division that climbs may start from a mountain, and none has to go over one
        goal.ways = view.ways_to([goal.tile], 2 * weights::farthest(), false);
        goal
    });
    let spare = scouts;
    let groups = [];
    for group in assign(goals, units, |goal, unit| suits(goal, unit, threat::division_of(unit, survey))) {
        if group.units.is_empty() && !spare.is_empty() && group.task.settlement != () {
            let threatened = survey.danger.at(group.task.tile) > 0;
            let called = [];
            for scout in spare {
                let roams = scouting::is_made_for_it(survey.divisions[scout.template], survey.divisions);
                if group.task.ways.at(scout.tile) != () && (threatened || !roams) {
                    called.push(scout);
                }
            }
            if !called.is_empty() {
                group.units.push(called[0]);
                spare.retain(|scout| scout.id != called[0].id);
            }
        }
        // what a loop changes in the items of a list does not stay in it
        groups.push(group);
    }
    groups
}

// How well a division suits a place to hold, and what it brings there: the sooner it is there the better, then the more
// it stands. `()` for one that has no way to it.
fn suits(goal, unit, division) {
    let left = goal.ways.at(unit.tile);
    let stands = threat::defence_of(unit, division);
    if left == () || stands <= 0 {
        return ();
    }
    let turns = (left + 2 * division.movement - 1) / (2 * division.movement);
    #{ suits: 100 * (100 + stands) / (turns + 1), brings: stands }
}

// Have those who hold a place go there, and stay: the first on it, the others next to it. The field they leave.
fn hold(view, orders, field, group, survey) {
    // whatever is in the way, it is what they are there for
    let nothing = view.tile_map(0);
    for unit in group.units {
        let division = threat::division_of(unit, survey);
        field = moves::towards(view, orders, field, unit, division, [group.task.tile], nothing, weights::farthest());
    }
    field
}

// The divisions that go and take what is to be: all but those who hold something and those that look around. One that lost
// too much is not of them until it is whole again.
fn army(units, survey) {
    let army = [];
    for unit in units {
        let strength = unit.strength;
        if (strength.companies - strength.lost) * 100 >= strength.companies * weights::fit() {
            army.push(unit);
        }
    }
    army
}

// Have its army go for a goal: it gathers where supply ends, on that side, and goes from there once enough of them to take
// it can be on it before they are out of supply for too long to attack. While there are too few, they keep out of reach of
// whoever is there. They leave so as to be there together: the closest wait for the furthest. Whoever has been out for too
// long, or would be by then, comes back for supply.
//
// Each marches once a turn, and all of them on what was decided for the first, whatever it finds. One that comes up to
// ground out of sight may be stopped there: the others wait for the next look at the field. Returns whether everyone is
// done, and the field they leave: `#{ done, field }`.
fn campaign(view, orders, field, army, goal, survey) {
    let nearness = moves::nearness(view, goal.tile);
    let edge = nearness.highest(view.supply);
    if edge == () {
        orders.remember("going", ());
        return #{ done: true, field: field };
    }
    let close = -edge.figure <= weights::raid();
    let danger = if close && goal.strength >= goal.needs { view.tile_map(0) } else { survey.danger };
    let safe = nearness.copy();
    safe.add(danger, -100 * weights::detour());

    // how many turns each is away, for those that will be able to attack by then
    let ready = 0;
    let last = 0;
    let away = #{};
    for unit in army {
        let division = threat::division_of(unit, survey);
        let turns = turns_to(nearness.at(unit.tile), division);
        let left = turns_left(view, unit, division);
        if turns == () || turns > left || left <= 0 {
            continue;
        }
        away[`${unit.id}`] = turns;
        ready += threat::attack_of(unit, division);
        if turns > last {
            last = turns;
        }
    }
    let march = view.memory.march;
    if march == () || march.turn != view.turn {
        // once on their way, they only turn back when they are far too few
        let enough = if view.memory.going == goal.key { goal.needs * weights::nerve() / 100 } else { goal.needs };
        march = #{ turn: view.turn, going: close && ready >= enough, last: last, done: [] };
    }
    let going = march.going;
    last = march.last;
    orders.remember("going", if going { goal.key } else { () });

    // the closest first, out of the way of the others
    army.sort(|a, b| (nearness.at(b.tile) ?? -100000) - (nearness.at(a.tile) ?? -100000));
    let nothing = view.tile_map(0);
    for unit in army {
        if march.done.contains(unit.id) {
            continue;
        }
        let division = threat::division_of(unit, survey);
        let turns = away[`${unit.id}`];
        let is_out = unit.turns_unsupplied > 0;
        let leaves = going && turns != () && (turns >= last || is_out && last <= turns_left(view, unit, division));
        field = if leaves {
            moves::towards(view, orders, field, unit, division, [goal.tile], nothing, weights::farthest())
        } else {
            let place = gathering_place(view, field, unit, safe);
            moves::towards(view, orders, field, unit, division, [place], danger, weights::farthest())
        };
        march.done.push(unit.id);
        if moves::is_unsure(view, unit.tile, field.unit(unit.id).tile) {
            orders.remember("march", march);
            return #{ done: false, field: field };
        }
    }
    orders.remember("march", march);
    #{ done: true, field: field }
}

// How many turns a unit could still spend out of supply and attack: some learned to do without for longer.
fn turns_left(view, unit, division) {
    let lasts = if view.shortage == () { 100 } else { view.shortage.no_attack };
    lasts + (division.learned?.shortage?.no_attack ?? 0) - unit.turns_unsupplied
}

// Where a unit gathers with the others: the best tile by `safe` that has supply and that none of them is on. Next to one
// that is taken may be out of supply already.
fn gathering_place(view, field, unit, safe) {
    let free = safe.copy();
    for other in field.mine {
        if other.id != unit.id {
            free.set(other.tile, ());
        }
    }
    let place = free.highest(view.supply);
    if place == () { unit.tile } else { place.tile }
}

// How many turns a division takes to be next to a place, from as `near` it as `moves::nearness` tells: 0 when it is
// already, `()` without a way there.
fn turns_to(near, division) {
    if near == () {
        return ();
    }
    let left = -near - 2;
    if left <= 0 { 0 } else { (left + 2 * division.movement - 1) / (2 * division.movement) }
}
