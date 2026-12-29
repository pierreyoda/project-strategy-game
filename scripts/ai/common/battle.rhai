// Its battles: what each of its divisions could do this turn, and what makes it worth doing.
import "ai/common/weights" as weights;
import "ai/common/threat" as threat;

// Order the next thing to do in the best turn its units could fight, played out as far as it goes: one opens the way for
// the next. Only the first is ordered, since chance has its say in what comes of it: what comes after is for the next
// look at the field. Returns whether there was anything worth doing.
//
// `roles` says what a unit may do, by its ID as a text: "scout" only walks into what nobody holds, "hold" stays where it
// is, and the others go wherever they like.
fn engage(view, orders, roles, survey) {
    let field = view.board;
    let prizes = prizes(view, field);
    let units = in_reach(view, field, prizes, survey);
    if units.is_empty() {
        return false;
    }
    let best = field.search(#{
        units: units,
        keep: weights::turns_kept(),
        options: |board, unit| options(view, board, unit, roles[`${unit.id}`], prizes, survey),
        judge: |board, tally| judge(board, tally, prizes)
    });
    if best.steps.is_empty() {
        return false;
    }
    let step = best.steps[0];
    if !step.path.is_empty() {
        orders.move_unit(step.unit, step.path);
    }
    if step.attack != () {
        orders.attack(step.unit, step.attack);
    }
    true
}

// What there is to take: its rivals' settlements and outposts, with who it sees holding each, `()` for nobody.
fn prizes(view, field) {
    let theirs = field.theirs;
    let prizes = [];
    for seat in view.foreign_settlements {
        prizes.push(#{ tile: seat.tile, worth: weights::prize() * weights::settlement(), defender: () });
    }
    for outpost in view.foreign_outposts {
        prizes.push(#{ tile: outpost.tile, worth: weights::prize() * weights::outpost(), defender: () });
    }
    for i in 0..prizes.len() {
        for unit in theirs {
            if unit.tile == prizes[i].tile {
                prizes[i].defender = unit.id;
            }
        }
    }
    prizes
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
        let reach = 2 * survey.divisions[unit.template].movement + 1;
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
fn options(view, board, unit, role, prizes, survey) {
    let options = [];
    if role != "hold" {
        for prize in prizes {
            let held = prize.defender != () && is_there(board, prize);
            if !held && view.distance(unit.tile, prize.tile) <= 2 * survey.divisions[unit.template].movement {
                options.push(#{ to: prize.tile });
            }
        }
    }
    if role == "scout" {
        return options;
    }
    let best = #{};
    for way in board.attacks(unit.id) {
        if role == "hold" && way.to != () {
            continue;
        }
        let from = way.to ?? unit.tile;
        let stand = weights::cover() * cover(view, from) - survey.danger.at(from);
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
fn judge(board, tally, prizes) {
    let score = tally.inflicted * weights::their_company() - tally.lost * weights::own_company()
        + tally.destroyed * weights::destroyed() + tally.driven_off * weights::driven_off();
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
            score += prize.worth * weights::way_open() * gone / 100;
        }
    }
    score
}
