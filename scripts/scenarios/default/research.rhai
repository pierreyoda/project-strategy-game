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
//
// Each brings a single thing here, for what to learn next to be a choice: a level, a division or a bonus.
// TODO: placeholder figures, to tune with the economy: played out in duels, a nation without a lab learns some 16 of
// the 46 in 300 turns, and by the same figures a city with two knows them all around turn 300.

fn define(scenario) {
    scenario.define_research(#{ costs: [15, 40, 80, 140, 220, 330, 480, 875] });

    // What a first settlement needs. The lab comes first and cheap: it pays for the rest.
    scenario.define_technology(#{
        id: "scientific_method", name: "Scientific method", tier: 1, cost: 10,
        unlocks: #{ buildings: #{ research_lab: 1 } }
    });
    scenario.define_technology(#{
        id: "census", name: "Census", tier: 1,
        effects: #{ taxes: percent(5) }
    });
    scenario.define_technology(#{
        id: "irrigation", name: "Irrigation", tier: 1,
        unlocks: #{ buildings: #{ farm: 2 } }
    });
    scenario.define_technology(#{
        id: "mechanized_mining", name: "Mechanized mining", tier: 1,
        unlocks: #{ buildings: #{ mine: 2 } }
    });
    scenario.define_technology(#{
        id: "mountain_drill", name: "Mountain drill", tier: 1,
        unlocks: #{ units: ["mountaineer_division"] }
    });

    // Industry, what it runs on, and an army that is supplied.
    scenario.define_technology(#{
        id: "power_grid", name: "Power grid", tier: 2, needs: ["scientific_method"],
        unlocks: #{ buildings: #{ solar_plant: 2 } }
    });
    scenario.define_technology(#{
        id: "urban_planning", name: "Urban planning", tier: 2, needs: ["census"],
        effects: #{ cost: #{ districts: percent(-10) } }
    });
    scenario.define_technology(#{
        id: "pumping_stations", name: "Pumping stations", tier: 2, needs: ["irrigation"],
        unlocks: #{ buildings: #{ water_pump: 2 } }
    });
    scenario.define_technology(#{
        id: "assembly_lines", name: "Assembly lines", tier: 2, needs: ["mechanized_mining"],
        unlocks: #{ buildings: #{ workshop: 2 } }
    });
    scenario.define_technology(#{
        id: "motorization", name: "Motorization", tier: 2, needs: ["mechanized_mining"],
        unlocks: #{ units: ["motorized_division"] }
    });
    scenario.define_technology(#{
        id: "supply_corps", name: "Supply corps", tier: 2, needs: ["mountain_drill"],
        unlocks: #{ buildings: #{ logistics_node: 2 } }
    });

    // The second level of what a first town builds.
    scenario.define_technology(#{
        id: "peer_review", name: "Peer review", tier: 3, needs: ["power_grid", "urban_planning"],
        unlocks: #{ buildings: #{ research_lab: 2 } }
    });
    scenario.define_technology(#{
        id: "apartment_blocks", name: "Apartment blocks", tier: 3, needs: ["urban_planning"],
        unlocks: #{ buildings: #{ habitat: 2 } }
    });
    scenario.define_technology(#{
        id: "scrap_sorting", name: "Scrap sorting", tier: 3, needs: ["assembly_lines"],
        unlocks: #{ buildings: #{ recycling_plant: 2 } }
    });
    scenario.define_technology(#{
        id: "steam_turbines", name: "Steam turbines", tier: 3, needs: ["power_grid"],
        unlocks: #{ buildings: #{ oil_plant: 2 } }
    });
    scenario.define_technology(#{
        id: "rotary_drilling", name: "Rotary drilling", tier: 3, needs: ["motorization"],
        unlocks: #{ buildings: #{ oil_well: 2 } }
    });
    scenario.define_technology(#{
        id: "standard_arms", name: "Standard arms", tier: 3, needs: ["assembly_lines", "supply_corps"],
        unlocks: #{ buildings: #{ small_arms_factory: 2 } }
    });
    scenario.define_technology(#{
        id: "fuel_depots", name: "Fuel depots", tier: 3, needs: ["supply_corps"],
        unlocks: #{ buildings: #{ oil_silo: 2 } }
    });

    // What makes the most of all that, and the first tanks.
    scenario.define_technology(#{
        id: "central_bank", name: "Central bank", tier: 4, needs: ["peer_review", "apartment_blocks"],
        effects: #{ production: #{ credits: percent(10) } }
    });
    scenario.define_technology(#{
        id: "preventive_medicine", name: "Preventive medicine", tier: 4,
        needs: ["apartment_blocks", "pumping_stations"],
        effects: #{ growth: 1 }
    });
    scenario.define_technology(#{
        id: "prefabrication", name: "Prefabrication", tier: 4, needs: ["apartment_blocks", "scrap_sorting"],
        effects: #{ cost: #{ buildings: percent(-10) } }
    });
    scenario.define_technology(#{
        id: "ore_leaching", name: "Ore leaching", tier: 4, needs: ["rotary_drilling"],
        unlocks: #{ buildings: #{ uranium_mine: 2 } }
    });
    scenario.define_technology(#{
        id: "armor", name: "Armor", tier: 4, needs: ["rotary_drilling", "standard_arms"],
        unlocks: #{ units: ["light_tank_division"] }
    });
    scenario.define_technology(#{
        id: "optics", name: "Optics", tier: 4, needs: ["standard_arms"],
        effects: #{ sight: 1 }
    });

    // What a town can afford.
    scenario.define_technology(#{
        id: "civil_service", name: "Civil service", tier: 5, needs: ["central_bank", "prefabrication"],
        effects: #{ maintenance: #{ credits: percent(-10) } }
    });
    scenario.define_technology(#{
        id: "precision_farming", name: "Precision farming", tier: 5, needs: ["preventive_medicine"],
        unlocks: #{ buildings: #{ farm: 3 } }
    });
    scenario.define_technology(#{
        id: "deep_mining", name: "Deep mining", tier: 5, needs: ["ore_leaching"],
        unlocks: #{ buildings: #{ mine: 3 } }
    });
    scenario.define_technology(#{
        id: "reactor_design", name: "Reactor design", tier: 5, needs: ["ore_leaching", "steam_turbines"],
        unlocks: #{ buildings: #{ fission_reactor: 2 } }
    });
    scenario.define_technology(#{
        id: "tank_works", name: "Tank works", tier: 5, needs: ["armor"],
        unlocks: #{ buildings: #{ vehicle_factory: 2 } }
    });
    scenario.define_technology(#{
        id: "supply_doctrine", name: "Supply doctrine", tier: 5, needs: ["fuel_depots"],
        unlocks: #{ buildings: #{ logistics_node: 3 } }
    });

    // What only a nation with laboratories gets to in good time.
    scenario.define_technology(#{
        id: "computing", name: "Computing", tier: 6, needs: ["civil_service"],
        unlocks: #{ buildings: #{ research_lab: 3 } }
    });
    scenario.define_technology(#{
        id: "high_rises", name: "High-rises", tier: 6, needs: ["preventive_medicine", "prefabrication"],
        unlocks: #{ buildings: #{ habitat: 3 } }
    });
    scenario.define_technology(#{
        id: "deep_wells", name: "Deep wells", tier: 6, needs: ["precision_farming"],
        unlocks: #{ buildings: #{ water_pump: 3 } }
    });
    scenario.define_technology(#{
        id: "automation", name: "Automation", tier: 6, needs: ["prefabrication", "deep_mining"],
        unlocks: #{ buildings: #{ workshop: 3 } }
    });
    scenario.define_technology(#{
        id: "heavy_armor", name: "Heavy armor", tier: 6, needs: ["tank_works"],
        unlocks: #{ units: ["heavy_tank_division"] }
    });
    scenario.define_technology(#{
        id: "strategic_reserves", name: "Strategic reserves", tier: 6, needs: ["supply_doctrine"],
        unlocks: #{ buildings: #{ oil_silo: 3 } }
    });
    scenario.define_technology(#{
        id: "fuel_enrichment", name: "Fuel enrichment", tier: 6, needs: ["reactor_design"],
        unlocks: #{ buildings: #{ uranium_mine: 3 } }
    });

    // The last levels of its industry.
    scenario.define_technology(#{
        id: "thin_film_cells", name: "Thin-film cells", tier: 7, needs: ["computing"],
        unlocks: #{ buildings: #{ solar_plant: 3 } }
    });
    scenario.define_technology(#{
        id: "closed_loop", name: "Closed loop", tier: 7, needs: ["automation"],
        unlocks: #{ buildings: #{ recycling_plant: 3 } }
    });
    scenario.define_technology(#{
        id: "enhanced_recovery", name: "Enhanced recovery", tier: 7, needs: ["automation"],
        unlocks: #{ buildings: #{ oil_well: 3 } }
    });
    scenario.define_technology(#{
        id: "combined_cycle", name: "Combined cycle", tier: 7, needs: ["automation", "reactor_design"],
        unlocks: #{ buildings: #{ oil_plant: 3 } }
    });
    scenario.define_technology(#{
        id: "mass_production", name: "Mass production", tier: 7, needs: ["automation", "tank_works"],
        unlocks: #{ buildings: #{ small_arms_factory: 3 } }
    });

    // Where the branches end.
    scenario.define_technology(#{
        id: "smart_grid", name: "Smart grid", tier: 8, needs: ["thin_film_cells"],
        effects: #{ maintenance: #{ electricity: percent(-10) } }
    });
    scenario.define_technology(#{
        id: "genetics", name: "Genetics", tier: 8, needs: ["computing", "deep_wells"],
        effects: #{ production: #{ food: percent(15) } }
    });
    scenario.define_technology(#{
        id: "breeder_reactors", name: "Breeder reactors", tier: 8, needs: ["fuel_enrichment", "combined_cycle"],
        unlocks: #{ buildings: #{ fission_reactor: 3 } }
    });
    scenario.define_technology(#{
        id: "total_mobilization", name: "Total mobilization", tier: 8, needs: ["heavy_armor", "mass_production"],
        unlocks: #{ buildings: #{ vehicle_factory: 3 } }
    });
}
