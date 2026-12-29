// Where an outpost of its army's could stand: a fort, or what carries supply on.

// The tiles within supply that could take one as far as it knows: those that can now, and those out of sight that nothing
// it knows of is in the way of. An order for one takes a unit to see the place first.
fn likely(view) {
    let sites = view.outpost_sites;
    for tile in view.supply {
        if view.visibility(tile) != "visible" && is_free(view, tile) {
            sites.push(tile);
        }
    }
    sites
}

// The two rings around a settlement are left to its districts, and nothing goes on a deposit.
fn is_free(view, tile) {
    let deposit = view.deposit(tile);
    if view.entry_cost(tile) == () || view.owner(tile) != () || (deposit != () && deposit.level > 0) {
        return false;
    }
    for seat in view.settlements + view.foreign_settlements {
        if view.distance(seat.tile, tile) <= 2 {
            return false;
        }
    }
    true
}
