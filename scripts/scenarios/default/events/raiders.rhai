// What raiders ask for, and what comes of it.
//
// Aliens take no money. Bandits do: as they gather for a raid, they name a price to go elsewhere, more each time it was
// paid. What they get makes them stronger for the next one.

fn define(scenario) {
    scenario.define_event(#{
        id: "ransom", on: "raid_gathering", icon: "raid", again_after: 1,
        title: "A price to go elsewhere",
        text: |view| if ransoms(view) == 0 {
            "Bandits gather for a raid on us. Their envoy says they could just as well go elsewhere, and names a sum."
        } else {
            "The same envoy, in a better coat. Bandits gather for a raid on us, and the price has gone up."
        },
        trigger: |view| if view.raids.some(|raid| raid.kind == "bandits") { now() } else { never() },
        options: [
            #{ id: "pay", text: "Pay them", cost: |view| #{ credits: price(view) },
               effect: |view, it| {
                   it.truce("bandits", truce(), price(view) / 2);
                   it.remember("ransoms", ransoms(view) + 1);
               } },
            #{ id: "refuse", text: "Send the envoy back" }
        ]
    });
}

// How many turns it buys.
fn truce() { 30 }

// How many times the nation paid so far.
fn ransoms(view) { view.memory.ransoms ?? 0 }

// The older the game the richer they think everyone is, and half as much again for each time it was paid: 110 credits
// by turn 30, 210 by turn 60 and 350 by turn 95.
fn price(view) {
    (80 + view.turn) * (2 + ransoms(view)) / 20 * 10
}
