// Its army: which division to have next, and how to come by its equipment. It only says what it wants, a thing at a
// time; paying for it is the economy's business.
import "ai/common/weights" as weights;

// What it wants next for its army, `()` when it has all it wants or cannot raise any yet:
// - `#{ kind: "replace", unit, cost }`, a company one of its divisions lost;
// - `#{ kind: "raise", settlement, template, cost }`, a division, and `settlement` is `()` until one can raise it;
// - `#{ kind: "outpost", template, tile, cost }`, the fort a factory goes with;
// - `#{ kind: "beside", template, tile, cost }`, the factory.
// `pressed` when more could come for it than it has to hold its own: it then raises all the divisions it can.
fn next(view, pressed) {
    // the cheapest way to be stronger: the rest of the division is there already
    let worn = ();
    for unit in view.units {
        if unit.replacement != () && (worn == () || unit.strength.lost > worn.strength.lost) {
            worn = unit;
        }
    }
    if worn != () && is_obtainable(view, lacking(view, worn.replacement.cost)) {
        return #{ kind: "replace", unit: worn.id, cost: worn.replacement.cost };
    }

    let missing = wanted(view, pressed) - size(view);
    let seats = view.settlements.filter(|seat| seat.recruits != ());
    if missing <= 0 || seats.is_empty() {
        return ();
    }
    let best = best_division(view);
    if best == () {
        return ();
    }
    let kept = if pressed { weights::people_kept_pressed() } else { weights::people_kept() };
    let seat = seat_to_raise(seats, best.raised.people, kept);
    // with the equipment at hand, there is nothing to wait for
    if seat == () || !lacking(view, best.raised.cost).is_empty() {
        let works = factory_for(view, best, missing);
        if works != () {
            return works;
        }
    }
    #{ kind: "raise", template: best.id, cost: best.raised.cost, settlement: seat }
}

// How many divisions it wants in all: a garrison for each settlement and an army, as far as what it nets keeps them.
fn wanted(view, pressed) {
    let wanted = weights::garrison() * view.settlements.len() + weights::attackers();
    let paid = 0;
    let least = ();
    for template in view.unit_templates {
        let upkeep = template.upkeep.credits ?? 0;
        paid += upkeep * view.units.filter(|unit| unit.template == template.id).len();
        if template.raised != () && (least == () || upkeep < least) {
            least = upkeep;
        }
    }
    if least == () || least == 0 {
        return wanted;
    }
    // what it would net without any
    let net = (view.income.credits ?? 0) + paid;
    let share = if pressed { weights::pressed_share() } else { weights::upkeep_share() };
    let kept = net * share / 100 / least;
    // one for each settlement whatever it nets
    let kept = if kept < view.settlements.len() { view.settlements.len() } else { kept };
    if kept < wanted { kept } else { wanted }
}

// Its divisions, those being raised included, but for its scouts.
fn size(view) {
    let size = view.units.len() - weights::scouts();
    if size < 0 {
        size = 0;
    }
    size + view.settlements.filter(|seat| seat.raising != ()).len()
}

// The settlement to raise it: the one that has the most people to spare for it, `kept` of a hundred it houses staying;
// `()` when none does.
fn seat_to_raise(seats, people, kept) {
    let best = ();
    for seat in seats {
        let stay = seat.people - people;
        if seat.raising == () && seat.recruits >= people && stay * 100 >= seat.housing * kept
            && (best == () || stay > best.people - people) {
            best = seat;
        }
    }
    if best == () { () } else { best.id }
}

// What a division does in a fight, attacking and attacked.
fn power(template) {
    template.companies * (template.attack + template.defence)
}

// The division that does the most for what it costs, its upkeep and the equipment it has none of included.
fn best_division(view) {
    let raisable = view.unit_templates.filter(|template| template.raised != ());
    let best = pick(raisable, (), 0, |template| {
        let price = worth(view, lacking(view, template.raised.cost))
            + (template.raised.cost.credits ?? 0)
            + weights::turns_of_service() * (template.upkeep.credits ?? 0);
        let same = view.units.filter(|unit| unit.template == template.id).len();
        #{
            obtainable: if is_obtainable(view, lacking(view, template.raised.cost)) { 100 } else { 0 },
            power: 10000 * power(template) / (price + 1),
            mix: 100 - weights::sameness() * same
        }
    });
    if best == () { () } else { best.option }
}

// Of a cost, the equipment it does not hold: what nothing but an army is for. Credits and metals are for its
// economy to share.
fn lacking(view, cost) {
    let lacking = #{};
    for resource in cost.keys() {
        let short = cost[resource] - (view.stockpile[resource] ?? 0);
        if resource != "credits" && resource != "metals" && short > 0 {
            lacking[resource] = short;
        }
    }
    lacking
}

// Whether it can come by equipment it lacks: made by a factory of its own, built or not, or bought.
fn is_obtainable(view, lacking) {
    for resource in lacking.keys() {
        if !is_sold(view, resource, lacking[resource]) && !is_made(view, resource) {
            return false;
        }
    }
    true
}

