// What it orders of its economy, a turn at a time.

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
    // off wait for supply, and nothing else waits for them; nor for a fort, which its army pays for
    for building in view.buildings + view.outposts {
        if building.works != () && !building.cut_off && !is_fort(templates[building.template]) {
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
