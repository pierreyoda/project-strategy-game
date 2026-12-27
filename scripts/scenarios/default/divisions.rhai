// The divisions, named after the client's counters. A division fights with its companies, 1 to 8;
// combat suppresses some and destroys others. At the end of every turn its suppressed companies
// recover: `recovery` is "all" of them, the default, or at most so many.
//
// `upkeep` is what one takes every turn, those a nation starts with included. It is paid last, after the
// people and the buildings; unpaid, a division gets by as one out of supply does. `raised` is what raising
// one asks of a settlement: its `people` leave and its `cost` is paid when it is ordered, then come its
// `turns`. A division without it is never raised. Its equipment comes out of the stock: only the factories by a
// fort make some, and the market sells it dearly. `disbanded` is what its nation has back of it, half of that
// here. Each takes three small arms for each of its people.
// TODO: placeholder strengths, to tune with combat.
scenario.define_unit_template(#{
    id: "infantry_division", movement: 2, sight: 2, companies: 4, recovery: "all",
    upkeep: #{ credits: 1 },
    raised: #{ cost: #{ credits: 120, small_arms: 3000 }, people: 1000, turns: 5 },
    disbanded: #{ small_arms: 1500 }
});
scenario.define_unit_template(#{
    id: "motorized_division", movement: 4, sight: 3, companies: 3, recovery: 2,
    upkeep: #{ credits: 2 },
    raised: #{ cost: #{ credits: 165, small_arms: 2400, vehicles: 15 }, people: 800, turns: 6 },
    disbanded: #{ small_arms: 1200, vehicles: 7 }
});
scenario.define_unit_template(#{
    id: "light_tank_division", movement: 3, sight: 2, companies: 3, recovery: 1,
    upkeep: #{ credits: 3 },
    raised: #{ cost: #{ credits: 200, small_arms: 1800, vehicles: 30 }, people: 600, turns: 7 },
    disbanded: #{ small_arms: 900, vehicles: 15 }
});
