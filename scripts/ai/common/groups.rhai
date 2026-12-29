// Its groups: which divisions see to which goal, and how they go about it.
import "ai/common/weights" as weights;
import "ai/common/threat" as threat;
import "ai/common/moves" as moves;

// Who holds what: `goals` as `goals::to_hold` lists them, each with the `units` it is given, the closest first. The best
// at looking around are left to it unless a place in danger lacks someone.
fn holding(view, goals, units, scouts, survey) {
    let goals = goals.map(|goal| {
        // a division that climbs may start from a mountain, and none has to go over one
        goal.ways = view.ways_to([goal.tile], 2 * weights::farthest(), false);
        goal
    });
    let groups = assign(goals, units, |goal, unit| suits(goal, unit, survey.divisions[unit.template]));
    let spare = scouts;
    for group in groups {
        if group.task.pressure > 0 && group.units.is_empty() && !spare.is_empty() {
            let called = spare.filter(|scout| group.task.ways.at(scout.tile) != ());
            if !called.is_empty() {
                group.units.push(called[0]);
                spare.retain(|scout| scout.id != called[0].id);
            }
        }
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
        let division = survey.divisions[unit.template];
        field = moves::towards(view, orders, field, unit, division, [group.task.tile], nothing, weights::farthest());
    }
    field
}
