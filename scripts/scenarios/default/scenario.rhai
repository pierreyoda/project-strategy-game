// The default scenario: what a new game starts with when nothing else is chosen.
//
// Templates are defined at the top level of these files, through the `scenario` handle it is run with.
// The files run in alphabetical order, and a game lists the templates in the order they are defined. A
// template's `type` defaults to its `id`; a building level's `sprite` to `{type}_{level}`, the naming the
// client's art follows.

import "common/map" as map;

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
    // land it can drive onto, or the capital when there is none around
    let beside = map::random_neighbor(view, capital, rng, |tile| {
        view.entry_cost(tile) != () && view.terrain(tile) != "mountains"
    });
    [#{ unit: "recon_division", at: beside ?? capital }]
}
