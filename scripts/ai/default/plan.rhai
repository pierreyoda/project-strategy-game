// The default AI: it grows its people, keeps an economy going, and scouts with every unit it has.
//
// Each turn, in this order:
// - its settlements: it raises one as soon as enough people live there, it can pay for it and there is
//   electricity for it. When its income will soon bring what that costs, it saves up; when it will not,
//   it goes for what is missing.
// - its people: when something keeps them from growing, it builds or raises what gives it to them - a
//   farm, a pump, a habitat. The last district goes to nothing else for as long as it is to have a farm
//   or a habitat and has none; and with none left, an industry makes room.
// - what its next level waits for the longest, credits or metals: it builds or raises what makes it.
// - for either, with no deposit of what it lacks left on its land, it goes beyond: it lays a district out
//   on one a settlement grows up to, or else builds an outpost that opens the land next to one it knows of. It sends a unit ahead when it has to see the
//   place first, and when that is out of supply, it builds an outpost that carries supply there.
// - the rest of the economy. It starts with one of each: an extractor on a deposit of its own land, then
//   each industry - what else a district takes - what earns it the most credits first. It then raises
//   what it has - extractors first, then the lowest level - or failing that builds another extractor, or
//   the industry it has fewest of.
// - roads: with nothing else to build, it links the closest of its outposts and mines without one to its
//   settlement, one road at a time. Units and supply go twice as far along them. A road earns nothing
//   back, so it may keep a settlement waiting for its next level, but only by `road_delay()` turns.
// - the market: when none of that had it order anything, it buys or sells metals if its settlement's next
//   level comes sooner for it, and soon. It uses them the turn after.
// - scouting: every unit walks to the reachable tile bordering the most ground its nation has never
//   seen, ties drawn at random. No two units head for - or through - the same tile in a turn: the
//   second order would be refused, since the first unit stands there by the time it is judged.
//
// It builds one works at a time, a district being laid out included; a settlement's own go on beside
// them. It never orders what would leave it without `reserve_turns()` turns of its upkeep in hand once
// paid for, nor what its income would not feed, nor what there would not be enough electricity to run.
// Power plants wait until something it wants lacks electricity, or until there is nothing else to build:
// it then raises or builds the one that adds the most.
//
// Unless its people want it, it orders nothing but roads that would have a settlement wait longer for its
// next level.
// It switches off an industry that does, and pulls down a mine that has nothing left to dig.
//
// It founds no settlement: what land it builds on is the land it has, and what its outposts open.
// It trades no other good: what else it needs, it digs for or does without.
// It builds no fort and no observation post, nor anything beside an outpost, and raises no division: nothing
// threatens it yet.

fn plan(view, orders, rng) {
    let templates = #{};
    for template in offered(view) + view.outpost_templates {
        templates[template.id] = template;
    }
    let upkeep = upkeep(view, templates);
    economy(view, orders, rng, templates, upkeep);
    if orders.count == 0 {
        trade(view, orders, upkeep);
    }
    scout(view, orders, rng, place_to_see(view, templates, upkeep));
}

// The buildings it can have, for what they cost and do in its settlement, whose mayor may change that. It
// has only the one, as it founds no other.
fn offered(view) {
    if view.settlements.is_empty() {
        return view.templates;
    }
    view.templates_of(view.settlements[0].id)
}
