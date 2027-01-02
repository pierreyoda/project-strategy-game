// The default AI: it grows its people, keeps an economy going, arms itself, and scouts with every unit it has.
//
// Each turn, in this order:
// - what happened to it: `events` answers it, before anything else counts on what it holds.
// - its settlements: it raises one as soon as enough people live there, it can pay for it and there is
//   electricity for it. When its income will soon bring what that costs, it saves up; when it will not,
//   it goes for what is missing.
// - its people: when something keeps them from growing, it builds or raises what gives it to them - a
//   farm, a pump, a habitat. The last district goes to nothing else for as long as it is to have a farm
//   or a habitat and has none; and with none left, an industry makes room.
// - what its next level waits for the longest, credits or metals: it builds or raises what makes it.
// - for either, with no deposit of what it lacks left on its land, it goes beyond: it lays a district out
//   on one a settlement grows up to, or else builds an outpost that opens the land next to one it knows
//   of. It sends a unit ahead when it has to see the place first, and when that is out of supply, it builds
//   an outpost that carries supply there.
// - the rest of the economy. It starts with one of each: an extractor on a deposit of its own land, then
//   each industry - what else a district takes - what earns it the most credits first. It then raises
//   what it has - extractors first, then the lowest level - or failing that builds another extractor, or
//   the industry it has fewest of.
// - roads: with nothing else to build, it links the closest of its outposts and mines without one to its
//   settlement, one road at a time. Units and supply go twice as far along them. A road earns nothing
//   back, so it may keep a settlement waiting for its next level, but only by `means::road_delay()` turns.
// - the market: when none of that had it order anything, it buys or sells metals if its settlement's next
//   level comes sooner for it, and soon. It uses them the turn after.
// - its army: `arming` says what it is to have next - a division, or the fort and the factory that arm it - and it
//   puts aside what that takes in a chest of its own: all at once when no settlement waits for it, or else a share of
//   what it makes. What would take too long to come in, it buys.
// - its research: `research` picks what it has the most use for, a technology ahead. What it raises and builds is what
//   it knows how to, and a laboratory is one more industry to it.
// - its divisions: `goals` says what is to be held, and `groups` who holds it. There is always one in each settlement,
//   and more come back when `threat` tells that its rivals could come for it.
// - its army is all the others: `goals` says what it goes for, `arming` and `lines` have supply brought close to it, and
//   `groups` has it gather there and go once it is strong enough. Whoever could attack anything does, when `battle` finds
//   it worth it: an attack at a time, looking at what came of it before the next.
// - scouting: `scouting` sends the best unit for it wherever there is the most to see, places it has not seen for long
//   included, away from what could attack it there: a few tiles at a time, looking again before it goes on. The others
//   do likewise, but stay where they are supplied.
//
// It builds one works at a time, a district being laid out included; a settlement's own go on beside
// them. It never orders what would leave it without `means::reserve_turns()` turns of its upkeep in hand once
// paid for, nor what its income would not feed, nor what there would not be enough electricity to run.
// Power plants wait until something it wants lacks electricity, or until there is nothing else to build:
// it then raises or builds the one that adds the most.
//
// Unless its people want it, it orders nothing but roads that would have a settlement wait longer for its
// next level.
// It switches off an industry that does, and pulls down a mine that has nothing left to dig.
//
// It founds no settlement: what land it builds on is the land it has, and what its outposts open.
// Its settlements and its people do without the other goods the market sells: it digs for them, or does without.
//
// This script only says in which order the others have their say. How it sees to its economy is written in those next to
// it, and how it wages war in those of `scripts/ai/common`, with its figures in `weights`.

import "ai/common/arming" as arming;
import "ai/common/battle" as battle;
import "ai/common/goals" as goals;
import "ai/common/groups" as groups;
import "ai/common/scouting" as scouting;
import "ai/common/threat" as threat;
import "ai/common/weights" as weights;
import "ai/common/works" as works;
import "ai/default/beyond" as beyond;
import "ai/default/chest" as chest;
import "ai/default/economy" as economy;
import "ai/default/events" as events;
import "ai/default/market" as market;
import "ai/default/means" as means;
import "ai/default/power" as power;
import "ai/default/research" as research;
import "ai/default/seats" as seats;

