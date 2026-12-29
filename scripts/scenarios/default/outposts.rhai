// The outposts: they belong to no settlement, and are built on any empty tile in sight and in supply,
// away from rivals and their land, with no deposit under it. One out of supply stops working, and its
// works wait. While it works, a level may:
//   - carry `supply` on, as far as so many movement points around it, once supply reaches it;
//   - see `sight` tiles around it, 2 unless it says;
//   - open the land next to it to extractors, with `opens_land`;
//   - stop the units of rivals next to it, and their supply, with `stops_rivals`;
//   - make a division of its nation's that stands on it harder to attack: it `shelters` it, by how much it
//     lowers the odds (see `combat.rhai`).
// TODO: placeholder figures, to tune with the economy and with combat.
fn define(scenario) {
    scenario.define_outpost_template(#{
        id: "extraction_node",
        levels: [
            #{ cost: #{ credits: 200, metals: 100 }, turns: 3,
               maintenance: #{ credits: 2, electricity: 1 }, opens_land: true }
        ]
    });
    // Cheap, and a line of them needs no electricity: an army crosses the map only as fast as its supply does.
    scenario.define_outpost_template(#{
        id: "logistics_node",
        levels: [
            #{ cost: #{ credits: 100, metals: 40 }, turns: 3,
               maintenance: #{ credits: 1 }, supply: 5 },
            #{ cost: #{ credits: 160, metals: 70 }, turns: 4,
               maintenance: #{ credits: 2, electricity: 1 }, supply: 8 },
            #{ cost: #{ credits: 260, metals: 120 }, turns: 5,
               maintenance: #{ credits: 3, electricity: 2 }, supply: 10 }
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
    scenario.define_outpost_template(#{
        id: "fort",
        levels: [
            #{ cost: #{ credits: 300, metals: 200 }, turns: 4,
               maintenance: #{ credits: 3 }, sight: 3, stops_rivals: true, shelters: 2 }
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
    // division's vehicles: a heavy one's take a vehicle factory.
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
}

// What a nation's next outpost costs on top of its template's price. `nation` is #{ outposts }: how
// many it has already, of any kind, those being built included. Returns #{ cost } - or `throw` why it
// cannot have one more, the reason its order is refused with.
// TODO: placeholder figures, to tune with the economy.
fn outpost(nation) {
    let n = nation.outposts;
    #{ cost: #{ credits: 25 * n, metals: 10 * n } }
}
