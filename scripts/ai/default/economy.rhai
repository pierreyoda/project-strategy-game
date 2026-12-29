// What it orders of its economy, a turn at a time.
import "ai/default/buildings" as buildings;
import "ai/default/land" as land;
import "ai/default/means" as means;
import "ai/default/needs" as needs;
import "ai/default/power" as power;
import "ai/default/roads" as roads;
import "ai/default/seats" as seats;
import "ai/default/worth" as worth;

// Give the orders of a turn.
fn run(view, orders, rng, templates, upkeep) {
    if buildings::clear(view, orders, templates) {
        return;
    }
    buildings::rest(view, orders, upkeep, templates);
    // a settlement's works go on beside the others
    for settlement in view.settlements {
        let next = settlement.next_level;
        if needs::is_due(settlement) && means::powered(view, next.electricity - settlement.level.electricity)
            && means::affordable(view, next.cost, upkeep) {
            orders.upgrade_settlement(settlement.id);
            return;
        }
    }
    // one works at a time: a nation that builds everything at once pays for all of it at once. Those cut
    // off wait for supply, and nothing else waits for them; nor for a fort, which its army pays for
    for building in view.buildings + view.outposts {
        if building.works != () && !building.cut_off && !worth::is_fort(seats::template_of(templates, building)) {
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

    let land = land::land_of(view, templates);
    let built = #{};
    for building in view.buildings {
        built[building.template] = means::amount(built, building.template) + 1;
    }

    // whether it lacks electricity: for what it has, for its people, or for something it would have ordered
    let short = view.power.balance + view.power.coming < 0;
    let settling = needs::settle(view, orders, rng, upkeep, templates, land);
    if settling == "ordered" {
        return;
    }
    let pressing = short || settling == "short";
    if pressing {
        power::power_up(view, orders, rng, upkeep, templates, land, true);
        return;
    }
    if settling == "saving" {
        return;
    }
    let investing = needs::invest(view, orders, rng, upkeep, templates, land);
    if investing == "short" {
        power::power_up(view, orders, rng, upkeep, templates, land, false);
    }
    if investing != "nothing" {
        return;
    }

    // what to build on a district
    let wanted = ();
    let settlement = ();
    let industrious = seats::offered(view).some(|template| worth::is_industry(template));
    // one of each first, then more of what it has
    for only_new in [true, false] {
        // short of electricity for its first of a kind, it goes for a plant rather than for more
        if short || wanted != () {
            break;
        }
        let raising = if only_new { "nothing" } else { buildings::raise(view, orders, upkeep, templates) };
        if raising == "ordered" {
            return;
        }
        let extracting = buildings::extract(view, orders, upkeep, land.sites, built, only_new);
        if extracting == "ordered" {
            return;
        }
        let industry = buildings::industry_to_build(view, upkeep, land, built, only_new);
        wanted = industry.template;
        settlement = industry.settlement;
        short = raising == "short" || extracting == "short" || industry.short;
    }
    let ordered = if wanted != () {
        land::place(view, orders, rng, upkeep, land, wanted, settlement)
    } else if short || !industrious {
        power::power_up(view, orders, rng, upkeep, templates, land, false)
    } else {
        false
    };
    if !ordered {
        roads::connect(view, orders, upkeep, templates);
    }
}
