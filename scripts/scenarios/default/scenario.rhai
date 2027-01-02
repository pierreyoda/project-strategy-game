// The default scenario: what a new game starts with when nothing else is chosen.
//
// It is run once, with the `scenario` handle everything is defined through: each file next to it has a `define` that
// is handed it, and so do those of `events`. A game lists the templates in the order they are defined. A template's `type` defaults to its `id`; a
// building level's `sprite` to `{type}_{level}`, the naming the client's art follows.
//
// The game then calls the functions below by their names, and those of this file alone.
import "common/map" as map;
import "scenarios/default/buildings" as buildings;
import "scenarios/default/combat" as combat;
import "scenarios/default/conquest" as conquest;
import "scenarios/default/cultures" as cultures;
import "scenarios/default/divisions" as divisions;
import "scenarios/default/events/events" as events;
import "scenarios/default/experience" as experience;
import "scenarios/default/leaders" as leaders;
import "scenarios/default/market" as market;
import "scenarios/default/outposts" as outposts;
import "scenarios/default/people" as people;
import "scenarios/default/raiders" as raiders;
import "scenarios/default/research" as research;
import "scenarios/default/roads" as roads;
import "scenarios/default/settlements" as settlements;

buildings::define(scenario);
combat::define(scenario);
cultures::define(scenario);
divisions::define(scenario);
events::define(scenario);
experience::define(scenario);
leaders::define(scenario);
market::define(scenario);
outposts::define(scenario);
people::define(scenario);
raiders::define(scenario);
research::define(scenario);
roads::define(scenario);
settlements::define(scenario);

// What a settlement's next district costs and takes.
fn district(settlement) {
    settlements::district(settlement)
}

// What a nation's next outpost costs on top of its template's price.
fn outpost(nation) {
    outposts::outpost(nation)
}

// What becomes of a settlement a rival takes.
fn captured(settlement) {
    conquest::captured(settlement)
}

// The strength a lair of raiders gathers in a turn.
fn threat(lair) {
    raiders::threat(lair)
}

// What becomes of a settlement raiders enter.
fn sacked(settlement) {
    raiders::sacked(settlement)
}

// What a division learns from something it did.
fn earned(division, deed) {
    experience::earned(division, deed)
}

// The experience a division is left with once one of its companies is replaced.
fn reinforced(division) {
    experience::reinforced(division)
}

// Who lives in a slot, counting from 0: the local player's is the first. The electricity of its
// income is what it has every turn without a plant; it holds none in its stockpile. Its capital is named
// out of its culture, unless a `capital` here says what it is called.
fn nation(slot) {
    #{
        definition: `nation_${slot}`,
        name: `Nation ${slot + 1}`,
        // TODO: placeholder: a few turns short of what a colony takes
        population: 800,
        // the small arms: enough for a first infantry division, before any factory
        stockpile: #{ credits: 1000, water: 20, food: 20, metals: 1000, small_arms: 3000, vehicles: 0 },
        // the credits: 6 of them go to the divisions it starts with
        income: #{ credits: 16, water: 4, food: 4, electricity: 4, metals: 2 }
    }
}

// The units a slot starts with, and where each stands: `at` counts from the capital, wherever the planet has
// it, and so does all that `view` is asked. `axial(0, 0)` is the capital itself, and the six tiles around it are
//
//     north-west axial(0, -1)   north-east axial(1, -1)
//     west       axial(-1, 0)   east       axial(1, 0)
//     south-west axial(-1, 1)   south-east axial(0, 1)
//
// Further out, they add up: two tiles east and one south-east is `axial(2, 1)`. A unit that cannot stand
// there - water, mountains, a tile taken - starts on the nearest tile it can walk to from the capital.
fn starting_units(slot, view, rng) {
    let capital = axial(0, 0);
    // for the scout, land it can drive onto, or the capital when there is none around
    let beside = map::random_neighbor(view, capital, rng, |tile| {
        view.entry_cost(tile) != () && view.terrain(tile) != "mountains"
    });
    [
        // someone in the capital from the first turn, or a lone scout takes it. Listed first, it is the one that
        // stays there when the scout has nowhere else to go
        #{ unit: "infantry_division", at: capital },
        #{ unit: "recon_division", at: beside ?? capital }
    ]
}
