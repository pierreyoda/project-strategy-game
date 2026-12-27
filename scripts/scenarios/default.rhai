// The default scenario: what a new game starts with when nothing else is chosen.
//
// Templates are defined here, at the top level, through the `scenario` handle the top level is run
// with. A template's `type` defaults to its `id`; a building level's `sprite` to `{type}_{level}`,
// the naming the client's art follows.

// The divisions, named after the client's counters. A division fights with its companies, 1 to 8;
// combat suppresses some and destroys others. At the end of every turn its suppressed companies
// recover: `recovery` is "all" of them, the default, or at most so many.
//
// `upkeep` is what one takes every turn, those a nation starts with included. It is paid last, after the
// people and the buildings; unpaid, a division gets by as one out of supply does. `raised` is what raising
// one asks of a settlement: its `people` leave and its `cost` is paid when it is ordered, then come its
// `turns`. A division without it is never raised. Its equipment comes out of the stock, and only the factories
// by a fort make some; `disbanded` is what its nation has back of it, half of that here. Each takes three small
// arms for each of its people.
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

// The buildings, named after the client's sprites, by level: a level's cost and turns are what
// reaching it takes - the construction for the first, an upgrade above.
// TODO: levels 2 and 3 extend level 1's balance, as placeholders to tune.

// Electricity is written with the rest but is no stock: `production` is what a plant adds to its
// nation's supply, `maintenance` what a building draws of it while it works, and what a turn does not
// use is lost. A building there is not enough left for halts.
// TODO: placeholder draws, to tune with the economy.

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

// The outposts: they belong to no settlement, and are built on any empty tile in sight and in supply,
// away from rivals and their land, with no deposit under it. One out of supply stops working, and its
// works wait. While it works, a level may:
//   - carry `supply` on, as far as so many movement points around it, once supply reaches it;
//   - see `sight` tiles around it, 2 unless it says;
//   - open the land next to it to extractors, with `opens_land`;
//   - stop the units of rivals next to it, and their supply, with `stops_rivals`.
// TODO: placeholder figures, to tune with the economy and with combat.
scenario.define_outpost_template(#{
    id: "extraction_node",
    levels: [
        #{ cost: #{ credits: 200, metals: 100 }, turns: 3,
           maintenance: #{ credits: 2, electricity: 1 }, opens_land: true }
    ]
});
scenario.define_outpost_template(#{
    id: "logistics_node",
    levels: [
        #{ cost: #{ credits: 250, metals: 120 }, turns: 3,
           maintenance: #{ credits: 3, electricity: 1 }, supply: 5 },
        #{ cost: #{ credits: 400, metals: 200 }, turns: 4,
           maintenance: #{ credits: 5, electricity: 2 }, supply: 8 },
        #{ cost: #{ credits: 650, metals: 350 }, turns: 5,
           maintenance: #{ credits: 8, electricity: 3 }, supply: 10 }
    ]
});
scenario.define_outpost_template(#{
    id: "observation_post",
    levels: [
        #{ cost: #{ credits: 100, metals: 40 }, turns: 2,
           maintenance: #{ credits: 1 }, sight: 5 }
    ]
});
// No electricity: a shortage never weakens a defence.
// TODO: what it does for the units defending it comes with combat.
scenario.define_outpost_template(#{
    id: "fort",
    levels: [
        #{ cost: #{ credits: 300, metals: 200 }, turns: 4,
           maintenance: #{ credits: 3 }, sight: 3, stops_rivals: true }
    ]
});

// What goes with an outpost stands `beside` it, on ground an outpost could stand on: one of each kind to an
// outpost. It is no outpost itself, so it does not make the next one dearer; it works whenever its outpost
// does, which cannot be pulled down before it.

