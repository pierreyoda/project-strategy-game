// Its supply lines: a division out of supply cannot fight for long, so what carries supply goes ahead of its army.
import "ai/common/moves" as moves;
import "ai/common/sites" as sites;
import "ai/common/weights" as weights;
import "ai/common/works" as works;

// The next thing to build for supply to get close enough to a goal for its army to go for it, `()` when it does, or when
// nothing can be done now. As `arming::next` tells what it wants:
// - `#{ kind: "road", path, cost }`, for supply goes twice as far along one: from whatever carries it now to where it ends;
// - `#{ kind: "outpost", template, tile, cost }`, at the end of the road, to carry it on from there;
// - `#{ kind: "feed", resource, cost }`, what that one would stand idle without.
fn next(view, goal) {
    let nearness = moves::nearness(view, goal.tile);
    let edge = nearness.highest(view.supply);
    if edge == () || -edge.figure <= weights::raid() || !view.road_works.is_empty() {
        return ();
    }
    let carrier = carrier(view);
    let hubs = view.settlements.map(|seat| seat.tile);
    for outpost in view.outposts {
        if carrier != () && outpost.template == carrier.id {
            // one at a time
            if outpost.level == 0 {
                return ();
            }
            hubs.push(outpost.tile);
        }
    }
    let hub = nearness.highest(hubs);
    if hub == () {
        return ();
    }
    let road = view.road_to(hub.tile, edge.tile);
    if road != () && road.tiles > 0 {
        return #{ kind: "road", path: road.path, cost: road.cost };
    }
    if carrier == () || view.outpost_surcharge == () {
        return ();
    }
    let site = nearness.highest(sites::likely(view));
    // next to the last one, it would carry supply nowhere
    if site == () || view.distance(site.tile, hub.tile) < weights::relay_distance() {
        return ();
    }
    let lacking = works::lacks(view, carrier.levels[0]);
    if lacking != () {
        return #{ kind: "feed", resource: lacking, cost: #{} };
    }
    let cost = carrier.levels[0].cost;
    for resource in view.outpost_surcharge.keys() {
        cost[resource] = (cost[resource] ?? 0) + view.outpost_surcharge[resource];
    }
    #{ kind: "outpost", template: carrier.id, tile: site.tile, cost: cost }
}

// The outpost that carries supply on, `()` for none it can build.
fn carrier(view) {
    for template in view.outpost_templates {
        let supply = template.levels[0].outpost.supply;
        if supply != () && supply > 0 && template.unlocked > 0 {
            return template;
        }
    }
    ()
}