// Whether the market sells so much of a resource: by the lot, and only what there is room for. A few arms left over
// may be too many for a whole division's to fit.
fn is_sold(view, resource, amount) {
    if view.market == () || view.market[resource] == () {
        return false;
    }
    let good = view.market[resource];
    (amount + good.lot - 1) / good.lot * good.lot <= good.room
}

// Whether a factory of its own makes it, or one could.
fn is_made(view, resource) {
    for maker in view.outbuilding_templates {
        let level = maker.levels[0];
        if (level.production[resource] ?? 0) > 0 && (has(view.outbuildings, maker.id) || can_run(view, level)) {
            return true;
        }
    }
    false
}

// Whether one of some buildings is of a template.
fn has(buildings, template) {
    buildings.some(|built| built.template == template)
}

// What so much of each resource is worth, in credits: what the market asks for it now.
fn worth(view, cost) {
    let worth = 0;
    for resource in cost.keys() {
        worth += if resource == "credits" {
            cost.credits
        } else if view.market != () && view.market[resource] != () {
            let good = view.market[resource];
            cost[resource] * good.buy / good.lot
        } else {
            cost[resource] * weights::priceless()
        };
    }
    worth
}

// The next thing to build for the equipment a division takes to be made, when that comes cheaper than buying it for
// the `missing` ones: a fort, then the factory beside it. `()` when it has one, or does without.
fn factory_for(view, division, missing) {
    for resource in division.raised.cost.keys() {
        if resource == "credits" || resource == "metals" {
            continue;
        }
        for maker in view.outbuilding_templates {
            let level = maker.levels[0];
            let made = level.production[resource] ?? 0;
            if made <= 0 {
                continue;
            }
            if has(view.outbuildings, maker.id) {
                return ();
            }
            // one to go beside, if it has none
            let fort = view.outpost_templates.find(|template| template.id == maker.beside);
            let forts = view.outposts.filter(|outpost| outpost.template == maker.beside);
            if fort == () || !can_run(view, level) {
                continue;
            }
            let turns = division.raised.cost[resource] * missing / made;
            let building = worth(view, level.cost) + turns * worth(view, level.maintenance);
            if forts.is_empty() {
                building += worth(view, fort.levels[0].cost) + worth(view, view.outpost_surcharge ?? #{});
            }
            let stock = view.stockpile[resource] ?? 0;
            let needed = #{};
            needed[resource] = division.raised.cost[resource] * missing - stock;
            if needed[resource] <= 0 || is_sold(view, resource, division.raised.cost[resource] - stock)
                && worth(view, needed) <= building {
                continue;
            }
            if forts.is_empty() {
                return outpost_wish(view, fort, fort_site(view));
            }
            let sites = view.outbuilding_sites(maker.id);
            if sites.is_empty() {
                // its fort is still being built, or has nothing free around it
                continue;
            }
            return #{ kind: "beside", template: maker.id, tile: sites[0], cost: level.cost };
        }
    }
    ()
}

// Whether what a building uses up comes in, electricity included: credits are for whoever pays to see to.
fn can_run(view, level) {
    for resource in level.maintenance.keys() {
        let used = level.maintenance[resource];
        let spare = if resource == "credits" {
            used
        } else if resource == "electricity" {
            view.power.balance + view.power.coming
        } else {
            view.income[resource] ?? 0
        };
        if spare < used {
            return false;
        }
    }
    true
}

fn outpost_wish(view, template, tile) {
    if tile == () || view.outpost_surcharge == () {
        return ();
    }
    let cost = template.levels[0].cost;
    for resource in view.outpost_surcharge.keys() {
        cost[resource] = (cost[resource] ?? 0) + view.outpost_surcharge[resource];
    }
    #{ kind: "outpost", template: template.id, tile: tile, cost: cost }
}

// Where to build a fort: close to a settlement, on the way to the rival it knows of, on ground that covers whoever
// holds it, and with room beside it for what goes with one. Only ground in sight can take one, and it is there to stay:
// it waits for some on the rival's side rather than turn its back on it.
fn fort_site(view) {
    let sites = view.outpost_sites;
    let best = pick(sites, (), 0, |tile| {
        let seat = nearest(view, view.settlements, tile);
        let rival = nearest(view, view.foreign_settlements, tile);
        let beyond = view.distance(seat.tile, tile) - weights::fort_distance();
        let closer = if rival == () { 0 } else {
            view.distance(seat.tile, rival.tile) - view.distance(tile, rival.tile)
        };
        let room = view.neighbors(tile).some(|next| sites.contains(next));
        let covered = view.terrain(tile) == "hills" || view.vegetation(tile) == "forest";
        #{
            near: 100 - weights::too_far() * (if beyond < 0 { 0 } else { beyond }),
            on_the_way: if rival != () && closer <= 0 { 0 } else { 100 + weights::on_the_way() * closer },
            ground: if covered { 100 + weights::covered() } else { 100 },
            room: if room { 100 } else { 0 }
        }
    });
    if best == () { () } else { best.option }
}

// The one of `places` closest to a tile, `()` without any.
fn nearest(view, places, tile) {
    let nearest = ();
    let least = 0;
    for place in places {
        let distance = view.distance(place.tile, tile);
        if nearest == () || distance < least {
            nearest = place;
            least = distance;
        }
    }
    nearest
}