// The most a nation holds of a resource, wherever it holds it; those left out have no limit. It fills with
// what a turn makes beyond its use, and once it is full the wells bring up no more than fits, and a factory
// leaves its metals alone. A building that `stores` some raises it while it works. One switched off or cut
// off keeps what it holds, and takes no more in; pulled down, what no longer fits is lost.
//
// The equipment there is room for without a factory is an infantry division's small arms and a light tank
// division's vehicles.
scenario.define_storage(#{ oil: 100, small_arms: 3000, vehicles: 30 });
scenario.define_building_template(#{
    id: "oil_silo",
    beside: "logistics_node",
    levels: [
        #{ cost: #{ credits: 200, metals: 100 }, turns: 3,
           maintenance: #{ credits: 2 }, stores: #{ oil: 150 } },
        #{ cost: #{ credits: 300, metals: 150 }, turns: 3,
           maintenance: #{ credits: 3 }, stores: #{ oil: 300 } },
        #{ cost: #{ credits: 450, metals: 250 }, turns: 4,
           maintenance: #{ credits: 4 }, stores: #{ oil: 500 } }
    ]
});
// The factories turn metals into the equipment divisions are raised with, and keep one, two then three
// divisions' worth of it. At level 1, an infantry division's takes 10 turns, a light tank division's vehicles 30.
// TODO: placeholder figures, to tune with combat.
scenario.define_building_template(#{
    id: "small_arms_factory",
    beside: "fort",
    levels: [
        #{ cost: #{ credits: 250, metals: 150 }, turns: 3,
           maintenance: #{ credits: 3, metals: 3, electricity: 1 },
           production: #{ small_arms: 300 }, stores: #{ small_arms: 3000 } },
        #{ cost: #{ credits: 400, metals: 250 }, turns: 4,
           maintenance: #{ credits: 5, metals: 5, electricity: 2 },
           production: #{ small_arms: 525 }, stores: #{ small_arms: 6000 } },
        #{ cost: #{ credits: 600, metals: 400 }, turns: 5,
           maintenance: #{ credits: 7, metals: 7, electricity: 3 },
           production: #{ small_arms: 750 }, stores: #{ small_arms: 9000 } }
    ]
});
scenario.define_building_template(#{
    id: "vehicle_factory",
    beside: "fort",
    levels: [
        #{ cost: #{ credits: 400, metals: 250 }, turns: 4,
           maintenance: #{ credits: 5, metals: 5, electricity: 2 },
           production: #{ vehicles: 1 }, stores: #{ vehicles: 30 } },
        #{ cost: #{ credits: 600, metals: 400 }, turns: 5,
           maintenance: #{ credits: 7, metals: 9, electricity: 3 },
           production: #{ vehicles: 2 }, stores: #{ vehicles: 60 } },
        #{ cost: #{ credits: 900, metals: 600 }, turns: 6,
           maintenance: #{ credits: 10, metals: 13, electricity: 4 },
           production: #{ vehicles: 3 }, stores: #{ vehicles: 90 } }
    ]
});

// The levels of a settlement. It is founded a foothold, and raised when its nation orders it: that
// takes `people` living there, then `cost` at once and `turns` of works. A level is never lost,
// whatever becomes of its people. At each, it houses `housing` people itself, takes so many `districts`
// at most, and draws `electricity` every turn: it is served before any building but the plants, and
// cannot be switched off - one left in the dark does no works. It supplies the land around it as far
// as `supply` movement points go: hills and forests shorten it, water and a rival's unit stop it. A
// unit out of supply does not bring its suppressed companies back, and from its second turn there has
// half its movement.
//
// Its districts come with its level and with its people both: `from` that many once raised, then one more
// for every `per` people beyond those the level takes, up to `to`. A plain number is as many whoever lives
// there. People who leave take none away: a settlement with more than it may have lays out no other. They
// fill the six tiles next to it, then the twelve around those, water and what is built on aside.
//
// A level with `recruits_above` raises divisions, one at a time, out of its people beyond that many.
// TODO: placeholder figures, to tune with the economy.
scenario.define_settlement_levels(#{
    foothold: #{ housing: 1500, electricity: 1, supply: 5,
                 districts: #{ from: 1, to: 2, per: 500 } },
    colony: #{ people: 1000, cost: #{ credits: 300, metals: 150 }, turns: 4,
               housing: 3000, electricity: 2, supply: 5, recruits_above: 1000,
               districts: #{ from: 4, to: 6, per: 1500 } },
    town: #{ people: 5000, cost: #{ credits: 800, metals: 400 }, turns: 6,
             housing: 8000, electricity: 4, supply: 5, recruits_above: 1000,
             districts: #{ from: 7, to: 10, per: 4000 } },
    city: #{ people: 20000, cost: #{ credits: 2000, metals: 1000 }, turns: 10,
             housing: 20000, electricity: 8, supply: 5, recruits_above: 1000,
             districts: #{ from: 11, to: 18, per: 4000 } }
});

