// What it buys and sells at the market: metals, when that brings its settlement's next level within reach.
import "ai/default/means" as means;
import "ai/default/worth" as worth;

// The lots it wonders about trading at once. The more there are, the dearer the last one is to buy and the less it
// sells for, so that the best is seldom far from one of these.
fn deals() {
    [1, 2, 3, 4, 6, 8, 10, 13, 16, 20, 25, 30, 40, 50]
}

// Buy or sell the metals that bring the next level of one of its settlements closest, if any does by a turn at
// least and that is within the turns it saves up for: any earlier, it would spend on metals the credits of its
// first mine. It keeps its reserve of what it gives away, as it does with whatever it orders.
fn trade(view, orders, upkeep) {
    if view.market == () || view.market.metals == () {
        return;
    }
    for settlement in view.settlements {
        if settlement.next_level == () || settlement.works != () || settlement.people == 0 {
            continue;
        }
        let soonest = worth::turns_to_raise(view, settlement, upkeep, #{}, means::unbuilt(), means::unbuilt());
        let best = ();
        for way in [1, -1] {
            for lots in deals() {
                let deal = #{ metals: way * lots };
                let cost = view.quote(deal);
                // too much for what it holds: more would be too
                if cost == () || !leaves_reserve(view, cost, upkeep) {
                    break;
                }
                let turns = worth::turns_to_raise(view, settlement, upkeep, cost, means::unbuilt(), means::unbuilt());
                if turns < soonest && turns <= means::patience() {
                    soonest = turns;
                    best = deal;
                }
            }
        }
        if best != () {
            orders.trade(best);
            return;
        }
    }
}

// Whether a deal leaves it the turns of `upkeep` it keeps in hand, of what it gives away for it: what the deal
// brings may still be short of them.
fn leaves_reserve(view, cost, upkeep) {
    for resource in cost.keys() {
        if cost[resource] > 0 && means::held(view, resource)
            < cost[resource] + means::reserve_turns() * means::amount(upkeep, resource) {
            return false;
        }
    }
    true
}
