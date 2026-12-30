// The buildings of its land: raising them, adding to them, and doing without.
import "ai/default/beyond" as beyond;
import "ai/default/land" as land;
import "ai/default/means" as means;
import "ai/default/seats" as seats;
import "ai/default/worth" as worth;

// Raise a building it has, as far as it knows how to: extractors first, then the lowest level, then in the order they were
// built. Plants are left to `power::raise_plant`, and what its people want to `needs::settle`.
fn raise(view, orders, upkeep, templates) {
    let raisable = [];
    for building in view.buildings {
        let template = seats::template_of(templates, building);
        if means::is_plant(template) || worth::is_homely(template) || building.halted || building.switched_off
            || building.cut_off || building.level >= template.unlocked || !worth::is_of_use(view, template) {
            continue;
        }
        let levels = template.levels;
        // not for more than its deposit yields
        let more = template.deposit == ()
            || worth::gives(view, template, levels[building.level], building.tile, template.deposit)
                > worth::gives(view, template, levels[building.level - 1], building.tile, template.deposit);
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
        let template = seats::template_of(templates, building);
        let levels = template.levels;
        let current = levels[building.level - 1];
        let next = levels[building.level];
        if !means::within_means(view, upkeep, current, next)
            || !worth::is_industry_worth_it(view, upkeep, template, current, next) {
            continue;
        }
        if means::powered(view, means::power_of(next) - means::power_of(current)) {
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
        for template in seats::offered_in(view, site.settlement) {
            if template.deposit != site.deposit.resource || worth::is_homely(template)
                || (only_new && built.contains(template.id)) {
                continue;
            }
            let first = template.levels[0];
            if !means::within_means(view, upkeep, means::unbuilt(), first)
                || !worth::is_worth_it(view, upkeep, means::unbuilt(), first) {
                continue;
            }
            if means::powered(view, means::power_of(first)) {
                orders.construct_building(template.id, site.tile);
                return "ordered";
            }
            outcome = "short";
        }
    }
    outcome
}

// The industry to build, and the `settlement` to build it in: the one it has fewest of, then the one that
// earns the most - credits above all, what everything else is paid with. With `only_new`, one it has none of. `short`
// tells whether one was within its means but for electricity.
fn industry_to_build(view, upkeep, land, built, only_new) {
    let best = #{ template: (), settlement: (), short: false };
    let best_count = 0;
    let best_earned = 0;
    for settlement in view.settlements {
        if !land::has_spare_room(land, settlement.id) {
            continue;
        }
        for template in seats::offered_in(view, settlement.id) {
            if !worth::is_industry(template) || !worth::is_of_use(view, template) {
                continue;
            }
            let count = means::amount(built, template.id);
            let first = template.levels[0];
            // a district laid out for what it cannot build yet would only tie its metals down
            let whole = land::with_its_ground(view, land, first, settlement.id);
            if (only_new && count > 0) || !means::within_means(view, upkeep, means::unbuilt(), whole)
                || !worth::is_industry_worth_it(view, upkeep, template, means::unbuilt(), whole) {
                continue;
            }
            if !means::powered(view, means::power_of(first)) {
                best.short = true;
                continue;
            }
            let earned = worth::earned(first);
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
// say - or one of no use any more, and switch it on again once it no longer would.
fn rest(view, orders, upkeep, templates) {
    for building in view.buildings {
        let template = seats::template_of(templates, building);
        if !worth::is_industry(template) || building.level == 0 {
            continue;
        }
        let level = template.levels[building.level - 1];
        let worth_it = if !worth::is_of_use(view, template) {
            false
        } else if building.switched_off {
            means::powered(view, means::power_of(level)) && means::unfed(view, means::unbuilt(), level) == ()
                && worth::is_worth_it(view, upkeep, means::unbuilt(), worth::free_of_charge(level))
        } else {
            !worth::is_better_without(view, upkeep, level)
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
        if seats::template_of(templates, building).deposit == () {
            continue;
        }
        let deposit = view.deposit(building.tile);
        if deposit == () || (deposit.stock == 0 && deposit.recharge == 0) {
            orders.demolish_building(building.id);
            return true;
        }
    }
    for outpost in view.outposts {
        if beyond::is_done_for(view, templates, outpost) {
            orders.demolish_building(outpost.id);
            return true;
        }
    }
    false
}
