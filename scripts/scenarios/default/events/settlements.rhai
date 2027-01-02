// What a settlement's troubles lead to.

fn define(scenario) {
    scenario.define_event(#{
        id: "crowded_quarters", about: "settlement", icon: "population", again_after: 40,
        title: "No room left",
        text: |view, city| {
            `Families sleep in the stairwells of ${city.name}, and the queue for a flat goes round the block twice.`
        },
        trigger: |view, city| {
            if city.people < city.housing {
                return never();
            }
            about(if city.stage == "town" || city.stage == "city" { 12 } else { 25 })
        },
        options: [
            #{ id: "shelters", text: "Put up shelters",
               cost: |view, city| #{ credits: 40 + city.people / 50 },
               effect: |view, city, it| it.effects(city, 12, #{ housing: percent(20) }) },
            #{ id: "offices", text: "Have them sleep in the offices",
               effect: |view, city, it| it.effects(city, 8, #{ housing: percent(10), taxes: percent(-25) }) },
            #{ id: "wait", text: "They will manage",
               effect: |view, city, it| it.chance(40, |it| it.people(city, percent(-10))) }
        ]
    });

    scenario.define_event(#{
        id: "strained_grid", icon: "unpowered", again_after: 50,
        title: "The lights are flickering",
        text: |view| {
            `All ${view.power.supply} units of electricity are spoken for. The engineers ask people not to cook all at once.`
        },
        trigger: |view| if view.power.supply < 6 || view.power.balance > 0 { never() } else { about(25) },
        options: [
            #{ id: "turbines", text: "Buy spare turbines", cost: #{ credits: 120, metals: 40 },
               effect: |view, it| it.effects(15, #{ electricity: -1 }) },
            #{ id: "ration", text: "Ration it",
               effect: |view, it| it.effects(8, #{ taxes: percent(-20) }) },
            #{ id: "hope", text: "Ask them nicely",
               // what its plants make aside: it would be short of electricity for good
               effect: |view, it| it.chance(50, |it| it.effects(6, #{
                   production: #{ credits: percent(-15), metals: percent(-15) }
               })) }
        ]
    });

    scenario.define_event(#{
        id: "mayors_scandal", about: "settlement", icon: "mayor", again_after: 60,
        title: |view, city| `The ${city.mayor.name} affair`,
        text: |view, city| {
            let mayor = city.mayor.name;
            `The accounts of ${city.name} list a yacht, and no shore to moor it at. ${mayor} calls it a clerical error.`
        },
        trigger: |view, city| {
            if city.mayor == () || city.stage == "foothold" {
                return never();
            }
            about(if city.mayor.traits.contains("corrupt") { 30 } else { 150 })
        },
        options: [
            #{ id: "hush", text: "Settle it quietly", cost: #{ credits: 100 },
               effect: |view, city, it| it.chance(25, |it| it.effects(city, 10, #{ taxes: percent(-25) })) },
            #{ id: "replace", text: "Ask for a resignation",
               effect: |view, city, it| it.replace_mayor(city) },
            #{ id: "stand_by", text: "Believe the clerical error",
               effect: |view, city, it| it.effects(city, 10, #{ taxes: percent(-25), growth: -1 }) }
        ]
    });
}
