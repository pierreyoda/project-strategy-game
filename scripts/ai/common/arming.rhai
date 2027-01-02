// Its army: which division to have next, and how to come by its equipment. It only says what it wants, a thing at a
// time; paying for it is the economy's business.
import "ai/common/lines" as lines;
import "ai/common/sites" as sites;
import "ai/common/weights" as weights;
import "ai/common/works" as works;

// What it wants next for its army, `()` when it has all it wants or cannot raise any yet:
// - `#{ kind: "replace", unit, cost }`, a company one of its divisions lost;
// - `#{ kind: "raise", settlement, template, cost }`, a division, and `settlement` is `()` until one can raise it;
// - `#{ kind: "outpost", template, tile, cost }`, the fort a factory goes with, or what carries supply to its `goal`;
// - `#{ kind: "road", path, cost }`, for that too;
// - `#{ kind: "feed", resource, cost }`, what its economy has to make more of before what carries supply could run;
// - `#{ kind: "beside", template, tile, cost }`, the factory.
// `pressed` when more could come for it than it has to hold its own: it then raises all the divisions it can.
//
// Whole divisions come first, then as many as its goal takes, armed the cheapest way, and only then the way there: a line
// nobody holds is a rival's. It is built sooner only when nobody can be raised for now.
fn next(view, pressed, goal) {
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
    let line = if goal == () || pressed { () } else { lines::next(view, goal) };
    if missing <= 0 || seats.is_empty() || (line != () && goal.strength >= goal.needs) {
        return line;
    }
    let best = best_division(view);
    if best == () {
        return line;
    }
    let kept = if pressed { weights::people_kept_pressed() } else { weights::people_kept() };
    let seat = seat_to_raise(seats, best.raised.people, kept);
    // with the equipment at hand, there is nothing to wait for
    if seat == () || !lacking(view, best.raised.cost).is_empty() {
        let factory = factory_for(view, best, missing);
        if factory != () {
            return factory;
        }
    }
    if seat == () && line != () {
        return line;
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
        if template.raised != () && template.unlocked && (least == () || upkeep < least) {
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

// The settlement to raise it: the one that has the most people to spare for it, `kept` of a hundred it houses staying, or
// most of those that live there: one that has just grown has room for many more. `()` when none does.
fn seat_to_raise(seats, people, kept) {
    let best = ();
    for seat in seats {
        let stay = seat.people - people;
        let enough = stay * 100 >= seat.housing * kept || stay * 100 >= seat.people * weights::people_left();
        if seat.raising == () && seat.recruits >= people && enough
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

// Of the divisions it knows how to raise, the one that does the most for what it costs.
fn best_division(view) {
    best_of(view, view.unit_templates.filter(|template| template.unlocked))
}

// The one of some divisions that does the most for what it costs, its upkeep and the equipment it has none of included.
fn best_of(view, templates) {
    let raisable = templates.filter(|template| template.raised != ());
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
        let could = maker.unlocked > 0 && works::can_run(view, level);
        if (level.production[resource] ?? 0) > 0 && (has(view.outbuildings, maker.id) || could) {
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

// Whether something it built earns it credits. A factory waits for that: one that eats up its first metals leaves it with
// arms and nobody it can pay.
fn earns(view) {
    let earning = view.templates.filter(|template| (template.levels[0].production.credits ?? 0) > 0);
    let earning = earning.map(|template| template.id);
    view.buildings.some(|building| building.level > 0 && earning.contains(building.template))
}

// What the market asks for so much of a resource at once: more and more for each lot.
fn bill(view, resource, amount) {
    let lots = #{};
    lots[resource] = (amount + view.market[resource].lot - 1) / view.market[resource].lot;
    view.price(lots).credits
}

// The next thing to build for the equipment a division takes to be made, when that comes cheaper than buying it for
// the `missing` ones: a fort, then the factory beside it. `()` when it has one, or does without.
fn factory_for(view, division, missing) {
    if !earns(view) {
        return ();
    }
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
            if fort == () || maker.unlocked == 0 || !works::can_run(view, level) {
                continue;
            }
            let turns = division.raised.cost[resource] * missing / made;
            let building = worth(view, level.cost) + turns * worth(view, level.maintenance);
            if forts.is_empty() {
                building += worth(view, fort.levels[0].cost) + worth(view, view.outpost_surcharge ?? #{});
            }
            let stock = view.stockpile[resource] ?? 0;
            let each = division.raised.cost[resource];
            let needed = each * missing - stock;
            if needed <= 0 || is_sold(view, resource, each - stock)
                && bill(view, resource, each) * needed / each <= building {
                continue;
            }
            if forts.is_empty() {
                if fort.unlocked == 0 {
                    continue;
                }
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

// Whether raiders are after it: they are on their way, or it saw some lately.
fn is_raided(view) {
    !view.raids.is_empty() || view.sightings.some(|unit| unit.raider)
}

// What its economy has to bring in for a factory of its own to run, one resource at a time: `()` when it has one, when
// nothing is missing, and when it wants no more divisions.
fn to_feed(view) {
    let best = best_division(view);
    if best == () || !earns(view) || wanted(view, false) <= size(view) {
        return ();
    }
    for resource in best.raised.cost.keys() {
        for maker in view.outbuilding_templates {
            if (maker.levels[0].production[resource] ?? 0) > 0 {
                return if has(view.outbuildings, maker.id) || maker.unlocked == 0 { () } else { works::lacks(view, maker.levels[0]) };
            }
        }
    }
    ()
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
// holds it, and with room beside it for what goes with one. It may be out of sight yet.
fn fort_site(view) {
    let sites = sites::likely(view);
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
            on_the_way: 100 + weights::on_the_way() * closer,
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