fn plan(view, orders, rng) {
    if events::respond(view, orders) {
        orders.look_again();
        return;
    }
    let survey = threat::survey(view);
    let roles = roles(view, survey);
    let goal = goals::to_take(view, survey, roles.army);
    orders.remember("goal", if goal == () { () } else { goal.key });
    // called again each time its units looked around, or fought: the economy has its say once
    if view.memory.prospered != view.turn {
        orders.remember("prospered", view.turn);
        prosper(view, orders, rng, goals::is_pressed(view, survey), goal);
    }
    march(view, orders, survey, roles, goal);
}

// See to its settlements, their economy and the arms for its army: above all for those while they are `pressed`, and with
// the way to its `goal`.
fn prosper(view, orders, rng, pressed, goal) {
    let templates = seats::catalogue(view);
    let upkeep = means::upkeep(view, templates);
    economy::run(view, orders, rng, templates, upkeep);
    if orders.count == 0 {
        market::trade(view, orders, upkeep);
    }
    // what its army waits for its economy to make: until then it puts nothing aside, but for a plant
    let wish = arming::next(view, pressed, goal);
    let feed = ();
    if wish != () && wish.kind == "feed" {
        feed = wish.resource;
        wish = if feed == "electricity" { power::plant_to_pay_for(view, templates) } else { () };
    }
    orders.remember("feed", feed);
    let place = chest::arm(view, orders, upkeep, wish, pressed);
    let factory = works::to_switch(view);
    if factory != () {
        orders.switch_buildings([factory.building], factory.on);
    }
    orders.remember("place", beyond::place_to_see(view, templates, upkeep) ?? place);
    research::choose(view, orders, upkeep);
}

// Who does what: `held`, the places to hold with the units each is given, the `scouts`, the `army` that goes and takes what
// is to be, and the `others`, too worn for it.
fn roles(view, survey) {
    let scouts = scouting::scouts(view.units, survey.divisions);
    let others = without(view.units, scouts);
    let held = groups::holding(view, goals::to_hold(view, survey), others, scouts, survey);
    for group in held {
        scouts = without(scouts, group.units);
        others = without(others, group.units);
    }
    let army = groups::army(others, survey);
    #{ held: held, scouts: scouts, army: army, others: without(others, army) }
}

// Have its units go where they are of use, one thing after the other: each is done with a view of what came of the last.
fn march(view, orders, survey, roles, goal) {
    if view.units.is_empty() {
        return;
    }
    let field = view.board;
    // the scouts first, for the others to know what they found
    let place = view.memory.place;
    let curiosity = scouting::curiosity(view, if place == () { [] } else { [place] });
    let ordered = orders.count;
    field = scouting::look_around(view, orders, field, roles.scouts, survey, curiosity, false);
    if orders.count > ordered {
        orders.look_again();
        return;
    }

    let duties = #{};
    for scout in roles.scouts {
        duties[`${scout.id}`] = "scout";
    }
    for group in roles.held {
        for unit in group.units {
            duties[`${unit.id}`] = "hold";
        }
    }
    let figures = weights::fights();
    let spared = threat::spared(view);
    let prizes = battle::prizes(view, figures, spared);
    let fight = #{ figures: figures, prizes: prizes, survey: survey, spared: spared, roles: duties };
    if battle::engage(view, orders, fight) {
        orders.look_again();
        return;
    }

    if goal != () {
        let campaign = groups::campaign(view, orders, field, roles.army, goal, survey);
        field = campaign.field;
        if !campaign.done || orders.count > ordered {
            // whoever it came up to, it may attack
            orders.look_again();
            return;
        }
    }
    for group in roles.held {
        field = groups::hold(view, orders, field, group, survey);
    }
    let idle = if goal == () { roles.others + roles.army } else { roles.others };
    scouting::look_around(view, orders, field, idle, survey, curiosity, true);
}

// Some units, but for those of a few others.
fn without(units, few) {
    for one in few {
        units.retain(|unit| unit.id != one.id);
    }
    units
}
