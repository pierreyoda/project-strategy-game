// Its goals: what it wants held, and how much of its army that takes.
import "ai/common/weights" as weights;
import "ai/common/threat" as threat;

// What it wants held, what is in the most danger first: `[#{ kind: "hold", key, tile, needs, pressure }]`, `needs` being
// what the divisions there have to count for when they are attacked. Each of its settlements has somebody in it at all
// times, since a lone scout takes an empty one; its outposts, only when someone comes for them.
fn to_hold(view, survey) {
    let goals = [];
    for seat in view.settlements {
        goals.push(hold(`settlement ${seat.id}`, seat.tile, survey, weights::settlement()));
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
        ready += threat::defence_of(unit, survey.divisions[unit.template]);
    }
    coming > ready
}
