// Battles: what each unit could do this turn, and what makes it worth doing. Nations and raiders fight by it alike, each
// with figures of their own.
import "ai/common/moves" as moves;
import "ai/common/threat" as threat;

// Order the next thing to do in the best turn its units could fight, played out as far as it goes: one opens the way for
// the next. Only the first is ordered, since chance has its say in what comes of it: what comes after is for the next
// look at the field. Returns whether there was anything worth doing.
//
// `fight` is what it goes by:
// - `figures`, what everything is worth to it, as `weights::fights` lists them;
// - `prizes`, what there is to walk into: `[#{ tile, worth, ends }]`, `ends` being whether whoever does is done for the
//   turn: what it came for, or who it would attack, is gone;
// - `survey`, what `threat::survey` made of the field;
// - `spared`, the nations whose units it does not attack, by their IDs;
// - `roles`, what a unit may do, by its ID as a text: "scout" only walks into what nobody holds, "hold" stays where it
//   is, "guard" attacks who comes but stays on its ground, "away" has no part in it, and the others go wherever they like;
// - `grounds`, for each of those on guard, by its ID as a text too: `#{ tile, within }`, so many tiles around that one.
fn engage(view, orders, fight) {
    let field = view.board;
    let figures = fight.figures;
    let roles = fight.roles;
    let survey = fight.survey;
    let prizes = held(fight.prizes, field);
    let units = in_reach(view, field, prizes, survey);
    if units.is_empty() {
        return false;
    }
    let best = field.search(#{
        units: units,
        keep: figures.turns_kept,
        options: |board, unit| options(view, board, unit, roles[`${unit.id}`], prizes, fight, figures.cover),
        judge: |board, tally| judge(board, tally, prizes, figures)
    });
    if best.steps.is_empty() {
        return false;
    }
    let step = best.steps[0];
    let sure = true;
    if !step.path.is_empty() {
        orders.move_unit(step.unit, step.path);
        let unit = view.units.find(|unit| unit.id == step.unit);
        sure = !step.path.some(|tile| moves::is_unsure(view, unit.tile, tile));
    }
    // stopped on the way, it might not be next to them: the next look at the field tells
    if step.attack != () && sure {
        orders.attack(step.unit, step.attack);
    }
    true
}

// What there is for a nation to take: its rivals' settlements and outposts, and the lairs of raiders but for those it
// has a truce with.
fn prizes(view, figures, spared) {
    let prizes = [];
    for seat in view.foreign_settlements {
        prizes.push(#{ tile: seat.tile, worth: figures.settlement, ends: false });
    }
    for outpost in view.foreign_outposts {
        if spared.contains(outpost.owner) {
            continue;
        }
        let worth = if outpost.lair { figures.lair } else { figures.outpost };
        prizes.push(#{ tile: outpost.tile, worth: worth, ends: outpost.lair });
    }
    prizes
}

// Some prizes, each with the `defender` it sees there, `()` for nobody.
fn held(prizes, field) {
    let theirs = field.theirs;
    prizes.map(|prize| {
        let defender = theirs.find(|unit| unit.tile == prize.tile);
        prize.defender = if defender == () { () } else { defender.id };
        prize
    })
}

// Its units that could have something to do: next to a rival's or on a prize after a turn's walk, along a road at the most.
fn in_reach(view, field, prizes, survey) {
    let places = [];
    for unit in field.theirs {
        places.push(unit.tile);
    }
    for prize in prizes {
        places.push(prize.tile);
    }
    let units = [];
    for unit in view.units {
        if unit.has_attacked {
            continue;
        }
        let reach = 2 * threat::division_of(unit, survey).movement + 1;
        for place in places {
            if view.distance(unit.tile, place) <= reach {
                units.push(unit.id);
                break;
            }
        }
    }
    units
}

// What a unit could do: attack each enemy it gets to, from the best tile to stay on after that - it moves no more - or
// walk into what nobody holds.
fn options(view, board, unit, role, prizes, fight, sheltered) {
    let survey = fight.survey;
    let options = [];
    if role == "away" {
        return options;
    }
    if role != "hold" && role != "guard" {
        let farthest = 2 * (survey.divisions[unit.template].movement + (survey.tiers[unit.tier]?.movement ?? 0));
        for prize in prizes {
            let held = prize.defender != () && is_there(board, prize);
            if !held && view.distance(unit.tile, prize.tile) <= farthest {
                options.push(#{ to: prize.tile });
            }
        }
    }
    if role == "scout" {
        return options;
    }
    let ground = if role == "guard" { fight.grounds[`${unit.id}`] } else { () };
    let best = #{};
    for way in board.attacks(unit.id) {
        if !fight.spared.is_empty() && fight.spared.contains(board.unit(way.attack).owner) {
            continue;
        }
        if way.to != () && (role == "hold" || prizes.some(|prize| prize.ends && prize.tile == way.to)) {
            continue;
        }
        if way.to != () && ground != () && view.distance(ground.tile, way.to) > ground.within {
            continue;
        }
        let from = way.to ?? unit.tile;
        let stand = sheltered * cover(view, from) - survey.danger.at(from);
        let name = `${way.attack}`;
        if best[name] == () || stand > best[name].stand {
            best[name] = #{ stand: stand, way: way };
        }
    }
    for name in best.keys() {
        options.push(best[name].way);
    }
    options
}

// Whether whoever holds a prize still does.
fn is_there(board, prize) {
    let unit = board.unit(prize.defender);
    unit != () && unit.tile == prize.tile
}

// How much the ground of a tile helps whoever is attacked there.
fn cover(view, tile) {
    if view.vegetation(tile) == "forest" {
        return 1;
    }
    switch view.terrain(tile) {
        "hills" | "rough_ice" => 1,
        "mountains" => 2,
        _ => 0
    }
}

// How good a turn looks: what each side loses, and what it takes. Doing nothing is worth what it leaves open.
fn judge(board, tally, prizes, figures) {
    let score = tally.inflicted * figures.their_company - tally.lost * figures.own_company
        + tally.destroyed * figures.destroyed + tally.driven_off * figures.driven_off;
    for prize in prizes {
        let taken = false;
        for one in tally.taken {
            if one.tile == prize.tile {
                taken = true;
            }
        }
        if taken {
            score += 100 * prize.worth;
        } else if prize.defender != () {
            // the way opens as whoever holds it wears out: for the next to attack, or on the next turn
            let holder = board.unit(prize.defender);
            let gone = if holder == () || holder.tile != prize.tile { 100 } else {
                100 - 100 * holder.strength.active / holder.strength.companies
            };
            score += prize.worth * figures.way_open * gone / 100;
        }
    }
    score
}
