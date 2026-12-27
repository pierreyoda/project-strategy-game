// The default AI: it grows its people, keeps an economy going, and scouts with every unit it has.
//
// Each turn, in this order:
// - its settlements: it raises one as soon as enough people live there, it can pay for it and there is
//   electricity for it. When its income will soon bring what that costs, it saves up; when it will not,
//   it goes for what is missing.
// - its people: when something keeps them from growing, it builds or raises what gives it to them - a
//   farm, a pump, a habitat. The last district goes to nothing else for as long as it is to have a farm
//   or a habitat and has none; and with none left, an industry makes room.
// - what its next level waits for the longest, credits or metals: it builds or raises what makes it.
// - for either, with no deposit of what it lacks left on its land, it goes beyond: it lays a district out
//   on one a settlement grows up to, or else builds an outpost that opens the land next to one it knows of. It sends a unit ahead when it has to see the
//   place first, and when that is out of supply, it builds an outpost that carries supply there.
// - the rest of the economy. It starts with one of each: an extractor on a deposit of its own land, then
//   each industry - what else a district takes - what earns it the most credits first. It then raises
//   what it has - extractors first, then the lowest level - or failing that builds another extractor, or
//   the industry it has fewest of.
// - roads: with nothing else to build, it links the closest of its outposts and mines without one to its
//   settlement, one road at a time. Units and supply go twice as far along them. A road earns nothing
//   back, so it may keep a settlement waiting for its next level, but only by `road_delay()` turns.
// - scouting: every unit walks to the reachable tile bordering the most ground its nation has never
//   seen, ties drawn at random. No two units head for - or through - the same tile in a turn: the
//   second order would be refused, since the first unit stands there by the time it is judged.
//
// It builds one works at a time, a district being laid out included; a settlement's own go on beside
// them. It never orders what would leave it without `reserve_turns()` turns of its upkeep in hand once
// paid for, nor what its income would not feed, nor what there would not be enough electricity to run.
// Power plants wait until something it wants lacks electricity, or until there is nothing else to build:
// it then raises or builds the one that adds the most.
//
// Unless its people want it, it orders nothing but roads that would have a settlement wait longer for its
// next level.
// It switches off an industry that does, and pulls down a mine that has nothing left to dig.
//
// It founds no settlement: what land it builds on is the land it has, and what its outposts open.
// It builds no fort and no observation post, nor anything beside an outpost, and raises no division: nothing
// threatens it yet.

fn plan(view, orders, rng) {
    let templates = #{};
    for template in offered(view) + view.outpost_templates {
        templates[template.id] = template;
    }
    let upkeep = upkeep(view, templates);
    economy(view, orders, rng, templates, upkeep);
    scout(view, orders, rng, place_to_see(view, templates, upkeep));
}

// The buildings it can have, for what they cost and do in its settlement, whose mayor may change that. It
// has only the one, as it founds no other.
fn offered(view) {
    if view.settlements.is_empty() {
        return view.templates;
    }
    view.templates_of(view.settlements[0].id)
}

// ---- what it can pay for ---------------------------------------------------------------------

// The turns of upkeep a nation keeps in hand, whatever it orders.
fn reserve_turns() {
    10
}

// The turns it saves up for something it wants, rather than spend on something else.
fn patience() {
    20
}

// The turns longer a road may have a settlement wait for its next level.
fn road_delay() {
    10
}

// How much of a resource a set of figures holds: none when it does not name it.
fn amount(figures, resource) {
    let value = figures[resource];
    if value == () {
        0
    } else {
        value
    }
}

// `upkeep`, with `added` paid on top of it and `removed` no longer paid.
fn adjusted(upkeep, added, removed) {
    let total = upkeep;
    for resource in added.keys() {
        total[resource] = amount(total, resource) + added[resource];
    }
    for resource in removed.keys() {
        total[resource] = amount(total, resource) - removed[resource];
    }
    total
}

