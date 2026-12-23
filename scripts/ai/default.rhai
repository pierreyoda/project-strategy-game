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
// - the rest of the economy. It starts with one of each: an extractor on a deposit of its own land, then
//   each industry - what else a district takes - what earns it the most credits first. It then raises
//   what it has - extractors first, then the lowest level - or failing that builds another extractor, or
//   the industry it has fewest of.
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
// Unless its people want it, it orders nothing that would have a settlement wait longer for its next level.
// It switches off an industry that does, and pulls down a mine that has nothing left to dig.
//
// It founds no settlement: what land it builds on is the land it has.

fn plan(view, orders, rng) {
    economy(view, orders, rng);
    scout(view, orders, rng);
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

// What every building it has pays per turn, at the level it works at.
fn upkeep(view, templates) {
    let total = #{};
    for building in view.buildings {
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

// Whether it can take a building from `current` to `next`, electricity aside: feed it, pay for it and
// keep it up.
fn within_means(view, upkeep, current, next) {
    unfed(view, current, next) == ()
        && affordable(view, next.cost, adjusted(upkeep, next.maintenance, current.maintenance))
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

// Whether taking a building from `current` to `next` keeps no settlement waiting longer for its next
// level: what it costs is no longer there for that, what it makes is.
fn is_worth_it(view, upkeep, current, next) {
    for settlement in view.settlements {
        if settlement.next_level == () || settlement.works != () || settlement.people == 0 {
            continue;
        }
        let before = turns_to_raise(view, settlement, upkeep, #{}, current, current);
        if turns_to_raise(view, settlement, upkeep, next.cost, current, next) > before {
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
// - `room`, how many more buildings its districts can take in all, those to lay out included;
// - `reserved`, how many of those are kept for what its people will want and it has none of yet;
// - `cramped`, whether some settlement's districts could never house enough people for its next level.
fn land_of(view, templates) {
    let extracted = #{};
    for template in view.templates {
        if template.deposit != () {
            extracted[template.deposit] = true;
        }
    }
    let taken = #{};
    for building in view.buildings {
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
    for site in sites {
        if !kept.contains(site.deposit.resource) {
            kept[site.deposit.resource] = true;
            plain.remove(key(site.tile));
        }
    }

    let free = [];
    let open = [];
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
    for settlement in view.settlements {
        let more = 0;
        if settlement.district_terms != () {
            for tile in view.neighbors(settlement.tile) {
                if plain.contains(key(tile)) {
                    open.push(#{ settlement: settlement.id, tile: tile });
                    more += 1;
                }
            }
            let most = settlement.level.districts - settlement.districts.len();
            if more > most {
                more = most;
            }
        }
        room += more;
        let next = settlement.next_level;
        cramped = cramped || next == () || settlement.housing + more * view.district_housing < next.people;
    }

    let has_farm = false;
    let has_habitat = false;
    for building in view.buildings {
        let first = templates[building.template].levels[0];
        has_farm = has_farm || amount(first.production, "food") > 0;
        has_habitat = has_habitat || first.housing > 0;
    }
    let reserved = 0;
    for template in view.templates {
        let first = template.levels[0];
        if (!has_farm && amount(first.production, "food") > 0)
            || (!has_habitat && cramped && first.housing > 0) {
            reserved = 1;
        }
    }
    #{ sites: sites, free: free, open: open, room: room, reserved: reserved, cramped: cramped }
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

// Lay a district out next to `settlement`, or to any for `()`. Returns whether it did.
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
    let wait = wait_for(view, next.cost, adjusted(upkeep, next.maintenance, current.maintenance));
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
// and an industry makes room if there is none. What feeds it comes first, `deep` looking no further
// than that.
fn provide(view, orders, rng, upkeep, templates, land, pressing, what, settlement, deep) {
    // only housing is of no use to another settlement
    let at = if what == "housing" { settlement } else { () };
    let outcome = "nothing";
    let feed = ();
    for building in view.buildings {
        let template = templates[building.template];
        if building.level == 0 || building.level >= template.levels.len()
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
    for template in view.templates {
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
        if !pressing && !is_worth_it(view, upkeep, unbuilt(), first) {
            continue;
        }
        let lacking = unfed(view, unbuilt(), first);
        if lacking != () {
            feed = lacking;
            continue;
        }
        let prospect = prospect(view, upkeep, unbuilt(), first);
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
            if need == "housing" && !land.cramped && view.district_housing > 0
                && lay_out(view, orders, rng, upkeep, land, settlement.id) {
                return "ordered";
            }
            let provided =
                provide(view, orders, rng, upkeep, templates, land, true, need, settlement.id, true);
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

// Get more of what its settlements' next levels cost: what does not come in at all, or else what it waits
// the longest for.
fn invest(view, orders, rng, upkeep, templates, land) {
    for settlement in view.settlements {
        let next = settlement.next_level;
        if next == () {
            continue;
        }
        let wanted = wait_for(view, next.cost, upkeep).resource;
        for resource in next.cost.keys() {
            if amount(view.income, resource) <= 0 {
                wanted = resource;
            }
        }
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
            || building.level >= template.levels.len() {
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
        for template in view.templates {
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
fn industry_to_build(view, upkeep, built, only_new) {
    let best = ();
    let best_count = 0;
    let best_earned = 0;
    let short = false;
    for template in view.templates {
        if !is_industry(template) {
            continue;
        }
        let count = amount(built, template.id);
        let first = template.levels[0];
        if (only_new && count > 0) || !within_means(view, upkeep, unbuilt(), first)
            || !is_worth_it(view, upkeep, unbuilt(), first) {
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
    for template in view.templates {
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

// Pull down an extractor that has nothing left to extract: it costs as much as ever, and its tile can
// take a district. Returns whether there was one.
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
    false
}

// Get more electricity: raise a plant, or else build one - in place of an industry if it takes that and
// it is `pressing`.
fn power_up(view, orders, rng, upkeep, templates, land, pressing) {
    if raise_plant(view, orders, upkeep, templates, pressing) {
        return;
    }
    let plant = plant_to_build(view, upkeep, pressing);
    if plant == () {
        return;
    }
    if land.room > land.reserved {
        place(view, orders, rng, upkeep, land, plant, ());
    } else if pressing && !can_raise_plant(view, templates)
        && !replace_industry(view, orders, templates, plant, (), "electricity") && land.room > 0 {
        // even the last district: nothing would run on it without electricity
        place(view, orders, rng, upkeep, land, plant, ());
    }
}

fn economy(view, orders, rng) {
    let templates = #{};
    for template in view.templates {
        templates[template.id] = template;
    }
    let upkeep = upkeep(view, templates);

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
    // one works at a time: a nation that builds everything at once pays for all of it at once
    for building in view.buildings {
        if building.works != () {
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
    for template in view.templates {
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
            industry_to_build(view, upkeep, built, only_new)
        } else {
            #{ template: (), short: false }
        };
        wanted = industry.template;
        short = raising == "short" || extracting == "short" || industry.short;
    }
    if wanted != () {
        place(view, orders, rng, upkeep, land, wanted, ());
    } else if short || !industrious {
        power_up(view, orders, rng, upkeep, templates, land, false);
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

fn scout(view, orders, rng) {
    let claimed = #{};
    for unit in view.units {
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
