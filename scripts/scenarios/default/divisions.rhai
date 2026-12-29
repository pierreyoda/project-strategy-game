// The divisions, named after the client's counters. A division fights with its companies, 1 to 8: each that is
// fit counts for so much when it attacks, `attack`, and when it is attacked, `defence`. Fights suppress some and
// destroy others: see `combat.rhai`. As its nation's turn begins its suppressed companies recover, `recovery`
// of them at most, or "all" of them unless it says. `armored` ones do better on open ground, and worse
// elsewhere. Only those that `climbs` get over mountains.
//
// `upkeep` is what one takes every turn, those a nation starts with included. It is paid last, after the
// people and the buildings; unpaid, a division gets by as one out of supply does. `raised` is what raising
// one asks of a settlement: its `people` leave and its `cost` is paid when it is ordered, then come its
// `turns`. Replacing one of its companies takes its share of both. A division without it is never raised. Its
// equipment comes out of the stock: only the factories by a fort make some, and the market sells it dearly.
// `disbanded` is what its nation has back of it, half of that here, for the companies it still has. Each
// takes three small arms for each of its people.
//
// A nation nets some 12 credits a turn once settled, those it starts with paid: their upkeep is what keeps it
// from having too many. One takes a credit for every 300 to 420 it costs to make, its equipment counted for
// what the factories spend on it, some 28 credits a vehicle; mountaineers take twice that. For as many credits:
//   - infantry does the most in a fight, slowly: speed, sight and room at the front are what the others are for;
//   - heavy tanks do as well as light ones, which are faster. One attack of theirs drives infantry out of the
//     open two times out of three, where that of light ones does one time out of two;
//   - mountaineers do a little less than infantry, but where nobody follows. Dug in on a mountain, they hold as
//     infantry does on a fort: any stronger, and nobody would ever drive them off.
// TODO: worked out from fights simulated by the thousand, to tune by playing.
fn define(scenario) {
    scenario.define_unit_template(#{
        id: "infantry_division", movement: 2, sight: 2,
        companies: 8, attack: 2, defence: 2, recovery: 3,
        upkeep: #{ credits: 1 },
        raised: #{ cost: #{ credits: 120, small_arms: 3000 }, people: 1000, turns: 5 },
        disbanded: #{ small_arms: 1500 }
    });
    scenario.define_unit_template(#{
        id: "mountaineer_division", movement: 2, sight: 3, climbs: true,
        companies: 6, attack: 3, defence: 2, recovery: 2,
        upkeep: #{ credits: 2 },
        raised: #{ cost: #{ credits: 180, small_arms: 2250 }, people: 750, turns: 6 },
        disbanded: #{ small_arms: 1125 }
    });
    scenario.define_unit_template(#{
        id: "recon_division", movement: 5, sight: 4,
        companies: 4, attack: 2, defence: 3, recovery: 2,
        upkeep: #{ credits: 1 },
        raised: #{ cost: #{ credits: 120, small_arms: 1200, vehicles: 8 }, people: 400, turns: 4 },
        disbanded: #{ small_arms: 600, vehicles: 4 }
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
    scenario.define_unit_template(#{
        id: "heavy_tank_division", movement: 2, sight: 2,
        companies: 5, attack: 6, defence: 4, recovery: 2, armored: true,
        upkeep: #{ credits: 4 },
        raised: #{ cost: #{ credits: 300, small_arms: 1500, vehicles: 40 }, people: 500, turns: 8 },
        disbanded: #{ small_arms: 750, vehicles: 20 }
    });
}
