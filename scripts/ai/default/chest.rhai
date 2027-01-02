// Its war chest: what it puts aside for its army out of what it makes, for its economy to do with the rest.
import "ai/common/arming" as arming;
import "ai/common/weights" as weights;
import "ai/default/means" as means;
import "ai/default/worth" as worth;

// Have what its army wants, `wish` as `arming` tells it, once the chest holds what it takes, or put some more aside
// for it: all that is missing as soon as its settlements can do without, or else a share of what comes in. What would
// take too long to come in is bought. The chest goes back to the economy when it wants nothing. More goes to it while its
// settlements are `pressed`, or raiders are after them. Returns the tile it has to see before it can have it, once that is all there is to wait for:
// `()` for none.
fn arm(view, orders, upkeep, wish, pressed) {
    if wish == () {
        orders.remember("chest", #{});
        return ();
    }
    let chest = means::chest_of(view);
    let raided = arming::is_raided(view);
    let war_share = if pressed {
        weights::pressed_share()
    } else if raided {
        weights::raided_share()
    } else {
        weights::war_share()
    };
    let war_delay = if pressed {
        weights::pressed_delay()
    } else if wish.kind == "outpost" || wish.kind == "beside" {
        weights::works_delay()
    } else if raided {
        weights::raided_delay()
    } else {
        weights::war_delay()
    };
    // straight out of what its economy holds, when its settlements can do without that: not on a turn its economy orders
    // something, for what is left after that is for the next one to tell; nor metals when none come in, for its
    // settlements have no other way to get any more of them
    let rest = means::unbuilt();
    rest.cost = #{
        credits: means::amount(wish.cost, "credits") - means::amount(chest, "credits"),
        metals: means::amount(wish.cost, "metals") - means::amount(chest, "metals")
    };
    for resource in rest.cost.keys() {
        if rest.cost[resource] < 0 {
            rest.cost[resource] = 0;
        }
    }
    if orders.count == 0 && means::amount(view.income, "metals") > 0 && means::amount(rest.cost, "metals") > 0
        && means::affordable(view, rest.cost, upkeep)
        && worth::delays_by_at_most(view, upkeep, means::unbuilt(), rest, war_delay) {
        for resource in rest.cost.keys() {
            chest[resource] = means::amount(chest, resource) + rest.cost[resource];
        }
    }
    // what it costs in credits, and what is to be bought for it
    let price = means::amount(wish.cost, "credits");
    let lots = #{};
    let ready = true;
    let aside = #{};
    for resource in wish.cost.keys() {
        if resource == "credits" {
            continue;
        }
        // nothing but its army is for equipment: all it holds of that is for it
        let divided = resource == "metals";
        let has = if divided { means::amount(chest, resource) } else { means::amount(view.stockpile, resource) };
        let missing = wish.cost[resource] - has;
        if missing <= 0 {
            continue;
        }
        let made = means::amount(view.income, resource) * (if divided { war_share } else { 100 }) / 100;
        let sold = if view.market == () { () } else { view.market[resource] };
        if sold == () || (made > 0 && missing / made <= weights::patience()) {
            ready = false;
            aside[resource] = missing;
        } else {
            lots[resource] = (missing + sold.lot - 1) / sold.lot;
        }
    }
    if !lots.is_empty() {
        // what it comes to even while it cannot pay for it: that is what it saves up for
        let bill = view.price(lots);
        if bill == () || view.quote(lots) == () {
            ready = false;
        }
        price += means::amount(bill ?? #{}, "credits");
    }
    // its economy may have just put one up there
    let taken = wish.kind == "outpost" && orders.builds_on(wish.tile);
    if ready && !taken && means::amount(chest, "credits") >= price {
        if wish.kind == "outpost" && view.visibility(wish.tile) != "visible" {
            orders.remember("chest", chest);
            return wish.tile;
        }
        if carry_out(view, orders, wish, lots) {
            // what was put aside is spent, on the market or on the wish
            orders.remember("chest", #{});
            return ();
        }
    }
    aside["credits"] = price - means::amount(chest, "credits");
    let whole = means::unbuilt();
    whole.cost = #{ credits: means::amount(aside, "credits"), metals: means::amount(aside, "metals") };
    // not on a turn its economy orders something: what is left after that is for the next one to tell
    let at_once = orders.count == 0 && means::affordable(view, whole.cost, upkeep)
        && worth::delays_by_at_most(view, upkeep, means::unbuilt(), whole, war_delay);
    for resource in whole.cost.keys() {
        let spare = means::held(view, resource) - means::reserve_turns() * means::amount(upkeep, resource);
        let share = means::amount(view.income, resource) * war_share / 100;
        let more = if at_once { whole.cost[resource] } else { share };
        for most in [spare, whole.cost[resource]] {
            if more > most {
                more = most;
            }
        }
        if more > 0 {
            chest[resource] = means::amount(chest, resource) + more;
        }
    }
    orders.remember("chest", chest);
    ()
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
        "road" => orders.lay_road(wish.path),
        "beside" => orders.construct_building(wish.template, wish.tile),
        "plant" => orders.upgrade_building(wish.building),
        _ => throw `there is no doing "${wish.kind}"`
    }
    true
}
