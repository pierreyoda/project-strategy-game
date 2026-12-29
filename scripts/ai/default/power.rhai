// Its power plants.
import "ai/default/land" as land;
import "ai/default/means" as means;
import "ai/default/seats" as seats;
import "ai/default/worth" as worth;

// Raise the plant that adds the most electricity, if it has the means. Returns whether it did.
fn raise_plant(view, orders, upkeep, templates, pressing) {
    let best = ();
    let most = 0;
    for building in view.buildings {
        let template = seats::template_of(templates, building);
        if !means::is_plant(template) || building.halted || building.level >= template.levels.len() {
            continue;
        }
        let current = template.levels[building.level - 1];
        let next = template.levels[building.level];
        let added = means::power_of(next) - means::power_of(current);
        if added > most && means::within_means(view, upkeep, current, next)
            && (pressing || worth::is_worth_it(view, upkeep, current, next)) {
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
        let template = seats::template_of(templates, building);
        if means::is_plant(template) && building.level > 0 && building.level < template.levels.len()
            && means::unfed(view, template.levels[building.level - 1], template.levels[building.level]) == () {
            return true;
        }
    }
    false
}

// The cheapest plant to raise, for its army to pay for when its economy has not the means:
// `#{ kind: "plant", building, cost }` as `arming` tells what it wants, `()` without any or while one is raised.
fn plant_to_pay_for(view, templates) {
    let best = ();
    for building in view.buildings {
        let template = seats::template_of(templates, building);
        if !means::is_plant(template) {
            continue;
        }
        if building.works != () {
            return ();
        }
        if building.halted || building.cut_off || building.level >= template.levels.len() {
            continue;
        }
        let next = template.levels[building.level];
        if means::unfed(view, template.levels[building.level - 1], next) == ()
            && (best == () || means::amount(next.cost, "metals") < means::amount(best.cost, "metals")) {
            best = #{ kind: "plant", building: building.id, cost: next.cost };
        }
    }
    best
}

// The plant to build in one of `settlements` that gives the most electricity, as `#{ template, settlement }`, or `()`.
fn plant_to_build(view, upkeep, pressing, settlements) {
    let best = ();
    let most = 0;
    for settlement in settlements {
        for template in view.templates_of(settlement.id) {
            if template.deposit != () || !means::is_plant(template) {
                continue;
            }
            let first = template.levels[0];
            if means::power_of(first) > most && means::within_means(view, upkeep, means::unbuilt(), first)
                && (pressing || worth::is_worth_it(view, upkeep, means::unbuilt(), first)) {
                best = #{ template: template, settlement: settlement.id };
                most = means::power_of(first);
            }
        }
    }
    best
}

// Get more electricity: raise a plant, or else build one - in place of an industry if it takes that and
// it is `pressing`. Returns whether it ordered either.
fn power_up(view, orders, rng, upkeep, templates, land, pressing) {
    if raise_plant(view, orders, upkeep, templates, pressing) {
        return true;
    }
    let roomy = view.settlements.filter(|settlement| land::has_spare_room(land, settlement.id));
    if !roomy.is_empty() {
        let plant = plant_to_build(view, upkeep, pressing, roomy);
        return plant != () && land::place(view, orders, rng, upkeep, land, plant.template, plant.settlement);
    }
    if !pressing || can_raise_plant(view, templates) {
        return false;
    }
    // even the last district: nothing would run on it without electricity
    for settlement in view.settlements {
        let plant = plant_to_build(view, upkeep, pressing, [settlement]);
        if plant != () && (land::replace_industry(view, orders, templates, plant.template, settlement.id, "electricity")
            || (land.rooms[`${settlement.id}`].left > 0
                && land::place(view, orders, rng, upkeep, land, plant.template, settlement.id))) {
            return true;
        }
    }
    false
}
