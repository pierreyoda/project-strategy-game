// What sets a leader apart. `kind` is "physical", "personality", "ability", "lifestyle" or "custom";
// `excludes`, the traits nobody has along with it, said on either side; `weight`, how often it comes up
// against the others it is drawn among, 10 unless it says.
//
// `effects` is what it does to the settlement its holder runs. It names the figures it moves as the
// scenario defines them, each by `percent(n)` of itself or by a plain number of units:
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