// What people live by. A turn, a unit of food feeds `per_food` of them and one of water `per_water`,
// a unit begun being used up; `per_credit` pay a credit between them. A settlement whose people are
// fed, lit and have room grows by `growth` percent - on what the turn makes of food and water beyond
// its use, never on the stock. One that cannot feed or house them all loses `leaving` percent. Either
// way `fewest` at least come or go. A district houses `district_housing` once laid out, on top of
// what its settlement's level and its buildings do; and `founders` settle a new foothold.
// TODO: placeholder figures, to tune with the economy.
scenario.define_population(#{
    per_food: 1000, per_water: 2000, per_credit: 400,
    growth: 4, leaving: 5, fewest: 10,
    district_housing: 500, founders: 100
});

// What sets a leader apart. `kind` is "physical", "personality", "ability", "lifestyle" or "custom";
// `excludes`, the traits nobody has along with it, said on either side; `weight`, how often it comes up
// against the others it is drawn among, 10 unless it says.
//
// `effects` is what it does to the settlement its holder runs. It names the figures it moves as they are
// defined here, each by `percent(n)` of itself or by a plain number of units:
//
// - `production` and `maintenance`, by resource: what each building that makes or takes some does of it;
// - `cost` and `turns`, of "buildings", "districts" or "levels": what works ask, a turn at least;
// - `taxes`: what its people pay; `meals`, of "food" or "water": what they take;
// - `growth` and `leaving`, whose units are points of percentage;
// - `housing`: what its level, its districts and its buildings house;
// - `electricity`: what it draws itself; `supply` and `sight`: how far around it.
//
// One value for a figure that takes several moves them all: `turns: -1`. What several effects do to the same
// figure adds up before it is applied, percentages first. A share of a unit is not lost: 5 and a half a
// turn are 5, then 6.
// TODO: placeholder figures, to tune with the economy.

// What they are good at.
scenario.define_trait(#{
    id: "banker", name: "Banker", kind: "ability",
    effects: #{ taxes: percent(10), production: #{ credits: percent(10) } }
});
scenario.define_trait(#{
    id: "industrialist", name: "Industrialist", kind: "ability",
    effects: #{ production: #{ metals: percent(20) } }
});
scenario.define_trait(#{
    id: "agronomist", name: "Agronomist", kind: "ability",
    effects: #{ production: #{ food: percent(20) } }
});
scenario.define_trait(#{
    id: "power_engineer", name: "Power engineer", kind: "ability",
    effects: #{ production: #{ electricity: 1 } }
});
scenario.define_trait(#{
    id: "builder", name: "Builder", kind: "ability",
    effects: #{ turns: -1 }
});
scenario.define_trait(#{
    id: "administrator", name: "Administrator", kind: "ability",
    effects: #{ maintenance: #{ credits: percent(-20) } }
});
scenario.define_trait(#{
    id: "town_planner", name: "Town planner", kind: "ability",
    effects: #{ cost: #{ districts: percent(-25) } }
});
scenario.define_trait(#{
    id: "architect", name: "Architect", kind: "ability",
    effects: #{ housing: percent(15) }
});
scenario.define_trait(#{
    id: "logistician", name: "Logistician", kind: "ability",
    effects: #{ supply: 2 }
});
scenario.define_trait(#{
    id: "surveyor", name: "Surveyor", kind: "ability",
    effects: #{ sight: 1 }
});

// What they are like.
scenario.define_trait(#{
    id: "thrifty", name: "Thrifty", kind: "personality",
    effects: #{ cost: #{ buildings: percent(-10), levels: percent(-10) } }
});
scenario.define_trait(#{
    id: "charismatic", name: "Charismatic", kind: "personality",
    effects: #{ growth: 1 }
});
scenario.define_trait(#{
    id: "unflappable", name: "Unflappable", kind: "personality",
    effects: #{ leaving: percent(-50) }
});
// Every resource but electricity: a plant works no harder for being shouted at.
scenario.define_trait(#{
    id: "taskmaster", name: "Taskmaster", kind: "personality",
    effects: #{
        production: #{
            credits: percent(15), metals: percent(15), food: percent(15),
            water: percent(15), oil: percent(15), uranium: percent(15),
            small_arms: percent(15), vehicles: percent(15)
        },
        growth: -1
    }
});

// How they live, and have their people live.
scenario.define_trait(#{
    id: "ascetic", name: "Ascetic", kind: "lifestyle",
    effects: #{ meals: percent(-10) }
});
scenario.define_trait(#{
    id: "bon_vivant", name: "Bon vivant", kind: "lifestyle",
    effects: #{ meals: percent(10), growth: 2 }
});
scenario.define_trait(#{
    id: "early_riser", name: "Early riser", kind: "lifestyle",
    effects: #{ electricity: -1 }
});

