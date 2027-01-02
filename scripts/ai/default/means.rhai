// What it can pay for, feed and light.
import "ai/default/seats" as seats;

// The turns of upkeep a nation keeps in hand, whatever it orders.
fn reserve_turns() {
    10
}

// The turns it saves up for something it wants, rather than spend on something else.
fn patience() {
    20
}

// The turns longer a road may have a settlement wait for its next level.
fn road_delay() {
    10
}

// The turns longer a laboratory may: what it brings counts for no level, yet sooner or later for all of them.
// It is about how long its price takes to come in: a nation that makes that up in time has one, and one short of metals
// does without. Played out in duels, where they all are, 80 has a nation in three build one, for one town in three less.
fn laboratory_delay() {
    40
}

// How much of a resource a set of figures holds: none when it does not name it.
fn amount(figures, resource) {
    let value = figures[resource];
    if value == () {
        0
    } else {
        value
    }
}

// What it holds of a resource for its economy: all of it but what is in the chest.
fn held(view, resource) {
    amount(view.stockpile, resource) - amount(chest_of(view), resource)
}

// What is in the war chest `chest` fills: never more than there is.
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

// `upkeep`, with `added` paid on top of it and `removed` no longer paid.
fn adjusted(upkeep, added, removed) {
    let total = upkeep;
    for resource in added.keys() {
        total[resource] = amount(total, resource) + added[resource];
    }
    for resource in removed.keys() {
        total[resource] = amount(total, resource) - removed[resource];
    }
    total
}

// What every building it has pays per turn, at the level it works at, its outposts and what goes with them
// included; and what its divisions do.
fn upkeep(view, templates) {
    let total = #{};
    let divisions = #{};
    for template in view.unit_templates {
        divisions[template.id] = template.upkeep;
    }
    for unit in view.units {
        total = adjusted(total, divisions[unit.template], #{});
    }
    for building in view.buildings + view.outposts + view.outbuildings {
        if building.level == 0 || building.switched_off {
            continue;
        }
        let level = seats::template_of(templates, building).levels[building.level - 1];
        total = adjusted(total, level.maintenance, #{});
    }
    total
}

// How long until it can pay `cost` and still hold `reserve_turns()` turns of `upkeep` - its upkeep with
// whatever the order adds to it: the `turns` its income takes, `()` for never, and the `resource` it
// waits for. Electricity is not held but drawn: `powered` answers for it.
fn wait_for(view, cost, upkeep) {
    let wait = #{ turns: 0, resource: () };
    for resource in cost.keys() + upkeep.keys() {
        if resource == "electricity" {
            continue;
        }
        let missing = amount(cost, resource) + reserve_turns() * amount(upkeep, resource)
            - held(view, resource);
        if missing <= 0 {
            continue;
        }
        let income = amount(view.income, resource);
        if income <= 0 {
            return #{ turns: (), resource: resource };
        }
        let turns = (missing + income - 1) / income;
        if turns > wait.turns {
            wait = #{ turns: turns, resource: resource };
        }
    }
    wait
}

// Whether it can pay `cost` now.
fn affordable(view, cost, upkeep) {
    wait_for(view, cost, upkeep).turns == 0
}

// What a building's level adds to its nation's electricity: below zero, what it draws.
fn power_of(level) {
    amount(level.production, "electricity") - amount(level.maintenance, "electricity")
}

// Whether there is electricity for an order adding `change` to its balance, once done.
fn powered(view, change) {
    change >= 0 || view.power.balance + view.power.coming + change >= 0
}

// Whether a building is a power plant: it gives more electricity than it draws.
fn is_plant(template) {
    power_of(template.levels[0]) > 0
}

// The level of a building that is not there yet: it pays for nothing and makes nothing.
fn unbuilt() {
    #{ maintenance: #{}, production: #{}, housing: 0 }
}

// What `next` runs on beyond what `current` already does that its income does not cover, or `()`: a
// plant without oil is no plant. Credits are left to the reserve, and electricity to `powered`.
fn unfed(view, current, next) {
    for resource in next.maintenance.keys() {
        if resource == "credits" || resource == "electricity" {
            continue;
        }
        let more = amount(next.maintenance, resource) - amount(current.maintenance, resource);
        if more > 0 && amount(view.income, resource) < more {
            return resource;
        }
    }
    ()
}

// What it has to keep in hand turns of once a building goes from `current` to `next`: its `upkeep` then,
// but for what the building makes of it - a mine asks for no metals put aside.
fn to_keep(upkeep, current, next) {
    let kept = adjusted(upkeep, next.maintenance, current.maintenance);
    for resource in kept.keys() {
        let made = amount(next.production, resource) - amount(current.production, resource);
        if made > 0 && kept[resource] > 0 {
            kept[resource] = if made > kept[resource] { 0 } else { kept[resource] - made };
        }
    }
    kept
}

// Whether it can take a building from `current` to `next`, electricity aside: feed it, pay for it and
// keep it up.
fn within_means(view, upkeep, current, next) {
    unfed(view, current, next) == () && affordable(view, next.cost, to_keep(upkeep, current, next))
}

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
