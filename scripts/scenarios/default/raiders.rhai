// Raiders: bandits and aliens, who live off what the nations have. They take nothing and keep nothing: they raid,
// sack and go home.
//
// Each side lives in lairs, by the nations. As its turn begins, a lair gathers strength - how much, `threat` says, out
// of how the nation nearest to it is doing - and spends it on raiders: those it sends on raids, and guards in place of
// those it lost. Whoever enters a lair destroys it, with all its raiders.
//
// It is guarded from the start, by a strong unit to begin with, for clearing one to be a risk: no scout gets past it
// alone. In supply, an infantry division has the better of gun trucks two times out of three, and loses three companies to
// them; a brute takes two. A camp stands just out of reach of a capital's supply: it takes a logistics node to fight there
// for more than two turns.
//
// Strength is counted so that a band of bandits is worth 100. Against a city, one infantry division holds off three
// bands most of the time and four of them seldom; two divisions hold off four, and three of them six. Three swarms are
// too much for a single one: two divisions hold them off more often than not, and three nearly always.
//
// How many come matters far more than how they recover: over 48 duels, raids of two aliens took one city out of thirty,
// those of three one out of four, and those of four more than half.
// TODO: first figures, from simulated fights, to tune by playing.
fn define(scenario) {
    // They go on foot or nearly, attack the better the more of them there are around their target (see the `pack` of
    // `combat.rhai`), and never go short. By a lair, they recover as their `recovery` says; anywhere else, only as many
    // companies as `off_the_land` says, for a raid that is fought for long to wear down. No settlement raises any.
    scenario.define_unit_template(#{
        id: "bandit_band", movement: 3, sight: 2,
        companies: 4, attack: 2, defence: 1, recovery: 2, in_packs: true, off_the_land: 1
    });
    scenario.define_unit_template(#{
        id: "bandit_gun_trucks", movement: 5, sight: 3,
        companies: 4, attack: 3, defence: 2, recovery: 2, in_packs: true, off_the_land: 1
    });
    scenario.define_unit_template(#{
        id: "alien_swarm", movement: 3, sight: 2, climbs: true,
        companies: 6, attack: 2, defence: 1, recovery: 3, in_packs: true, off_the_land: 1
    });
    scenario.define_unit_template(#{
        id: "alien_brute", movement: 2, sight: 2, armored: true,
        companies: 5, attack: 5, defence: 3, recovery: 2, in_packs: true, off_the_land: 1
    });

    scenario.define_raiders(#{
        // no lair is founded this near a city or an outpost, in tiles, nor in sight of anyone: outposts hold the land
        clear_of: 6,
        // nor this near another lair
        apart: 5,
        // nor by a nation that has so many around already
        most: 4,
        // a raid gathers for so many turns before it sets out: the warning its target has
        gathers: 3,
        // it turns back after so many
        lasts: 15,
        // a nation has so many on its hands at once
        at_once: 1,
        // is left alone for so many turns once one is over
        respite: 10,
        // and a city that was sacked is left alone for so many turns
        spared: 15
    });

    // As a game starts, each nation has one of each side `near` its capital, as far for all of them: so many movement
    // points away, of which infantry has two a turn. Another stands `midway` between two nations, of that level.
    //
    // What a unit takes of a lair is its `strength`, and it goes on raids from so high a `level` on.
    //
    // At each level, a lair `keeps` so much strength at most, `sends` so many raiders at once, has some `guards` around
    // it, there from the start and never on raids, `rises_after` so many turns and, if it `spreads`, founds another so
    // far on foot. What is found there is its `reward`, and what its raiders stole. One that is cleared `returns` in the
    // end, somewhere around the capital.
    scenario.define_lair(#{
        raiders: "bandits", name: "Bandits",
        id: "bandit_camp",
        units: #{
            bandit_band: #{ strength: 100 },
            bandit_gun_trucks: #{ strength: 180, level: 2 }
        },
        near: #{ nearest: 6, farthest: 10 },
        returns: #{ after: 30, nearest: 6, farthest: 12 },
        levels: [
            #{ supply: 2, sight: 2, stops_rivals: false,
               keeps: 300, sends: 3, guards: ["bandit_gun_trucks"], rises_after: 35,
               reward: #{ goods: #{ credits: 200, metals: 100 } } },
            #{ supply: 3, sight: 2, stops_rivals: false,
               keeps: 400, sends: 4, guards: ["bandit_gun_trucks", "bandit_band"], rises_after: 45,
               reward: #{ goods: #{ credits: 400, metals: 200 } } },
            #{ supply: 3, sight: 3, stops_rivals: false, shelters: 1,
               keeps: 700, sends: 7, guards: ["bandit_gun_trucks", "bandit_gun_trucks"],
               reward: #{ goods: #{ credits: 700, metals: 350 } } }
        ]
    });
    scenario.define_lair(#{
        raiders: "aliens", name: "Aliens",
        id: "alien_nest",
        units: #{
            alien_swarm: #{ strength: 150 },
            alien_brute: #{ strength: 280, level: 2 }
        },
        near: #{ nearest: 10, farthest: 16 },
        midway: 2,
        levels: [
            #{ supply: 2, sight: 2, stops_rivals: false,
               keeps: 450, sends: 3, guards: ["alien_brute"], rises_after: 45,
               reward: #{ research: 30 } },
            #{ supply: 3, sight: 2, stops_rivals: false,
               keeps: 600, sends: 4, guards: ["alien_brute", "alien_swarm"], rises_after: 45,
               reward: #{ research: 80 } },
            #{ supply: 3, sight: 3, stops_rivals: false, shelters: 1,
               keeps: 750, sends: 5, guards: ["alien_brute", "alien_brute"],
               spreads: #{ after: 40, nearest: 5, farthest: 7 },
               reward: #{ research: 160 } }
        ]
    });
}

// The strength a lair gathers in a turn. `lair` is #{ raiders, level, turn, settlements, people, industry, riches }:
// whose it is, and what the nation nearest to it has - its settlements, its people, the levels of all its buildings
// and its credits. Time alone makes raiders stronger; riches in stock attract the bandits, and industry angers the
// aliens.
fn threat(lair) {
    let drawn = if lair.raiders == "bandits" { lair.riches / 300 } else { lair.industry / 6 };
    8 + lair.turn / 15 + if drawn > 10 { 10 } else { drawn }
}

// What becomes of a settlement raiders enter. `settlement` is as for `captured` in `conquest.rhai`. So much of each
// stock of its nation is `stolen`, out of 100, and so many of its people are `leaving`; so many of its buildings are
// `razed`, and the lair the raiders come from gets so much `strength`.
fn sacked(settlement) {
    #{ stolen: #{ credits: 25, metals: 25 }, leaving: 15, razed: 1, strength: 100 }
}
