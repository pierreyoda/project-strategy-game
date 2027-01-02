// Where its outposts could stand, and what goes beside them.
import "ai/common/weights" as weights;

// Whether a tile is one its settlements may come to lay a district out on, which it leaves to them: an outpost there
// would be in the way for good.
fn is_left_to_districts(view, tile) {
    for seat in view.settlements {
        if view.distance(seat.tile, tile) <= weights::left_to_districts() {
            return true;
        }
    }
    false
}

// Those of `tiles` it does not leave to its districts.
fn but_for_districts(view, tiles) {
    let others = [];
    for tile in tiles {
        if !is_left_to_districts(view, tile) {
            others.push(tile);
        }
    }
    others
}

// The tiles within supply that could take one as far as it knows: those that can now, and those out of sight that nothing
// it knows of is in the way of. An order for one takes a unit to see the place first.
fn likely(view) {
    let sites = but_for_districts(view, view.outpost_sites);
    for tile in view.supply {
        if view.visibility(tile) != "visible" && is_free(view, tile) {
            sites.push(tile);
        }
    }
    sites
}

// Nothing goes next to a settlement, anyone's, nor on a deposit.
fn is_free(view, tile) {
    let deposit = view.deposit(tile);
    if view.entry_cost(tile) == () || view.owner(tile) != () || (deposit != () && deposit.level > 0) {
        return false;
    }
    for seat in view.foreign_settlements {
        if view.distance(seat.tile, tile) <= 1 {
            return false;
        }
    }
    !is_left_to_districts(view, tile)
}

// The tiles that can take a building of the template `id`, beside an outpost of its.
fn beside(view, id) {
    but_for_districts(view, view.outbuilding_sites(id))
}
