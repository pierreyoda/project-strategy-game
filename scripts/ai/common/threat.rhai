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

// What the tiers of experience give, by their IDs.
fn tiers(view) {
    let tiers = #{};
    for tier in view.tiers {
        tiers[tier.id] = tier.bonuses;
    }
    tiers
}

// The division a unit is, going and seeing as far as its experience has it. `learned` is what its tier gives, `()` in a
// game without any. `known` has the `divisions` and the `tiers` there are, as `survey` does.
fn division_of(unit, known) {
    let division = known.divisions[unit.template];
    let learned = known.tiers[unit.tier];
    division.learned = learned;
    if learned != () {
        division.movement += learned.movement;
        division.sight += learned.sight;
    }
    division
}

// What a unit's companies count for together, attacking or attacked, those that are only suppressed included: they
// will be back. `division` is its own, as above.
fn attack_of(unit, division) {
    seasoned(division.attack * (unit.strength.companies - unit.strength.lost), division.learned?.attack ?? 0)
}
fn defence_of(unit, division) {
    seasoned(division.defence * (unit.strength.companies - unit.strength.lost), division.learned?.defence ?? 0)
}

// So much of it with odds so much better: three of them are as good as three times as much, and one as 1.44 times.
fn seasoned(count, odds) {
    for better in 0..odds {
        count = count * 144 / 100;
    }
    count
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
// - `divisions` and `tiers`, as above;
// - `danger`, how much its rivals could attack each tile with in their next turn: a unit whole as far as it goes, and less
//   and less beyond, for how long it has been out of sight;
// - `pressure`, how much they could bring there before long: whole for those a turn or two away, and less and less from
//   there on. Raiders count for more, since they help each other, and so does a raid it was warned of, before it knows who
//   comes.
fn survey(view) {
    let known = #{ divisions: divisions(view), tiers: tiers(view) };
    let danger = view.tile_map(0);
    let pressure = view.tile_map(0);
    for seen in view.sightings {
        let division = division_of(seen, known);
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
    #{ divisions: known.divisions, tiers: known.tiers, danger: danger, pressure: pressure }
}
