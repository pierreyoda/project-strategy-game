// What it answers to what happens to it: the option worth the most to it, of those it can afford.
//
// It reads what each option does as its player would be told, and adds up what that is worth by the figures below, in
// credits. So it has an answer to any event, those a scenario comes to add included.
import "ai/common/weights" as weights;
import "ai/default/means" as means;
import "ai/default/seats" as seats;

// What things are worth to it, in credits.
// TODO: first guesses, to compare with each other in duels and to tune by playing.

// A unit of what nobody sells: food and water. What its market trades is worth half way between its two prices.
fn untraded() { 4 }
// Someone who lives in one of its settlements: about what they pay in 200 turns, and the soldier they may be.
fn inhabitant() { 0.5 }
fn research_point() { 3 }
// A mayor for another: what it knows, for what it does not.
fn new_mayor() { -20 }
// What it is not told, and that there is more to come: neither good nor bad.
fn unknown() { 0 }
fn more_to_come() { 0 }
// A sack of one of its cities, in turns of those who would do it being left alone, and when they already gather for it.
// In duels, either side of raiders sacks a city every 200 turns or so.
fn sacks() { #{ a_turn: 0.005, gathering: 0.2 } }
// What goes with a sack besides what is stolen: a building, and a city set back for some time.
fn setback() { 150 }
// A percent of a figure for a turn, and a unit of it, in a settlement of a thousand people: below zero for a figure
// that is better low. One that is there for each of several resources counts for each of those moved.
fn moved(figure) {
    switch figure {
        "production" => #{ percent: 0.3, unit: 6.0 },
        "maintenance" => #{ percent: -0.2, unit: -6.0 },
        "cost" => #{ percent: -0.5, unit: -5.0 },
        "turns" => #{ percent: -0.2, unit: -5.0 },
        "taxes" => #{ percent: 0.03, unit: 0.003 },
        "meals" => #{ percent: -0.05, unit: -0.004 },
        // their units are points of percentage
        "growth" => #{ percent: 0.2, unit: 5.0 },
        "leaving" => #{ percent: -0.05, unit: -1.0 },
        "housing" => #{ percent: 0.1, unit: 0.01 },
        "electricity" => #{ percent: -0.1, unit: -10.0 },
        "supply" => #{ percent: 0.02, unit: 2.0 },
        "sight" => #{ percent: 0.02, unit: 2.0 },
        // a figure it was never told of
        _ => #{ percent: 0.0, unit: 0.0 }
    }
}

// Answer the first of those that wait, if any does: what comes of it is for the next to count on. Returns whether it did.
fn respond(view, orders) {
    let events = view.events;
    if events.is_empty() {
        return false;
    }
    let event = events[0];
    let upkeep = means::upkeep(view, seats::catalogue(view));
    let best = ();
    let most = 0.0;
    for option in event.options {
        // it keeps what it has to live on, and what is in its war chest
        if option.closed != () || !(option.cost.is_empty() || means::affordable(view, option.cost, upkeep)) {
            continue;
        }
        let worth = worth_of(view, option.does) - price_of(view, option.cost);
        if best == () || worth > most {
            best = option;
            most = worth;
        }
    }
    // there always is one that costs nothing
    orders.answer(event.event, best.id);
    true
}

fn price_of(view, cost) {
    let price = 0.0;
    for resource in cost.keys() {
        price += cost[resource] * value_of(view, resource);
    }
    price
}

// What a unit of a resource is worth to it.
fn value_of(view, resource) {
    if resource == "credits" {
        return 1.0;
    }
    let good = if view.market == () { () } else { view.market[resource] };
    if good == () { untraded() * 1.0 } else { (good.buy + good.sell) / 2.0 / good.lot }
}

// What a list of consequences is worth to it, all together.
fn worth_of(view, does) {
    let worth = 0.0;
    for consequence in does {
        worth += worth_of_one(view, consequence);
    }
    worth
}

fn worth_of_one(view, it) {
    switch it.kind {
        "gain" => it.amount * value_of(view, it.resource),
        "lose" => -it.amount * value_of(view, it.resource),
        "people" => it.change * inhabitant(),
        "effects" => worth_of_effects(view, it),
        "unit" => strength_of(view, it.template) * weights::fights().own_company,
        "companies" => it.change * weights::fights().own_company,
        "replace_mayor" => new_mayor(),
        "research" => it.points * research_point(),
        "chance" => (it.percent * worth_of(view, it.then) + (100 - it.percent) * worth_of(view, it.otherwise)) / 100.0,
        "unknown" => unknown(),
        "follow" => more_to_come(),
        "truce" => worth_of_truce(view, it),
        // "nothing", and what this script was never told of
        _ => 0
    }
}

// What moving the figures of a settlement is worth, or those of all it has, for as long as it lasts.
fn worth_of_effects(view, it) {
    let people = 0;
    for settlement in view.settlements {
        if it.settlement == () || settlement.id == it.settlement {
            people += settlement.people;
        }
    }
    let worth = 0.0;
    for effect in it.effects {
        let figure = moved(effect.figure);
        worth += effect.percent * figure.percent + effect.units * figure.unit;
    }
    worth * it.turns * people / 1000.0
}

// What raiders would take of it in the turns they leave it alone, by the chance there is of that: as much as they usually
// do, of its richest city.
fn worth_of_truce(view, it) {
    let people = 0;
    for settlement in view.settlements {
        if settlement.people > people {
            people = settlement.people;
        }
    }
    let held = view.stockpile;
    let stolen = ((held.credits ?? 0) + (held.metals ?? 0) * value_of(view, "metals")) / 4;
    let sack = stolen + people * 0.15 * inhabitant() + setback();
    let likely = it.turns * sacks().a_turn;
    if view.raids.some(|raid| raid.kind == it.raiders) {
        likely += sacks().gathering;
    }
    sack * likely
}

// How many companies a division has.
fn strength_of(view, id) {
    let template = view.unit_templates.find(|template| template.id == id);
    if template == () { 0 } else { template.companies }
}
