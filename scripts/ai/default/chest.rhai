// Its war chest: what it puts aside for its army out of what it makes, for its economy to do with the rest.

// What it holds of a resource for its economy: all of it but what is in the chest.
fn held(view, resource) {
    amount(view.stockpile, resource) - amount(chest_of(view), resource)
}

// What is in the chest: never more than there is.
fn chest_of(view) {
    let chest = view.memory.chest ?? #{};
    for resource in chest.keys() {
        let stock = amount(view.stockpile, resource);
        if chest[resource] > stock {
            chest[resource] = stock;
        }
    }
    chest
}

// Have what its army wants, `wish` as `arming` tells it, once the chest holds what it takes, or put some more aside
// for it: all that is missing as soon as its settlements can do without, or else a share of what comes in. What would
// take too long to come in is bought. The chest goes back to the economy when it wants nothing. More goes to it while its
// settlements are `pressed`.
fn arm(view, orders, upkeep, wish, pressed) {
    if wish == () {
        orders.remember("chest", #{});
        return;
    }
    let chest = chest_of(view);
    let war_share = if pressed { weights::pressed_share() } else { weights::war_share() };
    let war_delay = if pressed { weights::pressed_delay() } else { weights::war_delay() };
    // what it costs in credits, and what is to be bought for it
    let price = amount(wish.cost, "credits");
    let lots = #{};
    let ready = true;
    let aside = #{};
    for resource in wish.cost.keys() {
        if resource == "credits" {
            continue;
        }
        // nothing but its army is for equipment: all it holds of that is for it
        let divided = resource == "metals";
        let has = if divided { amount(chest, resource) } else { amount(view.stockpile, resource) };
        let missing = wish.cost[resource] - has;
        if missing <= 0 {
            continue;
        }
        let made = amount(view.income, resource) * (if divided { war_share } else { 100 }) / 100;
        let sold = if view.market == () { () } else { view.market[resource] };
        if sold == () || (made > 0 && missing / made <= weights::patience()) {
            ready = false;
            aside[resource] = missing;
        } else {
            lots[resource] = (missing + sold.lot - 1) / sold.lot;
        }
    }
    if !lots.is_empty() {
        let quote = view.quote(lots);
        if quote == () {
            ready = false;
        } else {
            price += amount(quote, "credits");
        }
    }
    if ready && amount(chest, "credits") >= price && carry_out(view, orders, wish, lots) {
        // what was put aside is spent, on the market or on the wish
        orders.remember("chest", #{});
        return;
    }
    aside["credits"] = price - amount(chest, "credits");
    let whole = unbuilt();
    whole.cost = #{ credits: amount(aside, "credits"), metals: amount(aside, "metals") };
    // not on a turn its economy orders something: what is left after that is for the next one to tell
    let at_once = orders.count == 0 && affordable(view, whole.cost, upkeep)
        && delays_by_at_most(view, upkeep, unbuilt(), whole, war_delay);
    for resource in whole.cost.keys() {
        let spare = held(view, resource) - reserve_turns() * amount(upkeep, resource);
        let share = amount(view.income, resource) * war_share / 100;
        let more = if at_once { whole.cost[resource] } else { share };
        for most in [spare, whole.cost[resource]] {
            if more > most {
                more = most;
            }
        }
        if more > 0 {
            chest[resource] = amount(chest, resource) + more;
        }
    }
    orders.remember("chest", chest);
}

// Order it, and first buy the `lots` it takes. Returns whether it could.
fn carry_out(view, orders, wish, lots) {
    if wish.kind == "raise" && wish.settlement == () {
        return false;
    }
    if !lots.is_empty() {
        orders.trade(lots);
    }
    switch wish.kind {
        "replace" => orders.replace_company(wish.unit),
        "raise" => orders.raise_unit(wish.settlement, wish.template),
        "outpost" => orders.build_outpost(wish.template, wish.tile),
        "beside" => orders.construct_building(wish.template, wish.tile),
        _ => throw `there is no doing "${wish.kind}"`
    }
    true
}
