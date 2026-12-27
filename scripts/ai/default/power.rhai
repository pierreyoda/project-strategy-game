// Its power plants.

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
