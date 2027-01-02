// The buildings, named after the client's sprites, by level: a level's cost and turns are what
// reaching it takes - the construction for the first, an upgrade above.
// TODO: levels 2 and 3 extend level 1's balance, as placeholders to tune.

// Electricity is written with the rest but is no stock: `production` is what a plant adds to its
// nation's supply, `maintenance` what a building draws of it while it works, and what a turn does not
// use is lost. A building there is not enough left for halts.
// TODO: placeholder draws, to tune with the economy.

fn define(scenario) {
    // It extracts metals: it stands on a metals deposit, and its metals come out of it.
    // At its last level, as an oil well or a uranium mine at theirs, it digs for 150 turns on the poorest
    // deposit there is and 600 on the richest.
    scenario.define_building_template(#{
        id: "mine",
        deposit: "metals",
        levels: [
            #{ cost: #{ credits: 200, metals: 100 }, turns: 3,
               maintenance: #{ credits: 2, electricity: 1 }, production: #{ metals: 5 } },
            #{ cost: #{ credits: 300, metals: 150 }, turns: 4,
               maintenance: #{ credits: 3, electricity: 2 }, production: #{ metals: 8 } },
            #{ cost: #{ credits: 450, metals: 250 }, turns: 5,
               maintenance: #{ credits: 5, electricity: 3 }, production: #{ metals: 12 } }
        ]
    });
    // It pumps water: a water deposit springs back, yielding up to its recharge - 4 to 12 a turn -
    // whatever the level asks, and never running dry.
    scenario.define_building_template(#{
        id: "water_pump",
        deposit: "water",
        levels: [
            #{ cost: #{ credits: 150, metals: 60 }, turns: 2,
               maintenance: #{ credits: 1, electricity: 1 }, production: #{ water: 4 } },
            #{ cost: #{ credits: 225, metals: 90 }, turns: 3,
               maintenance: #{ credits: 2, electricity: 2 }, production: #{ water: 7 } },
            #{ cost: #{ credits: 350, metals: 150 }, turns: 4,
               maintenance: #{ credits: 3, electricity: 3 }, production: #{ water: 10 } }
        ]
    });
    scenario.define_building_template(#{
        id: "solar_plant",
        levels: [
            #{ cost: #{ credits: 500, metals: 250 }, turns: 4,
               maintenance: #{ credits: 5 }, production: #{ electricity: 3 } },
            #{ cost: #{ credits: 700, metals: 350 }, turns: 5,
               maintenance: #{ credits: 7 }, production: #{ electricity: 5 } },
            #{ cost: #{ credits: 1000, metals: 500 }, turns: 6,
               maintenance: #{ credits: 10 }, production: #{ electricity: 8 } }
        ]
    });
    // It brings oil up, for a plant to burn.
    scenario.define_building_template(#{
        id: "oil_well",
        deposit: "oil",
        levels: [
            #{ cost: #{ credits: 250, metals: 120 }, turns: 3,
               maintenance: #{ credits: 2, electricity: 1 }, production: #{ oil: 4 } },
            #{ cost: #{ credits: 375, metals: 180 }, turns: 4,
               maintenance: #{ credits: 3, electricity: 2 }, production: #{ oil: 7 } },
            #{ cost: #{ credits: 550, metals: 300 }, turns: 5,
               maintenance: #{ credits: 5, electricity: 3 }, production: #{ oil: 10 } }
        ]
    });
    // More electricity than the sun gives, for less - as long as there is oil to burn.
    scenario.define_building_template(#{
        id: "oil_plant",
        levels: [
            #{ cost: #{ credits: 350, metals: 180 }, turns: 3,
               maintenance: #{ credits: 3, oil: 2 }, production: #{ electricity: 5 } },
            #{ cost: #{ credits: 500, metals: 260 }, turns: 4,
               maintenance: #{ credits: 4, oil: 4 }, production: #{ electricity: 9 } },
            #{ cost: #{ credits: 750, metals: 400 }, turns: 5,
               maintenance: #{ credits: 6, oil: 6 }, production: #{ electricity: 14 } }
        ]
    });
    // Little comes out of it, and a reactor needs no more.
    scenario.define_building_template(#{
        id: "uranium_mine",
        deposit: "uranium",
        levels: [
            #{ cost: #{ credits: 400, metals: 200 }, turns: 4,
               maintenance: #{ credits: 4, electricity: 2 }, production: #{ uranium: 1 } },
            #{ cost: #{ credits: 600, metals: 300 }, turns: 5,
               maintenance: #{ credits: 6, electricity: 3 }, production: #{ uranium: 2 } },
            #{ cost: #{ credits: 900, metals: 450 }, turns: 6,
               maintenance: #{ credits: 9, electricity: 4 }, production: #{ uranium: 3 } }
        ]
    });
    // The strongest plant there is, and the longest to build: it burns uranium and boils water off.
    scenario.define_building_template(#{
        id: "fission_reactor",
        levels: [
            #{ cost: #{ credits: 1200, metals: 600 }, turns: 8,
               maintenance: #{ credits: 12, uranium: 1, water: 2 }, production: #{ electricity: 14 } },
            #{ cost: #{ credits: 1700, metals: 850 }, turns: 9,
               maintenance: #{ credits: 16, uranium: 2, water: 3 }, production: #{ electricity: 24 } },
            #{ cost: #{ credits: 2400, metals: 1200 }, turns: 10,
               maintenance: #{ credits: 22, uranium: 3, water: 4 }, production: #{ electricity: 36 } }
        ]
    });
    // It turns metals into goods, and goods into credits.
    scenario.define_building_template(#{
        id: "workshop",
        levels: [
            #{ cost: #{ credits: 300, metals: 150 }, turns: 3,
               maintenance: #{ metals: 2, electricity: 2 }, production: #{ credits: 12 } },
            #{ cost: #{ credits: 450, metals: 225 }, turns: 4,
               maintenance: #{ metals: 4, electricity: 3 }, production: #{ credits: 22 } },
            #{ cost: #{ credits: 675, metals: 350 }, turns: 5,
               maintenance: #{ metals: 6, electricity: 4 }, production: #{ credits: 34 } }
        ]
    });
    // Metals without a deposit: fewer than a mine digs up, but they never run out.
    scenario.define_building_template(#{
        id: "recycling_plant",
        levels: [
            #{ cost: #{ credits: 300, metals: 100 }, turns: 3,
               maintenance: #{ credits: 4, electricity: 2 }, production: #{ metals: 3 } },
            #{ cost: #{ credits: 450, metals: 150 }, turns: 4,
               maintenance: #{ credits: 6, electricity: 3 }, production: #{ metals: 5 } },
            #{ cost: #{ credits: 675, metals: 225 }, turns: 5,
               maintenance: #{ credits: 9, electricity: 4 }, production: #{ metals: 8 } }
        ]
    });
    // It makes research points, as many as thousands of people do: what a nation learns with is up to `research.rhai`.
    // TODO: drawn as a workshop until it has its own art
    scenario.define_building_template(#{
        id: "research_lab",
        levels: [
            #{ cost: #{ credits: 300, metals: 150 }, turns: 4, sprite: "workshop_1",
               maintenance: #{ credits: 4, electricity: 2 }, production: #{ research: 5 } },
            #{ cost: #{ credits: 450, metals: 225 }, turns: 5, sprite: "workshop_2",
               maintenance: #{ credits: 6, electricity: 3 }, production: #{ research: 10 } },
            #{ cost: #{ credits: 675, metals: 350 }, turns: 6, sprite: "workshop_3",
               maintenance: #{ credits: 9, electricity: 4 }, production: #{ research: 16 } }
        ]
    });
    // It grows food out of water. It needs no deposit, but takes a district a workshop or a plant could.
    scenario.define_building_template(#{
        id: "farm",
        levels: [
            #{ cost: #{ credits: 200, metals: 80 }, turns: 3,
               maintenance: #{ credits: 2, water: 1, electricity: 1 }, production: #{ food: 6 } },
            #{ cost: #{ credits: 300, metals: 120 }, turns: 4,
               maintenance: #{ credits: 3, water: 2, electricity: 2 }, production: #{ food: 11 } },
            #{ cost: #{ credits: 450, metals: 200 }, turns: 5,
               maintenance: #{ credits: 5, water: 3, electricity: 3 }, production: #{ food: 17 } }
        ]
    });
    // Homes for the people of its settlement, `housing` of them for as long as it works: switched off or
    // in the dark it houses nobody, and they leave little by little.
    scenario.define_building_template(#{
        id: "habitat",
        levels: [
            #{ cost: #{ credits: 250, metals: 120 }, turns: 3,
               maintenance: #{ credits: 2, electricity: 1 }, housing: 2000 },
            #{ cost: #{ credits: 400, metals: 200 }, turns: 4,
               maintenance: #{ credits: 4, electricity: 2 }, housing: 5000 },
            #{ cost: #{ credits: 650, metals: 350 }, turns: 5,
               maintenance: #{ credits: 6, electricity: 3 }, housing: 10000 }
        ]
    });
}
