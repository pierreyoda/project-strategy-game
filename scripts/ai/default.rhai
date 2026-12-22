// The default AI: it keeps an economy going, and scouts with every unit it has.
//
// Each turn, in this order:
// - the economy, one works at a time - a district being laid out is works too. It starts with one of
//   each: an extractor on a deposit of its own land, then each building a district takes, what earns
//   it the most credits first. It then raises what it has - extractors first, then the lowest level -
//   or failing that builds another extractor, or the district building it has fewest of. Never what
//   would leave it without `reserve_turns()` turns of its upkeep in hand once paid for, nor what its
//   income would not feed, nor what there would not be enough electricity to run.
//   Power plants wait until something it could have ordered lacked electricity, or until there is
//   nothing else to build: it then raises or builds the one that adds the most.
//   With no district free for what it wants, it lays one out next to a settlement, off the deposits
//   it can extract.
// - scouting: every unit walks to the reachable tile bordering the most ground its nation has never
//   seen, ties drawn at random. No two units head for - or through - the same tile in a turn: the
//   second order would be refused, since the first unit stands there by the time it is judged.
//
// It founds no settlement: what land it builds on is the land it has.

fn plan(view, orders, rng) {
    economy(view, orders, rng);
    scout(view, orders, rng);
}

// ---- the economy ---------------------------------------------------------------------------

