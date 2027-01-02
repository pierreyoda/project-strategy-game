// Where its rivals' divisions are, as far as it knows, and what they could do from there.
import "ai/common/weights" as weights;

// The divisions there are, by the ID of their template.
fn divisions(view) {
    let divisions = #{};
    for template in view.unit_templates {
        divisions[template.id] = template;
    }
    divisions
}

// What a unit's companies count for together, attacking or attacked, those that are only suppressed included: they
// will be back.
fn attack_of(unit, division) {
    division.attack * (unit.strength.companies - unit.strength.lost)
}
fn defence_of(unit, division) {
    division.defence * (unit.strength.companies - unit.strength.lost)
}

// The raiders it has a truce with, by the IDs of their nations: it does nothing to have them end it.
fn spared(view) {
    view.truces.map(|truce| truce.from)
}

// How much it still believes that a unit is about where it was seen, out of a hundred.
fn trust(seen) {
    let turns = seen.turns_ago;
    // it is known to have gone, and not where to
    if seen.has_left {
        turns += weights::memory() / 4;
    }
    if turns >= weights::memory() { 0 } else { 100 * (weights::memory() - turns) / weights::memory() }
}

// What it makes of the field:
// - `divisions`, as above;
// - `danger`, how much its rivals could attack each tile with in their next turn: a unit whole as far as it goes, and less
//   and less beyond, for how long it has been out of sight;
// - `pressure`, how much they could bring there before long: whole for those a turn or two away, and less and less from
//   there on. Raiders count for more, since they help each other, and so does a raid it was warned of, before it knows who
//   comes.
fn survey(view) {
    let divisions = divisions(view);
    let danger = view.tile_map(0);
    let pressure = view.tile_map(0);
    for seen in view.sightings {
        let division = divisions[seen.template];
        let attack = attack_of(seen, division) * trust(seen) / 100;
        if attack > 0 {
            // it attacks from the tile next to where it stops
            let reach = division.movement + 1;
            danger.stamp(seen.tile, attack, reach, reach + 2 + seen.turns_ago);
            let soon = weights::soon() * division.movement + 1;
            let together = if seen.raider { attack * weights::pack() / 100 } else { attack };
            pressure.stamp(seen.tile, together, soon, 2 * soon + seen.turns_ago);
        }
    }
    for raid in view.raids {
        let unseen = weights::raiders(view.turn) * weights::pack() / 100 - pressure.at(raid.target);
        if unseen > 0 {
            pressure.stamp(raid.target, unseen, 0, 1);
        }
    }
    #{ divisions: divisions, danger: danger, pressure: pressure }
}
