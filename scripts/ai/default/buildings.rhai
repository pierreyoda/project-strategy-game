// The buildings of its land: raising them, adding to them, and doing without.

// Raise a building it has: extractors first, then the lowest level, then in the order they were
// built. Plants are left to `raise_plant`, and what its people want to `settle`.
fn raise(view, orders, upkeep, templates) {
    let raisable = [];
    for building in view.buildings {
        let template = template_of(templates, building);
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
        let levels = template_of(templates, building).levels;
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
        for template in view.templates_of(site.settlement) {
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

// The industry to build, and the `settlement` to build it in: the one it has fewest of, then the one that
// earns the most credits - what everything else is paid with. With `only_new`, one it has none of. `short`
// tells whether one was within its means but for electricity.
fn industry_to_build(view, upkeep, land, built, only_new) {
    let best = #{ template: (), settlement: (), short: false };
    let best_count = 0;
    let best_earned = 0;
    for settlement in view.settlements {
        if !has_spare_room(land, settlement.id) {
            continue;
        }
        for template in view.templates_of(settlement.id) {
            if !is_industry(template) {
                continue;
            }
            let count = amount(built, template.id);
            let first = template.levels[0];
            // a district laid out for what it cannot build yet would only tie its metals down
            let whole = with_its_ground(view, land, first, settlement.id);
            if (only_new && count > 0) || !within_means(view, upkeep, unbuilt(), whole)
                || !is_worth_it(view, upkeep, unbuilt(), whole) {
                continue;
            }
            if !powered(view, power_of(first)) {
                best.short = true;
                continue;
            }
            let earned = amount(first.production, "credits") - amount(first.maintenance, "credits");
            if best.template == () || count < best_count || (count == best_count && earned > best_earned) {
                best.template = template;
                best.settlement = settlement.id;
                best_count = count;
                best_earned = earned;
            }
        }
    }
    best
}

// Switch off an industry a next level would come sooner without - one that uses up the metals it takes,
// say - and switch it on again once it no longer would.
fn rest(view, orders, upkeep, templates) {
    for building in view.buildings {
        let template = template_of(templates, building);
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
        if template_of(templates, building).deposit == () {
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
