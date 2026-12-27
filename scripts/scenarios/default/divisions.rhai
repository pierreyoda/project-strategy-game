// The divisions, named after the client's counters. A division fights with its companies, 1 to 8: each that is
// fit counts for so much when it attacks, `attack`, and when it is attacked, `defence`. Fights suppress some and
// destroy others: see `combat.rhai`. As its nation's turn begins its suppressed companies recover, `recovery`
// of them at most, or "all" of them unless it says. `armored` ones do better on open ground, and worse
// elsewhere.
//
// `upkeep` is what one takes every turn, those a nation starts with included. It is paid last, after the
// people and the buildings; unpaid, a division gets by as one out of supply does. `raised` is what raising
// one asks of a settlement: its `people` leave and its `cost` is paid when it is ordered, then come its
// `turns`. Replacing one of its companies takes its share of both. A division without it is never raised. Its
// equipment comes out of the stock: only the factories by a fort make some, and the market sells it dearly.
// `disbanded` is what its nation has back of it, half of that here, for the companies it still has. Each
// takes three small arms for each of its people.
// TODO: first guesses, to tune by playing.
scenario.define_unit_template(#{
    id: "infantry_division", movement: 2, sight: 2,
    companies: 8, attack: 2, defence: 2, recovery: 3,
    upkeep: #{ credits: 1 },
    raised: #{ cost: #{ credits: 120, small_arms: 3000 }, people: 1000, turns: 5 },
    disbanded: #{ small_arms: 1500 }
});
scenario.define_unit_template(#{
    id: "motorized_division", movement: 4, sight: 3,
    companies: 5, attack: 4, defence: 3, recovery: 2,
    upkeep: #{ credits: 2 },
    raised: #{ cost: #{ credits: 165, small_arms: 2400, vehicles: 15 }, people: 800, turns: 6 },
    disbanded: #{ small_arms: 1200, vehicles: 7 }
});
scenario.define_unit_template(#{
    id: "light_tank_division", movement: 3, sight: 2,
    companies: 5, attack: 5, defence: 3, recovery: 2, armored: true,
    upkeep: #{ credits: 3 },
    raised: #{ cost: #{ credits: 200, small_arms: 1800, vehicles: 30 }, people: 600, turns: 7 },
    disbanded: #{ small_arms: 900, vehicles: 15 }
});