// What every building it has pays per turn, at the level it works at, its outposts included; and what its
// divisions do.
fn upkeep(view, templates) {
    let total = #{};
    let divisions = #{};
    for template in view.unit_templates {
        divisions[template.id] = template.upkeep;
    }
    for unit in view.units {
        total = adjusted(total, divisions[unit.template], #{});
    }
    for building in view.buildings + view.outposts {
        if building.level == 0 || building.switched_off {
            continue;
        }
        let level = templates[building.template].levels[building.level - 1];
        total = adjusted(total, level.maintenance, #{});
    }
    total
}

// How long until it can pay `cost` and still hold `reserve_turns()` turns of `upkeep` - its upkeep with
// whatever the order adds to it: the `turns` its income takes, `()` for never, and the `resource` it
// waits for. Electricity is not held but drawn: `powered` answers for it.
fn wait_for(view, cost, upkeep) {
    let wait = #{ turns: 0, resource: () };
    for resource in cost.keys() + upkeep.keys() {
        if resource == "electricity" {
            continue;
        }
        let missing = amount(cost, resource) + reserve_turns() * amount(upkeep, resource)
            - amount(view.stockpile, resource);
        if missing <= 0 {
            continue;
        }
        let income = amount(view.income, resource);
        if income <= 0 {
            return #{ turns: (), resource: resource };
        }
        let turns = (missing + income - 1) / income;
        if turns > wait.turns {
            wait = #{ turns: turns, resource: resource };
        }
    }
    wait
}

// Whether it can pay `cost` now.
fn affordable(view, cost, upkeep) {
    wait_for(view, cost, upkeep).turns == 0
}

// What a building's level adds to its nation's electricity: below zero, what it draws.
fn power_of(level) {
    amount(level.production, "electricity") - amount(level.maintenance, "electricity")
}

// Whether there is electricity for an order adding `change` to its balance, once done.
fn powered(view, change) {
    change >= 0 || view.power.balance + view.power.coming + change >= 0
}

// Whether a building is a power plant: it gives more electricity than it draws.
fn is_plant(template) {
    power_of(template.levels[0]) > 0
}

// The level of a building that is not there yet: it pays for nothing and makes nothing.
fn unbuilt() {
    #{ maintenance: #{}, production: #{}, housing: 0 }
}

// What `next` runs on beyond what `current` already does that its income does not cover, or `()`: a
// plant without oil is no plant. Credits are left to the reserve, and electricity to `powered`.
fn unfed(view, current, next) {
    for resource in next.maintenance.keys() {
        if resource == "credits" || resource == "electricity" {
            continue;
        }
        let more = amount(next.maintenance, resource) - amount(current.maintenance, resource);
        if more > 0 && amount(view.income, resource) < more {
            return resource;
        }
    }
    ()
}

// What it has to keep in hand turns of once a building goes from `current` to `next`: its `upkeep` then,
// but for what the building makes of it - a mine asks for no metals put aside.
fn to_keep(upkeep, current, next) {
    let kept = adjusted(upkeep, next.maintenance, current.maintenance);
    for resource in kept.keys() {
        let made = amount(next.production, resource) - amount(current.production, resource);
        if made > 0 && kept[resource] > 0 {
            kept[resource] = if made > kept[resource] { 0 } else { kept[resource] - made };
        }
    }
    kept
}

// Whether it can take a building from `current` to `next`, electricity aside: feed it, pay for it and
// keep it up.
fn within_means(view, upkeep, current, next) {
    unfed(view, current, next) == () && affordable(view, next.cost, to_keep(upkeep, current, next))
}

// ---- what is worth it --------------------------------------------------------------------------

// Never, in turns: further than it looks.
fn never() {
    1000
}

// The turns until a settlement can be raised to its next level: until enough people live there, as fast
// as they come now, or until its nation can pay for it, whichever is later - `cost` paid for on the way,
// and `current` turned into `next`.
fn turns_to_raise(view, settlement, upkeep, cost, current, next) {
    let goal = settlement.next_level;
    let turns = 0;
    let people = settlement.people;
    while people < goal.people && turns < never() {
        people += people * settlement.change / settlement.people;
        // a hundred turns ahead is as good as never, and so is a settlement that does not grow
        turns = if settlement.change <= 0 || turns == 100 { never() } else { turns + 1 };
    }
    for resource in goal.cost.keys() {
        let missing = goal.cost[resource] + amount(cost, resource)
            + reserve_turns() * amount(upkeep, resource) - amount(view.stockpile, resource);
        let income = amount(view.income, resource)
            + amount(next.production, resource) - amount(current.production, resource)
            - amount(next.maintenance, resource) + amount(current.maintenance, resource);
        if missing > 0 {
            let wait = if income <= 0 { never() } else { (missing + income - 1) / income };
            if wait > turns {
                turns = wait;
            }
        }
    }
    turns
}

// The turns until its settlements are raised to their next levels, one after the other, with a building's
// `level` paid for and built.
fn turns_with(view, upkeep, level) {
    let turns = 0;
    for settlement in view.settlements {
        if settlement.next_level != () && settlement.works == () && settlement.people > 0 {
            turns += turns_to_raise(view, settlement, upkeep, level.cost, unbuilt(), level);
        }
    }
    turns
}

// Whether taking a building from `current` to `next` keeps no settlement waiting longer for its next
// level: what it costs is no longer there for that, what it makes is.
fn is_worth_it(view, upkeep, current, next) {
    delays_by_at_most(view, upkeep, current, next, 0)
}

// Whether no settlement waits more than `turns` longer for its next level, for the same.
fn delays_by_at_most(view, upkeep, current, next, turns) {
    for settlement in view.settlements {
        if settlement.next_level == () || settlement.works != () || settlement.people == 0 {
            continue;
        }
        let before = turns_to_raise(view, settlement, upkeep, #{}, current, current);
        if turns_to_raise(view, settlement, upkeep, next.cost, current, next) > before + turns {
            return false;
        }
    }
    true
}

// Whether a settlement would be raised to its next level sooner without what a building's `level` makes
// and uses.
fn is_better_without(view, upkeep, level) {
    for settlement in view.settlements {
        if settlement.next_level == () || settlement.works != () || settlement.people == 0 {
            continue;
        }
        let as_it_is = turns_to_raise(view, settlement, upkeep, #{}, level, level);
        if turns_to_raise(view, settlement, upkeep, #{}, level, unbuilt()) < as_it_is {
            return true;
        }
    }
    false
}

// A level that is paid for already.
fn free_of_charge(level) {
    #{ cost: #{}, maintenance: level.maintenance, production: level.production }
}

// ---- what gives what -------------------------------------------------------------------------

// What a level of a building on `tile` gives of a resource, or of "housing". A deposit that springs
// back yields no more than it does, whatever is built on it.
fn gives(view, template, level, tile, what) {
    if what == "housing" {
        return level.housing;
    }
    let made = amount(level.production, what);
    if made > 0 && template.deposit == what {
        let deposit = view.deposit(tile);
        if deposit != () && deposit.recharge > 0 && deposit.recharge < made {
            return deposit.recharge;
        }
    }
    made
}

// Whether a building is there for its people: a farm, a pump or a habitat, say. It builds and raises
// those when they are wanted, and only then.
fn is_homely(template) {
    let first = template.levels[0];
    first.housing > 0 || amount(first.production, "food") > 0 || amount(first.production, "water") > 0
}

// Whether a building is an industry: what a district takes for its nation's sake, but for a plant.
fn is_industry(template) {
    template.deposit == () && !is_plant(template) && !is_homely(template)
}

// ---- where it can build ----------------------------------------------------------------------

// The land it can build on:
// - `sites`, the deposits it can extract, the richest first;
// - `free`, the districts laid out with nothing on them, by settlement;
// - `open`, the tiles a settlement could lay its next one out on, by settlement;
// - `claims`, the deposits on nobody's land it would claim by laying one out on them, by settlement;
// - `room`, how many more buildings its districts can take in all, those to lay out included;
// - `reserved`, how many of those are kept for what its people will want and it has none of yet;
// - `cramped`, whether some settlement's districts could never house enough people for its next level.
fn land_of(view, templates) {
    let extracted = #{};
    for template in offered(view) {
        if template.deposit != () {
            extracted[template.deposit] = true;
        }
    }
    let taken = #{};
    for building in view.buildings + view.outposts {
        taken[key(building.tile)] = true;
    }
    // a settlement's own tile is left to the settlement
    for settlement in view.settlements {
        taken[key(settlement.tile)] = true;
    }
    let sites = [];
    // the tiles a district can be laid out on
    let plain = #{};
    for tile in view.territory {
        let terrain = view.terrain(tile);
        if taken.contains(key(tile)) || terrain == "deep_water" || terrain == "shallow_water" {
            continue;
        }
        let deposit = view.deposit(tile);
        if deposit != () && deposit.level > 0 && extracted.contains(deposit.resource) {
            sites.push(#{ tile: tile, deposit: deposit });
        }
        plain[key(tile)] = true;
    }
    sites.sort(|first, second| second.deposit.level - first.deposit.level);
    // but for the richest deposit of each resource, kept for its extractor
    let kept = #{};
    let apart = #{};
    for site in sites {
        if !kept.contains(site.deposit.resource) {
            kept[site.deposit.resource] = true;
            apart[key(site.tile)] = true;
            plain.remove(key(site.tile));
        }
    }

    let free = [];
    let open = [];
    let claims = [];
    let room = 0;
    let cramped = false;
    for settlement in view.settlements {
        for district in settlement.districts {
            if plain.contains(key(district.tile)) {
                free.push(#{ settlement: settlement.id, tile: district.tile });
                room += 1;
                plain.remove(key(district.tile));
            }
        }
    }
    // settlements close enough share tiles: each counts for the first of them
    let counted = #{};
    for settlement in view.settlements {
        if settlement.district_terms != () {
            let bare = [];
            let rich = [];
            for tile in settlement.district_sites {
                if counted.contains(key(tile)) {
                    continue;
                }
                counted[key(tile)] = true;
                let spot = #{ settlement: settlement.id, tile: tile };
                let deposit = view.deposit(tile);
                let claimed = view.owner(tile) == () && deposit != () && deposit.level > 0
                    && extracted.contains(deposit.resource);
                if claimed {
                    claims.push(#{ spot: spot, deposit: deposit, terms: settlement.district_terms });
                }
                if claimed || apart.contains(key(tile)) {
                    rich.push(spot);
                } else {
                    bare.push(spot);
                }
            }
            // a deposit is left to an extractor for as long as there is other ground. Then it takes a
            // district too, which an extractor stands on as well: bare, it would keep a settlement from
            // ever growing past the tiles next to it
            let spots = if bare.is_empty() { rich } else { bare };
            open += spots;
            let most = settlement.most_districts - settlement.districts.len();
            room += if spots.len() > most { most } else { spots.len() };
        }
        let next = settlement.next_level;
        let more = settlement.level.districts.to - settlement.districts.len();
        let ground = ground_left(view, settlement, taken);
        if more > ground {
            more = ground;
        }
        cramped = cramped || next == () || settlement.housing + more * settlement.district_housing < next.people;
    }

    let has_farm = false;
    let has_habitat = false;
    for building in view.buildings {
        let first = templates[building.template].levels[0];
        has_farm = has_farm || amount(first.production, "food") > 0;
        has_habitat = has_habitat || first.housing > 0;
    }
    let reserved = 0;
    for template in offered(view) {
        let first = template.levels[0];
        if (!has_farm && amount(first.production, "food") > 0)
            || (!has_habitat && cramped && first.housing > 0) {
            reserved = 1;
        }
    }
    #{
        sites: sites, free: free, open: open, claims: claims, room: room, reserved: reserved,
        cramped: cramped
    }
}

// How many tiles of the two rings around a settlement a district could still come to, sooner or later:
// `taken` are those built on.
fn ground_left(view, settlement, taken) {
    let seen = #{};
    seen[key(settlement.tile)] = true;
    for district in settlement.districts {
        seen[key(district.tile)] = true;
    }
    let left = 0;
    for next in view.neighbors(settlement.tile) {
        for tile in [next] + view.neighbors(next) {
            if seen.contains(key(tile)) {
                continue;
            }
            seen[key(tile)] = true;
            let owner = view.owner(tile);
            if !taken.contains(key(tile)) && view.entry_cost(tile) != ()
                && (owner == () || owner == view.nation) {
                left += 1;
            }
        }
    }
    left
}

// Those of `spots` that are `settlement`'s, or all of them for `()`.
fn spots_of(spots, settlement) {
    if settlement == () {
        return spots;
    }
    let own = [];
    for spot in spots {
        if spot.settlement == settlement {
            own.push(spot);
        }
    }
    own
}

// Lay a district out around `settlement`, or any for `()`. Returns whether it did.
fn lay_out(view, orders, rng, upkeep, land, settlement) {
    for at in view.settlements {
        let spots = spots_of(land.open, at.id);
        if (settlement != () && at.id != settlement) || spots.is_empty() {
            continue;
        }
        // a district has no upkeep of its own: its cost is all it asks
        if affordable(view, at.district_terms.cost, upkeep) {
            orders.lay_out_district(at.id, spots[rng.range(0, spots.len())].tile);
            return true;
        }
    }
    false
}

// Build on a free district of `settlement`, or of any for `()`; without one, lay a district out for it.
// Returns whether it ordered either.
fn place(view, orders, rng, upkeep, land, template, settlement) {
    let free = spots_of(land.free, settlement);
    if free.is_empty() {
        return lay_out(view, orders, rng, upkeep, land, settlement);
    }
    orders.construct_building(template.id, free[rng.range(0, free.len())].tile);
    true
}

// What a building's `first` level asks on a district of `settlement`, or of any for `()`: the price of the
// district with its own, when there is none free to build it on.
fn with_its_ground(view, land, first, settlement) {
    if !spots_of(land.free, settlement).is_empty() {
        return first;
    }
    for at in view.settlements {
        if (settlement == () || at.id == settlement) && !spots_of(land.open, at.id).is_empty() {
            first.cost = adjusted(first.cost, at.district_terms.cost, #{});
            return first;
        }
    }
    first
}

// Whether the districts have room left for `settlement`, or for any for `()`.
fn has_room(land, settlement) {
    !spots_of(land.free, settlement).is_empty() || !spots_of(land.open, settlement).is_empty()
}

// Build it in place of an industry of `settlement`, or of any for `()`: the one at the lowest level,
// then the one that earns the least - none that gives `what`. Returns whether it did.
fn replace_industry(view, orders, templates, template, settlement, what) {
    let worst = ();
    let worst_level = 0;
    let worst_earned = 0;
    for building in view.buildings {
        let industry = templates[building.template];
        if !is_industry(industry) || building.level == 0
            || (settlement != () && building.settlement != settlement) {
            continue;
        }
        let level = industry.levels[building.level - 1];
        if gives(view, industry, level, building.tile, what) > 0 {
            continue;
        }
        let earned = amount(level.production, "credits") - amount(level.maintenance, "credits");
        if worst == () || building.level < worst_level
            || (building.level == worst_level && earned < worst_earned) {
            worst = building;
            worst_level = building.level;
            worst_earned = earned;
        }
    }
    if worst == () {
        return false;
    }
    orders.demolish_building(worst.id);
    orders.construct_building(template.id, worst.tile);
    true
}

// ---- beyond its land -------------------------------------------------------------------------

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
// ones: by tile, over ground it knows and along the roads there are.
fn half_points_to(view, goals, most) {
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
                if halves.contains(key(next)) || view.entry_cost(next) == () {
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
        let halves = half_points_to(view, goal.around, range);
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

// ---- what it orders --------------------------------------------------------------------------

// What comes of looking for something to order: the order it gave, or how it falls short.
// - "ordered": it is done for the turn;
// - "short": something was within its means but for electricity;
// - "saving": what it wants is a few turns of income away;
// - "nothing": nothing is within its means.

// How it stands to take a building it wants from `current` to `next`: "ready", or as above.
fn prospect(view, upkeep, current, next) {
    if !powered(view, power_of(next) - power_of(current)) {
        return "short";
    }
    let wait = wait_for(view, next.cost, to_keep(upkeep, current, next));
    if wait.turns == 0 {
        "ready"
    } else if wait.turns != () && wait.turns <= patience() {
        "saving"
    } else {
        "nothing"
    }
}

// Get more of `what` - a resource, or housing for `settlement`: raise what gives it, or else build it, on
// a district if one is left for it. For what its people want, `pressing`, it takes even one reserved,
// and an industry makes room if there is none. With no deposit of it left on its land, it goes beyond.
// What feeds it comes first, `deep` looking no further than that.
fn provide(view, orders, rng, upkeep, templates, land, pressing, what, settlement, deep) {
    // only housing is of no use to another settlement
    let at = if what == "housing" { settlement } else { () };
    let outcome = "nothing";
    let feed = ();
    for building in view.buildings {
        let template = templates[building.template];
        if building.level == 0 || building.level >= template.levels.len() || building.cut_off
            || (at != () && building.settlement != at) {
            continue;
        }
        let current = template.levels[building.level - 1];
        let next = template.levels[building.level];
        if gives(view, template, next, building.tile, what)
            <= gives(view, template, current, building.tile, what) {
            continue;
        }
        if !pressing && !is_worth_it(view, upkeep, current, next) {
            continue;
        }
        let lacking = unfed(view, current, next);
        if lacking != () {
            feed = lacking;
            continue;
        }
        let prospect = prospect(view, upkeep, current, next);
        if prospect == "ready" {
            orders.upgrade_building(building.id);
            return "ordered";
        }
        if outcome == "nothing" {
            outcome = prospect;
        }
    }
    // what it has can be raised yet: that takes no district
    if outcome != "nothing" {
        return outcome;
    }
    // an extractor it has no deposit left for, and what getting it one beyond its land would ask
    let landless = ();
    for template in offered(view) {
        if template.deposit != () && amount(template.levels[0].production, what) > 0
            && !land.sites.some(|site| site.deposit.resource == template.deposit) {
            landless = template;
        }
    }
    let beyond = if landless == () || pressing { () } else { beyond(view, upkeep, land, landless) };
    for template in offered(view) {
        let first = template.levels[0];
        let tile = ();
        if template.deposit != () {
            for site in land.sites {
                if site.deposit.resource == template.deposit && tile == () {
                    tile = site.tile;
                }
            }
            if tile == () {
                continue;
            }
        }
        if gives(view, template, first, tile, what) == 0 {
            continue;
        }
        let whole = if tile == () { with_its_ground(view, land, first, at) } else { first };
        if !pressing && !is_worth_it(view, upkeep, unbuilt(), whole) {
            continue;
        }
        // a deposit further away may well be the shorter way to its next level
        if beyond != () && tile == ()
            && turns_with(view, upkeep, beyond) < turns_with(view, upkeep, whole) {
            continue;
        }
        let lacking = unfed(view, unbuilt(), first);
        if lacking != () {
            feed = lacking;
            continue;
        }
        // what its people want for gets its district first, and the rest once there is enough for both
        let prospect = prospect(view, upkeep, unbuilt(), if pressing { first } else { whole });
        if prospect != "ready" {
            if outcome == "nothing" {
                outcome = prospect;
            }
            continue;
        }
        if tile != () {
            orders.construct_building(template.id, tile);
            return "ordered";
        }
        let placed = if has_room(land, at) && (pressing || land.room > land.reserved) {
            place(view, orders, rng, upkeep, land, template, at)
        } else {
            pressing && replace_industry(view, orders, templates, template, at, what)
        };
        if placed {
            return "ordered";
        }
    }
    if outcome == "nothing" && landless != () {
        outcome = claim(view, orders, upkeep, land, landless);
        if outcome == "nothing" {
            outcome = reach_out(view, orders, upkeep, landless);
        }
    }
    if outcome == "nothing" && feed != () && feed != what && deep {
        return provide(view, orders, rng, upkeep, templates, land, pressing, feed, settlement, false);
    }
    outcome
}

// Give its people what they want for, and save up for its settlements.
fn settle(view, orders, rng, upkeep, templates, land) {
    let outcome = "nothing";
    for settlement in view.settlements {
        let next = settlement.next_level;
        if is_due(settlement) {
            if !powered(view, next.electricity - settlement.level.electricity) {
                return "short";
            }
            let wait = wait_for(view, next.cost, upkeep);
            if wait.turns != () && wait.turns <= patience() {
                outcome = "saving";
            }
        }
        for need in settlement.wants {
            // room for as many as its next level takes is room enough: that level brings its own
            if need == "housing" && next != () && settlement.housing >= next.people {
                continue;
            }
            if need == "electricity" {
                return "short";
            }
            // a district houses people of its own, for less than a habitat
            if need == "housing" && !land.cramped && settlement.district_housing > 0
                && lay_out(view, orders, rng, upkeep, land, settlement.id) {
                return "ordered";
            }
            // enough of them live there for its next level: that comes first, unless they are leaving
            let pressing = !is_due(settlement) || settlement.change < 0;
            let provided =
                provide(view, orders, rng, upkeep, templates, land, pressing, need, settlement.id, true);
            if provided != "nothing" {
                return provided;
            }
            // the most pressing alone: until they have it, they have no use for the others
            break;
        }
    }
    outcome
}

// Whether enough people live in a settlement for its next level.
fn is_due(settlement) {
    let next = settlement.next_level;
    next != () && settlement.works == () && settlement.people >= next.people
}

// Of what a settlement's next level costs, what does not come in at all, or else what it waits the
// longest for: `()` when it waits for nothing.
fn awaited(view, settlement, upkeep) {
    let next = settlement.next_level;
    if next == () {
        return ();
    }
    let wanted = wait_for(view, next.cost, upkeep).resource;
    for resource in next.cost.keys() {
        if amount(view.income, resource) <= 0 {
            wanted = resource;
        }
    }
    wanted
}

// Get more of what its settlements' next levels wait for.
fn invest(view, orders, rng, upkeep, templates, land) {
    for settlement in view.settlements {
        let wanted = awaited(view, settlement, upkeep);
        if wanted != () {
            return provide(view, orders, rng, upkeep, templates, land, false, wanted, (), true);
        }
    }
    "nothing"
}

// Raise a building it has: extractors first, then the lowest level, then in the order they were
// built. Plants are left to `raise_plant`, and what its people want to `settle`.
fn raise(view, orders, upkeep, templates) {
    let raisable = [];
    for building in view.buildings {
        let template = templates[building.template];
        if is_plant(template) || is_homely(template) || building.halted || building.switched_off
            || building.cut_off || building.level >= template.levels.len() {
            continue;
        }
        let levels = template.levels;
        // not for more than its deposit yields
        let more = template.deposit == ()
            || gives(view, template, levels[building.level], building.tile, template.deposit)
                > gives(view, template, levels[building.level - 1], building.tile, template.deposit);
        if !more {
            continue;
        }
        let rank = if template.deposit == () { 1000 } else { 0 };
        raisable.push(#{ rank: rank + building.level, building: building });
    }
    raisable.sort(|first, second| first.rank - second.rank);
    let outcome = "nothing";
    for entry in raisable {
        let building = entry.building;
        let levels = templates[building.template].levels;
        let current = levels[building.level - 1];
        let next = levels[building.level];
        if !within_means(view, upkeep, current, next) || !is_worth_it(view, upkeep, current, next) {
            continue;
        }
        if powered(view, power_of(next) - power_of(current)) {
            orders.upgrade_building(building.id);
            return "ordered";
        }
        outcome = "short";
    }
    outcome
}

// Build an extractor on one of `sites`, the richest first - with `only_new`, one it has none of.
fn extract(view, orders, upkeep, sites, built, only_new) {
    let outcome = "nothing";
    for site in sites {
        for template in offered(view) {
            if template.deposit != site.deposit.resource || is_homely(template)
                || (only_new && built.contains(template.id)) {
                continue;
            }
            let first = template.levels[0];
            if !within_means(view, upkeep, unbuilt(), first) || !is_worth_it(view, upkeep, unbuilt(), first) {
                continue;
            }
            if powered(view, power_of(first)) {
                orders.construct_building(template.id, site.tile);
                return "ordered";
            }
            outcome = "short";
        }
    }
    outcome
}

// The industry to build: the one it has fewest of, then the one that earns the most credits - what
// everything else is paid with. With `only_new`, one it has none of. `short` tells whether one was
// within its means but for electricity.
fn industry_to_build(view, upkeep, land, built, only_new) {
    let best = ();
    let best_count = 0;
    let best_earned = 0;
    let short = false;
    for template in offered(view) {
        if !is_industry(template) {
            continue;
        }
        let count = amount(built, template.id);
        let first = template.levels[0];
        // a district laid out for what it cannot build yet would only tie its metals down
        let whole = with_its_ground(view, land, first, ());
        if (only_new && count > 0) || !within_means(view, upkeep, unbuilt(), whole)
            || !is_worth_it(view, upkeep, unbuilt(), whole) {
            continue;
        }
        if !powered(view, power_of(first)) {
            short = true;
            continue;
        }
        let earned = amount(first.production, "credits") - amount(first.maintenance, "credits");
        if best == () || count < best_count || (count == best_count && earned > best_earned) {
            best = template;
            best_count = count;
            best_earned = earned;
        }
    }
    #{ template: best, short: short }
}

// Raise the plant that adds the most electricity, if it has the means. Returns whether it did.
fn raise_plant(view, orders, upkeep, templates, pressing) {
    let best = ();
    let most = 0;
    for building in view.buildings {
        let template = templates[building.template];
        if !is_plant(template) || building.halted || building.level >= template.levels.len() {
            continue;
        }
        let current = template.levels[building.level - 1];
        let next = template.levels[building.level];
        let added = power_of(next) - power_of(current);
        if added > most && within_means(view, upkeep, current, next)
            && (pressing || is_worth_it(view, upkeep, current, next)) {
            best = building;
            most = added;
        }
    }
    if best == () {
        return false;
    }
    orders.upgrade_building(best.id);
    true
}

// Whether a plant it has can be raised yet, once it has the means.
fn can_raise_plant(view, templates) {
    for building in view.buildings {
        let template = templates[building.template];
        if is_plant(template) && building.level > 0 && building.level < template.levels.len()
            && unfed(view, template.levels[building.level - 1], template.levels[building.level]) == () {
            return true;
        }
    }
    false
}

// The plant to build that gives the most electricity, or `()`.
fn plant_to_build(view, upkeep, pressing) {
    let best = ();
    let most = 0;
    for template in offered(view) {
        if template.deposit != () || !is_plant(template) {
            continue;
        }
        let first = template.levels[0];
        if power_of(first) > most && within_means(view, upkeep, unbuilt(), first)
            && (pressing || is_worth_it(view, upkeep, unbuilt(), first)) {
            best = template;
            most = power_of(first);
        }
    }
    best
}

// Switch off an industry a next level would come sooner without - one that uses up the metals it takes,
// say - and switch it on again once it no longer would.
fn rest(view, orders, upkeep, templates) {
    for building in view.buildings {
        let template = templates[building.template];
        if !is_industry(template) || building.level == 0 {
            continue;
        }
        let level = template.levels[building.level - 1];
        let worth_it = if building.switched_off {
            powered(view, power_of(level)) && unfed(view, unbuilt(), level) == ()
                && is_worth_it(view, upkeep, unbuilt(), free_of_charge(level))
        } else {
            !is_better_without(view, upkeep, level)
        };
        if worth_it == building.switched_off {
            orders.switch_buildings([building.id], worth_it);
            return;
        }
    }
}

// Pull down an extractor that has nothing left to extract - it costs as much as ever, and its tile can
// take a district - or an outpost that opened the land for one. Returns whether there was either.
fn clear(view, orders, templates) {
    for building in view.buildings {
        if templates[building.template].deposit == () {
            continue;
        }
        let deposit = view.deposit(building.tile);
        if deposit == () || (deposit.stock == 0 && deposit.recharge == 0) {
            orders.demolish_building(building.id);
            return true;
        }
    }
    for outpost in view.outposts {
        if is_done_for(view, templates, outpost) {
            orders.demolish_building(outpost.id);
            return true;
        }
    }
    false
}

// Get more electricity: raise a plant, or else build one - in place of an industry if it takes that and
// it is `pressing`. Returns whether it ordered either.
fn power_up(view, orders, rng, upkeep, templates, land, pressing) {
    if raise_plant(view, orders, upkeep, templates, pressing) {
        return true;
    }
    let plant = plant_to_build(view, upkeep, pressing);
    if plant == () {
        return false;
    }
    if land.room > land.reserved {
        return place(view, orders, rng, upkeep, land, plant, ());
    }
    if !pressing || can_raise_plant(view, templates) {
        return false;
    }
    // even the last district: nothing would run on it without electricity
    replace_industry(view, orders, templates, plant, (), "electricity")
        || (land.room > 0 && place(view, orders, rng, upkeep, land, plant, ()))
}

// Link the closest of its outposts and mines that has no road to its settlement, once it can pay for it:
// one road at a time, and none that would keep a settlement waiting too long for its next level.
fn connect(view, orders, upkeep, templates) {
    if !view.road_works.is_empty() {
        return;
    }
    let ends = [];
    for building in view.buildings + view.outposts {
        if building.settlement != () && templates[building.template].deposit == () {
            continue;
        }
        let from = ();
        let distance = 0;
        for settlement in view.settlements {
            let away = view.distance(settlement.tile, building.tile);
            if from == () || away < distance {
                from = settlement.tile;
                distance = away;
            }
        }
        if from != () {
            ends.push(#{ from: from, to: building.tile, distance: distance });
        }
    }
    ends.sort(|first, second| first.distance - second.distance);
    for end in ends {
        let road = view.road_to(end.from, end.to);
        // no way there, or roads all along
        if road == () || road.tiles == 0 {
            continue;
        }
        let laid = unbuilt();
        laid.cost = road.cost;
        if affordable(view, road.cost, upkeep)
            && delays_by_at_most(view, upkeep, unbuilt(), laid, road_delay()) {
            orders.lay_road(road.path);
        }
        return;
    }
}

fn economy(view, orders, rng, templates, upkeep) {
    if clear(view, orders, templates) {
        return;
    }
    rest(view, orders, upkeep, templates);
    // a settlement's works go on beside the others
    for settlement in view.settlements {
        let next = settlement.next_level;
        if is_due(settlement) && powered(view, next.electricity - settlement.level.electricity)
            && affordable(view, next.cost, upkeep) {
            orders.upgrade_settlement(settlement.id);
            return;
        }
    }
    // one works at a time: a nation that builds everything at once pays for all of it at once. Those cut
    // off wait for supply, and nothing else waits for them
    for building in view.buildings + view.outposts {
        if building.works != () && !building.cut_off {
            return;
        }
    }
    for settlement in view.settlements {
        for district in settlement.districts {
            if district.works != () {
                return;
            }
        }
    }

    let land = land_of(view, templates);
    let built = #{};
    for building in view.buildings {
        built[building.template] = amount(built, building.template) + 1;
    }

    // whether it lacks electricity: for what it has, for its people, or for something it would have ordered
    let short = view.power.balance + view.power.coming < 0;
    let settling = settle(view, orders, rng, upkeep, templates, land);
    if settling == "ordered" {
        return;
    }
    let pressing = short || settling == "short";
    if pressing {
        power_up(view, orders, rng, upkeep, templates, land, true);
        return;
    }
    if settling == "saving" {
        return;
    }
    let investing = invest(view, orders, rng, upkeep, templates, land);
    if investing == "short" {
        power_up(view, orders, rng, upkeep, templates, land, false);
    }
    if investing != "nothing" {
        return;
    }

    // what to build on a district
    let wanted = ();
    let industrious = false;
    for template in offered(view) {
        industrious = industrious || is_industry(template);
    }
    // one of each first, then more of what it has
    for only_new in [true, false] {
        // short of electricity for its first of a kind, it goes for a plant rather than for more
        if short || wanted != () {
            break;
        }
        let raising = if only_new { "nothing" } else { raise(view, orders, upkeep, templates) };
        if raising == "ordered" {
            return;
        }
        let extracting = extract(view, orders, upkeep, land.sites, built, only_new);
        if extracting == "ordered" {
            return;
        }
        let industry = if land.room > land.reserved {
            industry_to_build(view, upkeep, land, built, only_new)
        } else {
            #{ template: (), short: false }
        };
        wanted = industry.template;
        short = raising == "short" || extracting == "short" || industry.short;
    }
    let ordered = if wanted != () {
        place(view, orders, rng, upkeep, land, wanted, ())
    } else if short || !industrious {
        power_up(view, orders, rng, upkeep, templates, land, false)
    } else {
        false
    };
    if !ordered {
        connect(view, orders, upkeep, templates);
    }
}

// ---- scouting ------------------------------------------------------------------------------

// The key a tile is kept under in a set of tiles.
fn key(tile) {
    `${tile.q},${tile.r}`
}

// How much never-seen ground a tile borders.
fn unexplored_around(view, tile) {
    let count = 0;
    for next in view.neighbors(tile) {
        if view.visibility(next) == "unexplored" {
            count += 1;
        }
    }
    count
}

// Whether a path goes through a tile another unit already took this turn.
fn crosses(path, claimed) {
    for step in path {
        if claimed.contains(key(step)) {
            return true;
        }
    }
    false
}

// How far a tile is from `place`: the half points it takes, or further than any of them for want of a way
// among `halves`.
fn way_left(view, halves, place, tile) {
    let left = halves[key(tile)];
    if left == () { never() + view.distance(tile, place) } else { left }
}

// The closest unit to `place` and the path that gets it closer to it, empty once it cannot: `()` when it
// has no unit.
fn send_to_see(view, place) {
    // the way around what is in between, once it is not too far
    let halves = half_points_to(view, [place], 16);
    let sent = ();
    let closest = 0;
    for unit in view.units {
        let left = way_left(view, halves, place, unit.tile);
        if sent == () || left < closest {
            sent = unit;
            closest = left;
        }
    }
    if sent == () {
        return ();
    }
    let there = ();
    for spot in view.reachable(sent.id) {
        let left = way_left(view, halves, place, spot.tile);
        if left < closest {
            there = spot.tile;
            closest = left;
        }
    }
    #{ unit: sent.id, path: if there == () { [] } else { view.path_to(sent.id, there) } }
}

// Send every unit where there is the most to discover, but for one to `place`, unless it is `()`.
fn scout(view, orders, rng, place) {
    let claimed = #{};
    let sent = if place == () { () } else { send_to_see(view, place) };
    if sent != () && !sent.path.is_empty() {
        for step in sent.path {
            claimed[key(step)] = true;
        }
        orders.move_unit(sent.unit, sent.path);
    }
    for unit in view.units {
        if sent != () && unit.id == sent.unit {
            continue;
        }
        let best = [];
        let best_score = 0;
        for spot in view.reachable(unit.id) {
            // the unit's own tile is no destination
            if spot.cost == 0 {
                continue;
            }
            let path = view.path_to(unit.id, spot.tile);
            if crosses(path, claimed) {
                continue;
            }
            let score = 1 + unexplored_around(view, spot.tile);
            if score > best_score {
                best = [path];
                best_score = score;
            } else if score == best_score {
                best.push(path);
            }
        }
        if best.is_empty() {
            continue;
        }

        let path = best[rng.range(0, best.len())];
        for step in path {
            claimed[key(step)] = true;
        }
        orders.move_unit(unit.id, path);
    }
}
