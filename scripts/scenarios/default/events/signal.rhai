// A story in three parts: something underground calls. What was done of it the first time is remembered as
// `view.memory.signal`, for the last part to tell another story.

fn define(scenario) {
    scenario.define_event(#{
        id: "signal", icon: "elevation",
        title: "Something knocks back",
        text: "A drilling crew reports a pulse from under the bedrock, every eleven seconds. It stops when they drill.",
        trigger: |view| if view.turn < 15 { never() } else { about(40) },
        options: [
            #{ id: "listen", text: "Set up a listening post", cost: #{ credits: 60 },
               effect: |view, it| {
                   it.remember("signal", "listened");
                   it.follow("signal_pattern", 6);
               } },
            #{ id: "dig", text: "Dig",
               effect: |view, it| {
                   it.remember("signal", "dug");
                   it.follow("signal_source", 9);
               } },
            #{ id: "fill", text: "Fill in the shaft" }
        ]
    });

    scenario.define_event(#{
        id: "signal_pattern", icon: "notifications",
        title: "It can count",
        text: "The listening post tapped out two, three, five. After eleven seconds came seven.",
        options: [
            #{ id: "go_on", text: "Go on, and start digging",
               effect: |view, it| {
                   it.research(10);
                   it.follow("signal_source", 6);
               } },
            #{ id: "stop", text: "Publish, and leave it at that", effect: |view, it| it.research(20) }
        ]
    });

    scenario.define_event(#{
        id: "signal_source", icon: "deposits",
        title: "The bottom of the shaft",
        text: |view| {
            if view.memory.signal == "listened" {
                "A machine the size of a house, older than the hills above it. It taps out thirteen, and waits."
            } else {
                "A machine the size of a house, older than the hills above it. The drill went through it: it is silent."
            }
        },
        options: [
            #{ id: "reply", text: "Tap out seventeen",
               when: |view| if view.memory.signal == "listened" { true } else { "Nobody listened to it" },
               effect: |view, it| it.unknown(|it| it.chance(75,
                   |it| it.research(60),
                   |it| it.effects(5, #{ production: #{ credits: percent(-15), metals: percent(-15) } })
               )) },
            #{ id: "wire", text: "Wire it to the grid",
               effect: |view, it| it.effects(25, #{ electricity: -1 }) },
            #{ id: "scrap", text: "Take it apart", effect: |view, it| it.gain(#{ metals: 40, uranium: 3 }) }
        ]
    });
}
