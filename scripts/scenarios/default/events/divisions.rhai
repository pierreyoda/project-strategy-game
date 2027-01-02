// What the nation's divisions have to say.

fn define(scenario) {
    scenario.define_event(#{
        id: "unpaid_division", about: "unit", icon: "division", again_after: 25,
        title: "A division wants its pay",
        text: "The quartermaster has run out of excuses, and the soldiers have started to count the rifles.",
        trigger: |view, unit| if unit.unpaid { about(4) } else { never() },
        options: [
            #{ id: "provisions", text: "Pay them in provisions", cost: #{ food: 20, water: 10 },
               effect: |view, unit, it| it.nothing() },
            #{ id: "rifles", text: "Let them sell rifles", cost: #{ small_arms: 600 },
               effect: |view, unit, it| it.gain(#{ credits: 30 }) },
            #{ id: "promise", text: "Promise them double, later",
               effect: |view, unit, it| it.chance(60, |it| it.companies(unit, -1)) }
        ]
    });
}
