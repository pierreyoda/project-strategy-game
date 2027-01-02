// What taking a settlement leads to.

fn define(scenario) {
    scenario.define_event(#{
        id: "refugees", about: "settlement", on: "settlement_taken", icon: "population", again_after: 10,
        title: "Refugees on the road",
        text: |view, city| {
            `Those who fled ${city.name} ahead of our divisions are back in sight of it, with all they could carry.`
        },
        options: [
            #{ id: "welcome", text: "Open the gates, and the kitchens", cost: #{ food: 15 },
               effect: |view, city, it| it.people(city, percent(20)) },
            #{ id: "camp", text: "Have them camp outside",
               effect: |view, city, it| {
                   it.people(city, percent(10));
                   it.effects(city, 8, #{ growth: -2 });
               } },
            #{ id: "turn_away", text: "Turn them away",
               effect: |view, city, it| it.chance(30, |it| it.effects(city, 8, #{
                   production: #{ credits: percent(-20), metals: percent(-20) }
               })) }
        ]
    });
}