// The turns of upkeep a nation keeps in hand, whatever it orders.
fn reserve_turns() {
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

// What every building it has pays per turn, at the level it works at.
fn upkeep(view, templates) {
    let total = #{};
    for building in view.buildings {
        if building.level == 0 {
            continue;
        }
        let level = templates[building.template].levels[building.level - 1];
        total = adjusted(total, level.maintenance, #{});
    }
    total
}

// Whether it can pay `cost` and still hold `reserve_turns()` turns of `upkeep` - its upkeep with
// whatever the order adds to it. Electricity is not held but drawn: `powered` answers for it.
fn affordable(stockpile, cost, upkeep) {
    for resource in cost.keys() + upkeep.keys() {
        if resource == "electricity" {
            continue;
        }
        let left = amount(stockpile, resource) - amount(cost, resource);
        if left < reserve_turns() * amount(upkeep, resource) {
            return false;
        }
    }
    true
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
    #{ maintenance: #{}, production: #{} }
}

// Whether its income covers what `next` runs on beyond what `current` already does: a plant without
// oil is no plant. Credits are left to the reserve, and electricity to `powered`.
fn fed(income, current, next) {
    for resource in next.maintenance.keys() {
        if resource == "credits" || resource == "electricity" {
            continue;
        }
        let more = amount(next.maintenance, resource) - amount(current.maintenance, resource);
        if more > 0 && amount(income, resource) < more {
            return false;
        }
    }
    true
}

// Whether it can take a building from `current` to `next`, electricity aside: pay for it, keep it up
// and feed it.
fn within_means(view, upkeep, current, next) {
    fed(view.income, current, next)
        && affordable(view.stockpile, next.cost, adjusted(upkeep, next.maintenance, current.maintenance))
}

// What comes of looking for something to order: the order it gave, or how it falls short.
// - "ordered": it is done for the turn;
// - "short": something was within its means but for electricity;
// - "nothing": nothing is within its means.

// Raise a building it has: extractors first, then the lowest level, then in the order they were
// built. Plants are left to `raise_plant`.
fn raise(view, orders, upkeep, templates) {
    let raisable = [];
    for building in view.buildings {
        let template = templates[building.template];
        if is_plant(template) || building.halted || building.level >= template.levels.len() {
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
        if !within_means(view, upkeep, current, next) {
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
            if template.deposit != site.deposit.resource || (only_new && built.contains(template.id)) {
                continue;
            }
            let first = template.levels[0];
            if !within_means(view, upkeep, unbuilt(), first) {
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

// What a district takes that is no plant: a workshop, say.
fn industries(view) {
    let industries = [];
    for template in view.templates {
        if template.deposit == () && !is_plant(template) {
            industries.push(template);
        }
    }
    industries
}

// The industry to build: the one it has fewest of, then the one that earns the most credits - what
// everything else is paid with. With `only_new`, one it has none of. `short` tells whether one was
// within its means but for electricity.
fn industry_to_build(view, upkeep, built, only_new) {
    let best = ();
    let best_count = 0;
    let best_earned = 0;
    let short = false;
    for template in industries(view) {
        let count = amount(built, template.id);
        let first = template.levels[0];
        if (only_new && count > 0) || !within_means(view, upkeep, unbuilt(), first) {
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
fn raise_plant(view, orders, upkeep, templates) {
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
        if added > most && within_means(view, upkeep, current, next) {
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

// The plant to build that gives the most electricity, or `()`.
fn plant_to_build(view, upkeep) {
    let best = ();
    let most = 0;
    for template in view.templates {
        if template.deposit != () || !is_plant(template) {
            continue;
        }
        let first = template.levels[0];
        if power_of(first) > most && within_means(view, upkeep, unbuilt(), first) {
            best = template;
            most = power_of(first);
        }
    }
    best
}

fn economy(view, orders, rng) {
    let templates = #{};
    for template in view.templates {
        templates[template.id] = template;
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
    let upkeep = upkeep(view, templates);

    // the deposits of its own land it can extract, but for those built on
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
    // the deposits it can extract, kept for its extractors
    let kept = #{};
    for tile in view.territory {
        let terrain = view.terrain(tile);
        if taken.contains(key(tile)) || terrain == "deep_water" || terrain == "shallow_water" {
            continue;
        }
        let deposit = view.deposit(tile);
        if deposit != () && deposit.level > 0 && extracted.contains(deposit.resource) {
            sites.push(#{ tile: tile, deposit: deposit });
            kept[key(tile)] = true;
        }
    }
    // the richest deposits first
    sites.sort(|first, second| second.deposit.level - first.deposit.level);

    let built = #{};
    for building in view.buildings {
        built[building.template] = amount(built, building.template) + 1;
    }
    // whether it lacks electricity: for what it has, or for something it would have ordered
    let short = view.power.balance + view.power.coming < 0;
    // what to build on a district
    let wanted = ();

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
        let extracting = extract(view, orders, upkeep, sites, built, only_new);
        if extracting == "ordered" {
            return;
        }
        let industry = industry_to_build(view, upkeep, built, only_new);
        wanted = industry.template;
        short = raising == "short" || extracting == "short" || industry.short;
    }
    if wanted == () && (short || industries(view).is_empty()) {
        if raise_plant(view, orders, upkeep, templates) {
            return;
        }
        wanted = plant_to_build(view, upkeep);
    }
    if wanted == () {
        return;
    }

    // on a district laid out and free
    let districted = #{};
    let free = [];
    for settlement in view.settlements {
        for district in settlement.districts {
            districted[key(district.tile)] = true;
            if !taken.contains(key(district.tile)) && !kept.contains(key(district.tile)) {
                free.push(district.tile);
            }
        }
    }
    if !free.is_empty() {
        orders.construct_building(wanted.id, free[rng.range(0, free.len())]);
        return;
    }

    // no district to build on: lay one out on its land next to a settlement - a district has no
    // upkeep of its own, so its cost is all it asks
    for settlement in view.settlements {
        let terms = settlement.district_terms;
        if terms == () || !affordable(view.stockpile, terms.cost, upkeep) {
            continue;
        }
        let spots = [];
        for tile in view.territory {
            let terrain = view.terrain(tile);
            let at = key(tile);
            if view.distance(settlement.tile, tile) == 1 && !taken.contains(at)
                && !districted.contains(at) && !kept.contains(at)
                && terrain != "deep_water" && terrain != "shallow_water" {
                spots.push(tile);
            }
        }
        if !spots.is_empty() {
            orders.lay_out_district(settlement.id, spots[rng.range(0, spots.len())]);
            return;
        }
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
