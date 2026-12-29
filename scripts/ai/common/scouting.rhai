// Scouting: what is worth a look, and which way its units go to have one.
import "ai/common/weights" as weights;
import "ai/common/moves" as moves;

// What it would be worth to see each tile now: the longer ago it last did, the more, and more yet when it never has.
// `places` are those something waits for.
fn curiosity(view, places) {
    let curiosity = view.turns_unseen;
    curiosity.clamp(0, weights::long_ago());
    curiosity.fill(weights::never_seen());
    // nothing goes on at sea
    curiosity.keep_where(view.tile_map(#{ unknown: 0, flat: 0, hills: 0, mountains: 0, ice: 0, rough_ice: 0 }));
    for place in places {
        if view.visibility(place) != "visible" {
            curiosity.set(place, weights::awaited());
        }
    }
    curiosity
}

// The units that look around for it wherever that takes them, the best at it first: those that see and go the furthest.
fn scouts(units, divisions) {
    let scouts = units.map(|unit| {
        let division = divisions[unit.template];
        #{ unit: unit, talent: division.sight * division.movement }
    });
    // on a tie, the one it has had the longest
    scouts.sort(|a, b| if a.talent == b.talent { a.unit.id - b.unit.id } else { b.talent - a.talent });
    if scouts.len() > weights::scouts() {
        scouts.truncate(weights::scouts());
    }
    scouts.map(|scout| scout.unit)
}

// Send some units where there is the most to see for the way it is and what could attack them there, no two for the same
// sight. Kept `at_home`, they go on supplied ground alone; or else a few tiles at a time, to look again from there before
// they go on. The field they leave.
fn look_around(view, orders, field, units, divisions, curiosity, danger, at_home) {
    let home = if at_home { view.ways_from(view.supply, 0, true) } else { () };
    let stride = if at_home { weights::farthest() } else { weights::stride() };
    for unit in units {
        let division = divisions[unit.template];
        let ways = view.ways_from([unit.tile], 2 * weights::farthest(), division.climbs);
        let worth = curiosity.gathered(division.sight);
        worth.keep_where(ways);
        if at_home {
            worth.keep_where(home);
        }
        // by the turns it takes: half a point at a time
        worth.add(ways, -100 * weights::turn_of_walk() / (2 * division.movement));
        worth.add(danger, -100 * weights::caution());
        let sight = worth.highest();
        if sight == () {
            continue;
        }
        // whatever it is to see there, no other goes for
        curiosity.stamp(sight.tile, -2 * weights::awaited(), division.sight, division.sight + 1);
        curiosity.clamp(0, weights::awaited());
        if sight.tile != unit.tile {
            field = moves::towards(view, orders, field, unit, division, [sight.tile], danger, stride);
        }
    }
    field
}
