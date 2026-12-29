// Its roads.
import "ai/default/means" as means;
import "ai/default/seats" as seats;
import "ai/default/worth" as worth;

// Link the closest of its outposts and mines that has no road to its settlement, once it can pay for it:
// one road at a time, and none that would keep a settlement waiting too long for its next level.
fn connect(view, orders, upkeep, templates) {
    if !view.road_works.is_empty() {
        return;
    }
    let ends = [];
    for building in view.buildings + view.outposts {
        if building.settlement != () && seats::template_of(templates, building).deposit == () {
            continue;
        }
        let from = ();
        let distance = 0;
        for settlement in view.settlements {
            let away = view.distance(settlement.tile, building.tile);
            if from == () || away < distance {
                from = settlement.tile;
                distance = away;
            }
        }
        if from != () {
            ends.push(#{ from: from, to: building.tile, distance: distance });
        }
    }
    ends.sort(|first, second| first.distance - second.distance);
    for end in ends {
        let road = view.road_to(end.from, end.to);
        // no way there, or roads all along
        if road == () || road.tiles == 0 {
            continue;
        }
        let laid = means::unbuilt();
        laid.cost = road.cost;
        if means::affordable(view, road.cost, upkeep)
            && worth::delays_by_at_most(view, upkeep, means::unbuilt(), laid, means::road_delay()) {
            orders.lay_road(road.path);
        }
        return;
    }
}
