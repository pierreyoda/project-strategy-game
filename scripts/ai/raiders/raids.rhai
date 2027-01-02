// Whom raiders go for, when and with what.
import "ai/common/threat" as threat;
import "ai/common/weights" as common;

// Have each lair that is ready for it send a raid.
fn order(view, orders, survey, figures) {
    let marks = ();
    for lair in view.lairs {
        if lair.raid != () {
            continue;
        }
        let party = raiders(lair);
        if party.len() < figures.fewest {
            continue;
        }
        if marks == () {
            marks = view.marks;
        }
        let mark = choose(view, lair, party, marks, survey, figures);
        if mark != () {
            orders.raid(lair.id, mark.tile, party);
            // nobody is raided twice at once: another lair's has to be for someone else
            marks.retain(|other| other.owner != mark.owner);
        }
    }
}

// What a lair could send: as many as it may of what takes the least of it, then better ones in place of up to half of
// them, as far as its strength goes.
fn raiders(lair) {
    let kinds = [];
    for name in lair.raises.keys() {
        kinds.push(#{ name: name, strength: lair.raises[name] });
    }
    kinds.sort(|a, b| a.strength - b.strength);
    let party = [];
    if kinds.is_empty() {
        return party;
    }
    let first = kinds[0];
    let left = lair.strength;
    while party.len() < lair.sends && left >= first.strength {
        party.push(first.name);
        left -= first.strength;
    }
    for kind in kinds.extract(1) {
        let more = kind.strength - first.strength;
        for i in 0..party.len() / 2 {
            if party[i] == first.name && left >= more {
                party[i] = kind.name;
                left -= more;
            }
        }
    }
    party
}

// The best place for a raid like that, `()` while it is better to wait: for more strength, for as long as it can gather
// any, or for a raid of someone else's to be over.
fn choose(view, lair, party, marks, survey, figures) {
    let force = 0;
    let climb = true;
    for name in party {
        let division = survey.divisions[name];
        force += division.attack * division.companies;
        climb = climb && division.climbs;
    }
    let ways = view.ways_from([lair.tile], 2 * common::farthest(), climb);
    let best = pick(marks, (), 0, |mark| {
        let left = ways.at(mark.tile);
        #{
            appetite: appetite(mark, figures),
            chance: chance(mark, force, survey, figures),
            nearness: if left == () { 0 } else { 100 * figures.long_way / (figures.long_way + left) }
        }
    });
    if best == () {
        return ();
    }
    let is_full = lair.strength >= lair.keeps;
    let mark = best.option;
    if mark.open {
        return if is_full || chance(mark, force, survey, figures) >= figures.dares { mark } else { () };
    }
    if !is_full {
        return ();
    }
    // no use waiting any longer: on whom it can
    let open = marks.filter(|mark| mark.open && ways.at(mark.tile) != ());
    let best = pick(open, (), 0, |mark| #{ appetite: appetite(mark, figures) });
    if best == () { () } else { best.option }
}

// How much they want a place, by what there is.
fn appetite(mark, figures) {
    let figure = figures.appetite[mark.kind];
    if mark.kind == "settlement" {
        figure += mark.riches * figures.riches / 100 + mark.people * figures.people / 100
            + mark.industry * figures.industry;
    }
    figure
}

// The chance they give themselves against those they see around it, out of a hundred.
fn chance(mark, force, survey, figures) {
    let holding = figures.walls;
    for guard in mark.guards {
        holding += threat::defence_of(guard, threat::division_of(guard, survey)) * figures.held_by / 100;
    }
    let chance = 100 * force / holding;
    if chance > 100 { 100 } else { chance }
}
