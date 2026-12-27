// The default scenario: what a new game starts with when nothing else is chosen.
//
// Templates are defined at the top level of these files, through the `scenario` handle it is run with.
// The files run in alphabetical order, and a game lists the templates in the order they are defined. A
// template's `type` defaults to its `id`; a building level's `sprite` to `{type}_{level}`, the naming the
// client's art follows.

// What a slot's capital is called. A scenario with more slots than names numbers the rest.
fn capital_name(slot) {
    let names = ["Landfall", "Meridian", "Highwater", "Cinder Reach", "Northlight", "Saltmarch", "Verge", "Ironvale"];
    if slot < names.len() { names[slot] } else { `Nation ${slot + 1} capital` }
}

// Who lives in a slot, counting from 0: the local player's is the first. The electricity of its
// income is what it has every turn without a plant; it holds none in its stockpile.
fn nation(slot) {
    #{
        definition: `nation_${slot}`,
        name: `Nation ${slot + 1}`,
        capital: capital_name(slot),
        // TODO: placeholder: a few turns short of what a colony takes
        population: 800,
        // the small arms: enough for a first infantry division, before any factory
        stockpile: #{ credits: 1000, water: 1000, food: 1000, metals: 1000, small_arms: 3000 },
        // the credits: 6 of them go to the divisions it starts with
        income: #{ credits: 16, water: 4, food: 4, electricity: 4, metals: 2 }
    }
}

// What a slot starts with: placed on the capital, then on its land neighbours, nearest first.
fn starting_units(slot) {
    ["infantry_division", "motorized_division", "light_tank_division"]
}
