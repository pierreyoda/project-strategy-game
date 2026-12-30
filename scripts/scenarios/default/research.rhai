// What a nation can learn. Its people and its laboratories make points, which go to one technology at a time.
//
// `tier` is how far down the tree a technology is, from 1: it `needs` some of earlier tiers known first, and takes
// what `costs` says for its tier, unless it has a `cost` of its own.
//
// `unlocks` says which levels of `buildings` it lets a nation have, outposts and what goes beside them included, and
// which `units` it lets it raise. Whatever no technology names, anybody has from the start: here, the first level of
// everything but the research lab, infantry and recon divisions. What a nation takes from another works at the level
// it had, known or not.
//
// `effects` is what it does to all its nation has, its settlements as its outposts: see `leaders.rhai`, whose traits
// do the same to a single settlement.
// TODO: placeholder figures, to tune with the economy: played out in duels, a nation without a lab learns some 12 of
// the 28 in 300 turns.

fn define(scenario) {
    scenario.define_research(#{ costs: [15, 50, 130, 280, 480] });

    // What a first settlement needs. The lab comes first and cheap: it pays for the rest.
    scenario.define_technology(#{
        id: "scientific_method", name: "Scientific method", tier: 1, cost: 10,
        unlocks: #{ buildings: #{ research_lab: 1 } }
    });
    scenario.define_technology(#{
        id: "mechanized_mining", name: "Mechanized mining", tier: 1,
        unlocks: #{ buildings: #{ mine: 2 } }
    });
    scenario.define_technology(#{
        id: "irrigation", name: "Irrigation", tier: 1,
        unlocks: #{ buildings: #{ farm: 2, water_pump: 2 } }
    });
    scenario.define_technology(#{
        id: "census", name: "Census", tier: 1,
        effects: #{ taxes: percent(5) }
    });
    scenario.define_technology(#{
        id: "mountain_drill", name: "Mountain drill", tier: 1,
        unlocks: #{ units: ["mountaineer_division"] }
    });

    // Industry, and what it runs on.
    scenario.define_technology(#{
        id: "assembly_lines", name: "Assembly lines", tier: 2, needs: ["mechanized_mining"],
        unlocks: #{ buildings: #{ workshop: 2, recycling_plant: 2 } }
    });
    scenario.define_technology(#{
        id: "motorization", name: "Motorization", tier: 2, needs: ["mechanized_mining"],
        unlocks: #{ units: ["motorized_division"] }
    });
    scenario.define_technology(#{
        id: "power_grid", name: "Power grid", tier: 2, needs: ["mechanized_mining", "scientific_method"],
        unlocks: #{ buildings: #{ solar_plant: 2, oil_plant: 2 } }
    });
    scenario.define_technology(#{
        id: "supply_corps", name: "Supply corps", tier: 2, needs: ["mountain_drill"],
        unlocks: #{ buildings: #{ logistics_node: 2, oil_silo: 2 } }
    });
    scenario.define_technology(#{
        id: "urban_planning", name: "Urban planning", tier: 2, needs: ["irrigation", "census"],
        unlocks: #{ buildings: #{ habitat: 2 } },
        effects: #{ cost: #{ districts: percent(-10) } }
    });

    // What a town can afford.
    scenario.define_technology(#{
        id: "peer_review", name: "Peer review", tier: 3, needs: ["scientific_method", "census"],
        unlocks: #{ buildings: #{ research_lab: 2 } }
    });
    scenario.define_technology(#{
        id: "deep_drilling", name: "Deep drilling", tier: 3, needs: ["assembly_lines"],
        unlocks: #{ buildings: #{ oil_well: 2, uranium_mine: 2 } }
    });
    scenario.define_technology(#{
        id: "standard_arms", name: "Standard arms", tier: 3, needs: ["assembly_lines", "mountain_drill"],
        unlocks: #{ buildings: #{ small_arms_factory: 2 } }
    });
    scenario.define_technology(#{
        id: "armor", name: "Armor", tier: 3, needs: ["motorization", "assembly_lines"],
        unlocks: #{ buildings: #{ vehicle_factory: 2 }, units: ["light_tank_division"] }
    });
    scenario.define_technology(#{
        id: "central_bank", name: "Central bank", tier: 3, needs: ["census", "assembly_lines"],
        effects: #{ production: #{ credits: percent(10) } }
    });
    scenario.define_technology(#{
        id: "preventive_medicine", name: "Preventive medicine", tier: 3,
        needs: ["urban_planning", "scientific_method"],
        effects: #{ growth: 1 }
    });

    // The last levels of what everybody builds.
    scenario.define_technology(#{
        id: "automation", name: "Automation", tier: 4, needs: ["peer_review", "assembly_lines", "power_grid"],
        unlocks: #{ buildings: #{ mine: 3, workshop: 3, recycling_plant: 3 } }
    });
    scenario.define_technology(#{
        id: "reactor_design", name: "Reactor design", tier: 4, needs: ["power_grid", "peer_review", "deep_drilling"],
        unlocks: #{ buildings: #{ fission_reactor: 2 } }
    });
    scenario.define_technology(#{
        id: "heavy_armor", name: "Heavy armor", tier: 4, needs: ["armor", "deep_drilling"],
        unlocks: #{ units: ["heavy_tank_division"] }
    });
    scenario.define_technology(#{
        id: "supply_doctrine", name: "Supply doctrine", tier: 4, needs: ["supply_corps", "motorization"],
        unlocks: #{ buildings: #{ logistics_node: 3, oil_silo: 3 } }
    });
    scenario.define_technology(#{
        id: "precision_farming", name: "Precision farming", tier: 4, needs: ["preventive_medicine", "power_grid"],
        unlocks: #{ buildings: #{ farm: 3, water_pump: 3 } }
    });
    scenario.define_technology(#{
        id: "high_rises", name: "High-rises", tier: 4, needs: ["preventive_medicine", "urban_planning"],
        unlocks: #{ buildings: #{ habitat: 3 } }
    });
    scenario.define_technology(#{
        id: "optics", name: "Optics", tier: 4, needs: ["standard_arms"],
        effects: #{ sight: 1 }
    });

    // What only a nation with laboratories gets to.
    scenario.define_technology(#{
        id: "computing", name: "Computing", tier: 5, needs: ["peer_review", "central_bank", "automation"],
        unlocks: #{ buildings: #{ research_lab: 3 } }
    });
    scenario.define_technology(#{
        id: "smart_grid", name: "Smart grid", tier: 5, needs: ["reactor_design", "automation"],
        unlocks: #{ buildings: #{ solar_plant: 3, oil_plant: 3 } }
    });
    scenario.define_technology(#{
        id: "breeder_reactors", name: "Breeder reactors", tier: 5, needs: ["reactor_design"],
        unlocks: #{ buildings: #{ fission_reactor: 3, uranium_mine: 3 } }
    });
    scenario.define_technology(#{
        id: "enhanced_recovery", name: "Enhanced recovery", tier: 5, needs: ["automation", "deep_drilling"],
        unlocks: #{ buildings: #{ oil_well: 3 } }
    });
    scenario.define_technology(#{
        id: "total_mobilization", name: "Total mobilization", tier: 5,
        needs: ["heavy_armor", "standard_arms", "supply_doctrine"],
        unlocks: #{ buildings: #{ small_arms_factory: 3, vehicle_factory: 3 } }
    });
}
