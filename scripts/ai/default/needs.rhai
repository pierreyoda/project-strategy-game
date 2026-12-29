// What its people want for, and what its settlements' next levels wait for.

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
        let template = template_of(templates, building);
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
    for seat in view.settlements {
        if at != () && seat.id != at {
            continue;
        }
        for template in view.templates_of(seat.id) {
            let first = template.levels[0];
            let tile = ();
            if template.deposit != () {
                for site in land.sites {
                    if site.deposit.resource == template.deposit && site.settlement == seat.id && tile == () {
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
            let whole = if tile == () { with_its_ground(view, land, first, seat.id) } else { first };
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
            // no industry makes room while another settlement has some
            let placed = if has_room(land, seat.id) && (pressing || has_spare_room(land, seat.id)) {
                place(view, orders, rng, upkeep, land, template, seat.id)
            } else {
                pressing && !has_room(land, at)
                    && replace_industry(view, orders, templates, template, seat.id, what)
            };
            if placed {
                return "ordered";
            }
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
            if need == "housing" && !land.rooms[`${settlement.id}`].cramped && settlement.district_housing > 0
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

// Get more of what its settlements' next levels wait for, then of what its army waits for: what would feed a supply line,
// or a factory.
fn invest(view, orders, rng, upkeep, templates, land) {
    for settlement in view.settlements {
        let wanted = awaited(view, settlement, upkeep);
        if wanted != () {
            let provided = provide(view, orders, rng, upkeep, templates, land, false, wanted, (), true);
            if provided != "nothing" {
                return provided;
            }
        }
    }
    let fed = view.memory.feed ?? arming::to_feed(view);
    if fed == () {
        "nothing"
    } else if fed == "electricity" {
        "short"
    } else {
        provide(view, orders, rng, upkeep, templates, land, false, fed, (), true)
    }
}