// Their flaws, which come up less often: about one mayor in four has one.
scenario.define_trait(#{
    id: "corrupt", name: "Corrupt", kind: "personality", weight: 6, excludes: ["banker"],
    effects: #{ taxes: percent(-10), production: #{ credits: percent(-10) } }
});
scenario.define_trait(#{
    id: "spendthrift", name: "Spendthrift", kind: "personality", weight: 6, excludes: ["thrifty"],
    effects: #{ cost: #{ buildings: percent(10), levels: percent(10) } }
});
scenario.define_trait(#{
    id: "procrastinator", name: "Procrastinator", kind: "personality", weight: 6, excludes: ["builder"],
    effects: #{ turns: 1 }
});
scenario.define_trait(#{
    id: "abrasive", name: "Abrasive", kind: "personality", weight: 6, excludes: ["charismatic"],
    effects: #{ growth: -1 }
});

// Who runs a settlement, from the day it is founded: a name out of these, and a trait out of each list of
// kinds in `traits`. The same seed gives the same settlements the same mayors.
scenario.define_mayors(#{
    traits: [["ability"], ["physical", "personality", "lifestyle", "custom"]],
    first_names: [
        "Adaeze", "Aiko", "Amara", "Anders", "Anouk", "Bashir", "Beatriz", "Callum", "Chidi", "Dalia",
        "Dimitri", "Elif", "Emeka", "Esther", "Farid", "Freya", "Gael", "Hana", "Hugo", "Imani",
        "Ingrid", "Isandro", "Jae", "Jovana", "Kamal", "Katya", "Leila", "Lennart", "Mei", "Milan",
        "Nadia", "Niko", "Oksana", "Omar", "Priya", "Quentin", "Rosa", "Samir", "Sana", "Tomas",
        "Uma", "Viktor", "Wren", "Yara", "Yusuf", "Zora"
    ],
    last_names: [
        "Abara", "Achterberg", "Banerjee", "Bellweather", "Castellan", "Cho", "Darzi", "Dufresne", "Eklund",
        "Fairchild", "Farouk", "Galanis", "Haddad", "Halvorsen", "Ibarra", "Ishida", "Jankovic", "Kessler",
        "Kovacs", "Laurent", "Lindqvist", "Maseko", "Moreau", "Nakagawa", "Nwosu", "Okonjo", "Orlov",
        "Pereira", "Petrosyan", "Quispe", "Rahman", "Reyes", "Rousseau", "Sandoval", "Sato", "Szabo",
        "Tanaka", "Thorne", "Toure", "Ueda", "Valdez", "Varga", "Whitlock", "Xu", "Yilmaz", "Zielinski"
    ]
});

// What laying a road asks. `cost` is a tile's on open plains, paid when the road is ordered, and
// `rough` how many times that it is on hills, on ice or in a forest. A road gets on by
// `tiles_per_turn`, and costs nothing once laid. It goes neither over mountains nor over water. Units
// and supply go along it at half a movement point a tile, whoever laid it. The streets a settlement
// has to its districts are roads too, that come by themselves and for free.
// TODO: placeholder figures, to tune with the economy.
scenario.define_roads(#{ cost: #{ credits: 20, metals: 10 }, rough: 2, tiles_per_turn: 1 });

// What a settlement's next district costs and takes. A district is a building slot it lays out on one
// of the two rings around it, and any building but an extractor stands on one. `settlement` is
// #{ districts, stage, capital, population }: the districts it has, those being laid out included;
// `stage`, the level it was raised to, "foothold" to "city"; `capital`, whether its nation rules from
// it. Returns #{ cost, turns } - or `throw` why it cannot have one, the reason its order is refused
// with. It is not asked about a settlement with all the districts its level and its people allow.
// TODO: placeholder figures, to tune with the economy.
fn district(settlement) {
    let n = settlement.districts;
    #{ cost: #{ credits: 100 + 50 * n, metals: 40 + 20 * n }, turns: 2 + n / 2 }
}

// What a nation's next outpost costs on top of its template's price. `nation` is #{ outposts }: how
// many it has already, of any kind, those being built included. Returns #{ cost } - or `throw` why it
// cannot have one more, the reason its order is refused with.
// TODO: placeholder figures, to tune with the economy.
fn outpost(nation) {
    let n = nation.outposts;
    #{ cost: #{ credits: 50 * n, metals: 20 * n } }
}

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
