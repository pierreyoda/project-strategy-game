// Scouting: where its units go.

// The key a tile is kept under in a set of tiles.
fn key(tile) {
    `${tile.q},${tile.r}`
}

// How much never-seen ground a tile borders.
fn unexplored_around(view, tile) {
    let count = 0;
    for next in view.neighbors(tile) {
        if view.visibility(next) == "unexplored" {
            count += 1;
        }
    }
    count
}

// Whether a path goes through a tile another unit already took this turn.
fn crosses(path, claimed) {
    for step in path {
        if claimed.contains(key(step)) {
            return true;
        }
    }
    false
}

// How far a tile is from `place`: the half points it takes, or further than any of them for want of a way
// among `halves`.
fn way_left(view, halves, place, tile) {
    let left = halves[key(tile)];
    if left == () { never() + view.distance(tile, place) } else { left }
}

// The closest unit to `place` and the path that gets it closer to it, empty once it cannot: `()` when it
// has no unit.
fn send_to_see(view, place) {
    // the way around what is in between, once it is not too far: mountains too, as it has no unit that climbs
    let halves = half_points_to(view, [place], 16, false);
    let sent = ();
    let closest = 0;
    for unit in view.units {
        let left = way_left(view, halves, place, unit.tile);
        if sent == () || left < closest {
            sent = unit;
            closest = left;
        }
    }
    if sent == () {
        return ();
    }
    let there = ();
    for spot in view.reachable(sent.id) {
        let left = way_left(view, halves, place, spot.tile);
        if left < closest {
            there = spot.tile;
            closest = left;
        }
    }
    #{ unit: sent.id, path: if there == () { [] } else { view.path_to(sent.id, there) } }
}

// Send every unit where there is the most to discover, but for one to `place`, unless it is `()`.
fn scout(view, orders, rng, place) {
    let claimed = #{};
    let sent = if place == () { () } else { send_to_see(view, place) };
    if sent != () && !sent.path.is_empty() {
        for step in sent.path {
            claimed[key(step)] = true;
        }
        orders.move_unit(sent.unit, sent.path);
    }
    for unit in view.units {
        if sent != () && unit.id == sent.unit {
            continue;
        }
        let best = [];
        let best_score = 0;
        for spot in view.reachable(unit.id) {
            // the unit's own tile is no destination
            if spot.cost == 0 {
                continue;
            }
            let path = view.path_to(unit.id, spot.tile);
            if crosses(path, claimed) {
                continue;
            }
            let score = 1 + unexplored_around(view, spot.tile);
            if score > best_score {
                best = [path];
                best_score = score;
            } else if score == best_score {
                best.push(path);
            }
        }
        if best.is_empty() {
            continue;
        }

        let path = best[rng.range(0, best.len())];
        for step in path {
            claimed[key(step)] = true;
        }
        orders.move_unit(unit.id, path);
    }
}
