// Scouting: what is worth a look, and which way its units go to have one.
import "ai/common/weights" as weights;
import "ai/common/moves" as moves;
import "ai/common/threat" as threat;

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
        #{ unit: unit, talent: talent(divisions[unit.template]) }
    });
    // on a tie, the one it has had the longest
    scouts.sort(|a, b| if a.talent == b.talent { a.unit.id - b.unit.id } else { b.talent - a.talent });
    if scouts.len() > weights::scouts() {
        scouts.truncate(weights::scouts());
    }
    scouts.map(|scout| scout.unit)
}

// How good a division is at looking around.
fn talent(division) {
    division.sight * division.movement
}

// Whether a division is made for that: none of those there are is better at it.
fn is_made_for_it(division, divisions) {
    for id in divisions.keys() {
        if talent(divisions[id]) > talent(division) {
            return false;
        }
    }
    true
}

// Send some units where there is the most to see for the way it is and what could attack them there, no two for the same
// sight. Kept `at_home`, they go on supplied ground alone; or else a few tiles at a time, to look again from there before
// they go on. The field they leave.
fn look_around(view, orders, field, units, survey, curiosity, at_home) {
    let home = if at_home { view.ways_from(view.supply, 0, true) } else { () };
    let stride = if at_home { weights::farthest() } else { weights::stride() };
    // where each was going the last time
    let sights = view.memory.sights ?? #{};
    let chosen = #{};
    for unit in units {
        let division = threat::division_of(unit, survey);
        let ways = view.ways_from([unit.tile], 2 * weights::farthest(), division.climbs);
        if at_home {
            ways.keep_where(home);
        }
        let worth = view.in_sight_from(curiosity, ways, division.sight);
        // by the turns it takes: half a point at a time
        worth.add(ways, -100 * weights::turn_of_walk() / (2 * division.movement));
        worth.add(survey.danger, -100 * weights::caution());
        // nobody gets to where someone else stands, and it sees nothing new by staying
        for other in field.mine + field.theirs {
            worth.set(other.tile, ());
        }
        let sight = worth.highest();
        if sight == () {
            continue;
        }
        // what it sees on the way always makes another side look better: it only turns round for much more
        let name = `${unit.id}`;
        let going = if sights[name] == () { () } else { worth.at(sights[name]) };
        if going != () && going > 0 && going * (100 + weights::resolve()) / 100 >= sight.figure {
            sight = #{ tile: sights[name], figure: going };
        }
        chosen[name] = sight.tile;
        // whatever it is to see there, no other goes for
        curiosity.stamp(sight.tile, -2 * weights::awaited(), division.sight, division.sight + 1);
        curiosity.clamp(0, weights::awaited());
        if sight.tile != unit.tile {
            field = moves::towards(view, orders, field, unit, division, [sight.tile], survey.danger, stride);
        }
    }
    if !at_home {
        orders.remember("sights", chosen);
    }
    field
}
