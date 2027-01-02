// What happens now and then to any nation that gets by: one of these at a time, by a clock they share.

fn define(scenario) {
    // each ring of it is 12 turns after the last on average, and nothing comes of one in six or so
    scenario.define_event_clock(#{ id: "daily_life", every: 12, nothing: 8 });

    scenario.define_event(#{
        id: "visiting_scholars", clock: "daily_life", icon: "research", again_after: 40,
        title: "Scholars at the gate",
        text: "A dozen scholars on foot, with a cart of books and no money. They offer to work for their keep.",
        trigger: |view| if view.research == () || view.research.queue.is_empty() { never() } else { weight(10) },
        options: [
            #{ id: "host", text: "Give them a house and a library", cost: #{ credits: 80 },
               effect: |view, it| it.research(25) },
            #{ id: "supper", text: "Supper, for a lecture", cost: #{ food: 5 },
               effect: |view, it| it.research(6) },
            #{ id: "decline", text: "Wish them a good journey" }
        ]
    });

    scenario.define_event(#{
        id: "good_harvest", about: "settlement", clock: "daily_life", icon: "food", again_after: 40,
        title: "A good harvest",
        text: |view, city| `The silos of ${city.name} are full, and so are the corridors next to them.`,
        trigger: |view, city| if city.wants.contains("food") { never() } else { weight(10) },
        options: [
            #{ id: "store", text: "Put it aside",
               effect: |view, city, it| it.gain(#{ food: 15 + city.people / 200 }) },
            #{ id: "feast", text: "Hold a feast",
               effect: |view, city, it| it.effects(city, 6, #{ growth: 1 }) },
            #{ id: "sell", text: "Sell it while it is fresh",
               effect: |view, city, it| it.gain(#{ credits: 40 + city.people / 100 }) }
        ]
    });

    scenario.define_event(#{
        id: "black_market", clock: "daily_life", icon: "balance", again_after: 40,
        title: "An offer in a parking lot",
        text: "A man with two phones has crates of rifles to sell, and no questions to answer.",
        trigger: |view| weight(if view.stockpile.credits < 150 { 3 } else { 8 }),
        options: [
            #{ id: "buy", text: "Buy the lot", cost: #{ credits: 100 },
               effect: |view, it| it.chance(70, |it| it.gain(#{ small_arms: 1500, vehicles: 3 })) },
            #{ id: "arrest", text: "Have him arrested",
               effect: |view, it| it.chance(40, |it| it.gain(#{ credits: 50 })) },
            #{ id: "leave", text: "Walk away" }
        ]
    });

    scenario.define_event(#{
        id: "volunteers", about: "settlement", clock: "daily_life", icon: "division", again_after: 50,
        title: "Volunteers",
        text: |view, city| {
            `Eight hundred young people of ${city.name} have formed ranks on the square. Nobody asked them to.`
        },
        // those it could raise divisions out of
        trigger: |view, city| if (city.recruits ?? 0) < 800 { never() } else { weight(10) },
        options: [
            #{ id: "arm", text: "Arm them", cost: #{ small_arms: 2000 },
               effect: |view, city, it| {
                   it.people(city, -800);
                   it.unit(city, "infantry_division");
               } },
            #{ id: "works", text: "Hand them shovels",
               effect: |view, city, it| it.effects(city, 8, #{ cost: percent(-10) }) },
            #{ id: "home", text: "Send them home", effect: |view, city, it| it.effects(city, 4, #{ growth: 1 }) }
        ]
    });
}
