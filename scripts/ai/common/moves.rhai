// How its divisions get around: each on the field as those that went before it left it, for no two to want one tile.
import "ai/common/weights" as weights;

// Have a unit do `#{ to, attack }` on the field, and order it. The field it leaves, or `()` when it cannot.
fn play(orders, field, unit, action) {
    let played = field.play(unit, action);
    if played == () {
        return ();
    }
    if !played.step.path.is_empty() {
        orders.move_unit(unit, played.step.path);
    }
    if played.step.attack != () {
        orders.attack(unit, played.step.attack);
    }
    played.board
}

// How close each tile is to a place on foot, in half points below zero. Nothing where there is no way to it.
fn nearness(view, place) {
    let left = view.ways_to([place], 2 * weights::farthest(), false);
    let nearness = view.tile_map(0);
    nearness.keep_where(left);
    nearness.add(left, -100);
    nearness
}

// Whether a unit that goes from a tile to another may be stopped on the way by someone nobody saw.
fn is_unsure(view, from, to) {
    to != from && (view.neighbors(to) + [to]).some(|tile| view.visibility(tile) != "visible")
}

// Have a unit get closer to one of some tiles, going around what is dangerous: as far as it goes this turn, and no
// further than `stride` tiles. The field it leaves: the same one when there is no better tile than its own.
fn towards(view, orders, field, unit, division, goals, danger, stride) {
    let left = view.ways_to(goals, 2 * weights::farthest(), division.climbs);
    let worth = view.tile_map(0);
    worth.keep_where(left);
    worth.add(left, -100);
    worth.add(danger, -100 * weights::detour());
    let spots = [];
    for spot in field.reachable(unit.id) {
        if view.distance(unit.tile, spot.tile) <= stride {
            spots.push(spot.tile);
        }
    }
    let there = worth.highest(spots);
    // one that is no closer than its own is not worth moving for: it digs in instead
    let here = worth.at(unit.tile);
    if there == () || here != () && there.figure <= here {
        return field;
    }
    play(orders, field, unit.id, #{ to: there.tile }) ?? field
}
