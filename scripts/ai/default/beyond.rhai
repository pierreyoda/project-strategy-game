// Beyond its land: the outposts that open some more, and the way there.

// The outpost it can build that does something: "opens_land", or "supply" to carry it on. At its first
// level, for the price it is now; `()` for none.
fn outpost_that(view, does) {
    if view.outpost_surcharge == () {
        return ();
    }
    for template in view.outpost_templates {
        let first = template.levels[0];
        let done = first.outpost[does];
        if done != () && done != false {
            first.cost = adjusted(first.cost, view.outpost_surcharge, #{});
            return #{ id: template.id, level: first, range: first.outpost.supply };
        }
    }
    ()
}

// Two buildings as one, the first of use only for the second: what they cost and take together, for
// what the second makes.
fn together(first, second) {
    #{
        cost: adjusted(first.cost, second.cost, #{}),
        maintenance: adjusted(first.maintenance, second.maintenance, #{}),
        production: second.production,
        housing: second.housing
    }
}

// How many half points it takes to get to one of `goals` from the tiles around them, up to `most` whole
// ones: by tile, over ground it knows and along the roads there are. Supply gets `over_mountains`; a unit
// does not, and only gets next to a goal that is one.
fn half_points_to(view, goals, most, over_mountains) {
    let halves = #{};
    // the tiles found so far, by the half points it takes from them
    let rings = [];
    for ring in 0..=2 * most {
        rings.push([]);
    }
    for goal in goals {
        if view.entry_cost(goal) != () {
            rings[0].push(goal);
        }
    }
    for spent in 0..=2 * most {
        for tile in rings[spent] {
            if halves.contains(key(tile)) {
                continue;
            }
            halves[key(tile)] = spent;
            // to come from further, this tile has to be entered
            for next in view.neighbors(tile) {
                if halves.contains(key(next)) || view.entry_cost(next) == ()
                    || (!over_mountains && view.terrain(next) == "mountains") {
                    continue;
                }
                let from_there = spent + (2.0 * view.step_cost(next, tile)).to_int();
                if from_there <= 2 * most {
                    rings[from_there].push(next);
                }
            }
        }
    }
    halves
}

// Whether an outpost could stand on a tile, supply aside: `sites` are those that can take one now, and
// a tile out of sight may. The two rings around a settlement are left to its districts.
fn could_stand(view, sites, tile) {
    if view.visibility(tile) == "visible" && view.supplied(tile) && !sites.contains(key(tile)) {
        return false;
    }
    let deposit = view.deposit(tile);
    if view.entry_cost(tile) == () || view.owner(tile) != () || (deposit != () && deposit.level > 0) {
        return false;
    }
    for settlement in view.settlements {
        if view.distance(settlement.tile, tile) <= 2 {
            return false;
        }
    }
    true
}

// How much an outpost opening the land around `tile` would open: the levels of the deposits there.
fn riches_around(view, tile) {
    let riches = 0;
    for next in view.neighbors(tile) {
        let deposit = view.deposit(next);
        if deposit != () && view.owner(next) == () {
            riches += deposit.level;
        }
    }
    riches
}

// How far a tile is from its supply, at the least: `()` without any.
fn distance_to_supply(view, tile) {
    let least = ();
    for supplied in view.supply {
        let distance = view.distance(supplied, tile);
        if least == () || distance < least {
            least = distance;
        }
    }
    least
}

// Where to build an outpost to get to a deposit of `resource` beyond its land: next to the richest within
// supply, or else where one carrying supply `range` points further brings it to the closest. Returns
// the `tile`, whether the outpost there is to `carry` supply on, and whether the tile is `in_sight`, as
// an order needs it to be; or `()` when there is none.
fn way_to(view, resource, range) {
    let sites = #{};
    for tile in view.outpost_sites {
        sites[key(tile)] = true;
    }
    let best = ();
    let best_worth = 0;
    // the tiles out of supply next to each of the others
    let beyond = [];
    for deposit in view.deposits {
        if deposit.resource != resource || deposit.level == 0 || view.owner(deposit.tile) != () {
            continue;
        }
        let around = [];
        for tile in view.neighbors(deposit.tile) {
            if !could_stand(view, sites, tile) {
                continue;
            }
            if !view.supplied(tile) {
                around.push(tile);
                continue;
            }
            let worth = 100 * deposit.level + riches_around(view, tile);
            if best == () || worth > best_worth {
                best = tile;
                best_worth = worth;
            }
        }
        if !around.is_empty() {
            beyond.push(#{ deposit: deposit.tile, around: around });
        }
    }
    if best != () {
        return #{ tile: best, carry: false, in_sight: sites.contains(key(best)) };
    }
    if range == () {
        return ();
    }
    let fewest = 0;
    for goal in beyond {
        // too far even over flat ground: its roads go no further than its supply does
        let distance = distance_to_supply(view, goal.deposit);
        if distance == () || distance > range + 1 {
            continue;
        }
        let halves = half_points_to(view, goal.around, range, true);
        for tile in view.supply {
            let left = halves[key(tile)];
            if left != () && (best == () || left < fewest) && could_stand(view, sites, tile) {
                best = tile;
                fewest = left;
            }
        }
    }
    if best == () {
        return ();
    }
    #{ tile: best, carry: true, in_sight: sites.contains(key(best)) }
}

// What it takes to get `extractor` a deposit beyond its land: the outpost to build for it, where - as
// `way_to` tells - and the `whole` of it, up to the extractor. It has the means for all of that before
// it starts: with its last metals gone into the outpost, it would never have a mine to earn more.
// `()` when it cannot be done, and when it would keep a settlement waiting longer for its next level -
// even for its people: enough of them may live there.
fn expedition(view, upkeep, extractor) {
    let opener = outpost_that(view, "opens_land");
    if opener == () {
        return ();
    }
    let carrier = outpost_that(view, "supply");
    let way = way_to(view, extractor.deposit, if carrier == () { () } else { carrier.range });
    if way == () {
        return ();
    }
    let whole = together(opener.level, extractor.levels[0]);
    let outpost = opener;
    if way.carry {
        outpost = carrier;
        whole = together(carrier.level, whole);
    }
    if is_worth_it(view, upkeep, unbuilt(), whole) {
        #{ outpost: outpost, way: way, whole: whole }
    } else {
        ()
    }
}

// The richest deposit for `extractor` on nobody's land that a district would claim, with the `whole` that
// takes, or `()`.
fn claim_for(view, upkeep, land, extractor) {
    let best = ();
    for claim in land.claims {
        if claim.deposit.resource == extractor.deposit
            && (best == () || claim.deposit.level > best.deposit.level) {
            best = claim;
        }
    }
    if best == () || land.room <= land.reserved {
        return ();
    }
    let district = unbuilt();
    district.cost = best.terms.cost;
    let whole = together(district, extractor.levels[0]);
    if is_worth_it(view, upkeep, unbuilt(), whole) {
        #{ spot: best.spot, whole: whole }
    } else {
        ()
    }
}

// Get `extractor` that deposit: lay a district out on it, which makes it its land. How that stands, as
// `provide` tells it.
fn claim(view, orders, upkeep, land, extractor) {
    let claim = claim_for(view, upkeep, land, extractor);
    if claim == () {
        return "nothing";
    }
    let prospect = prospect(view, upkeep, unbuilt(), claim.whole);
    if prospect != "ready" {
        return prospect;
    }
    orders.lay_out_district(claim.spot.settlement, claim.spot.tile);
    "ordered"
}

// What a deposit beyond its land asks for in all to get `extractor` one: the district that claims it, or
// else the outpost that opens the land beside it. `()` for none it knows of that is worth it.
fn beyond(view, upkeep, land, extractor) {
    let way = claim_for(view, upkeep, land, extractor);
    if way == () {
        way = expedition(view, upkeep, extractor);
    }
    if way == () { () } else { way.whole }
}

// Get `extractor` a deposit beyond its land: build the outpost that takes. How that stands, as `provide`
// tells it.
fn reach_out(view, orders, upkeep, extractor) {
    let expedition = expedition(view, upkeep, extractor);
    if expedition == () || !expedition.way.in_sight {
        return "nothing";
    }
    let prospect = prospect(view, upkeep, unbuilt(), expedition.whole);
    if prospect != "ready" {
        return prospect;
    }
    orders.build_outpost(expedition.outpost.id, expedition.way.tile);
    "ordered"
}

// Where it has to have a unit look before it can build an outpost it wants and has the means for: `()`
// for nowhere.
fn place_to_see(view, templates, upkeep) {
    let wanted = [];
    for settlement in view.settlements {
        for need in settlement.wants {
            wanted.push(need);
        }
        wanted.push(awaited(view, settlement, upkeep));
    }
    for building in view.buildings {
        // it goes for that one first
        let template = templates[building.template];
        if template.deposit != () && building.level < template.levels.len() {
            wanted.retain(|resource| resource != template.deposit);
        }
    }
    for template in offered(view) {
        if template.deposit == () || !wanted.contains(template.deposit) {
            continue;
        }
        let expedition = expedition(view, upkeep, template);
        if expedition != () && !expedition.way.in_sight
            && prospect(view, upkeep, unbuilt(), expedition.whole) == "ready" {
            return expedition.way.tile;
        }
    }
    ()
}

// Whether an outpost that opens the land has nothing left next to it to open it for.
fn is_done_for(view, templates, outpost) {
    if outpost.level == 0 || !templates[outpost.template].levels[outpost.level - 1].outpost.opens_land {
        return false;
    }
    for tile in view.neighbors(outpost.tile) {
        let deposit = view.deposit(tile);
        if view.owner(tile) == view.nation && deposit != ()
            && (deposit.stock > 0 || deposit.recharge > 0) {
            return false;
        }
    }
    true
}
