// What happens to nations without anyone having ordered it, a theme to a file next to this one: to add a theme, write
// its file and have it defined below.
//
// An event happens at the end of a turn, and its nation answers it before it ends the next one. Rivals have the same.
//
// scenario.define_event(#{
//     id: "flood",
//     about: "settlement",      // or "unit", or "nation", which it is unless it says
//     icon: "warning",          // by the names of `client/src/shared/ui/icons.ts`
//     title: .., text: ..,      // as they are, or functions
//     again_after: 40,          // the turns before it may happen to the same nation again: once, unless it says
//     trigger: |view, city| ..,
//     options: [#{ id: "dam", text: "Build a dam", cost: #{ credits: 50 }, when: .., effect: |view, city, it| .. }]
// });
//
// - Its functions are handed the `view` of the nation it happens to, as the AI's scripts have it but without the map,
//   then the settlement or the unit it is about, if it is.
//
// - `trigger` says when it comes, as things stand: `never()` for not now, `about(20)` for in about 20 turns, were things
//   to stay as they are, or `now()`. Each event has a clock for each settlement or unit it may happen to, and the longer
//   it has not come, the likelier it is to. `never()` stops the clock, and it goes on from there.
// - With a `clock: "daily_life"` it shares one with others, and only one of them comes as it rings: `trigger` then says
//   how likely it is to be that one, `weight(10)`, or `never()`. What happens every day goes there, for a scenario with
//   more of it to be more varied and not busier.
// - With an `on: "settlement_taken"` it comes after something happened, every time or `chance(30)` times out of 100.
//   There are settlement_founded, settlement_taken, settlement_lost, outpost_taken, outpost_lost, unit_lost,
//   technology_discovered and raid_gathering.
// - With none of those, it only comes after another has it `follow`.
//
// - An option costs its `cost`, a function if need be, and is there `when` that returns true. Text says why it cannot be
//   chosen, and false leaves it out. One of them at least has neither, for whoever can choose no other.
// - `effect` says what it does, through the `it` it is handed last. All is shown before it is chosen, odds included:
//       it.gain(#{ credits: 50 })                     as far as there is room for it
//       it.lose(#{ food: 5 })                         as far as there is any: what has to be paid is a `cost`
//       it.people(city, 200)                          or -200, or percent(-10)
//       it.effects(city, 10, #{ taxes: percent(5) })  for 10 turns, this one included, written like a trait's
//       it.effects(10, #{ growth: 1 })                the same in all its settlements
//       it.unit(city, "infantry_division")            if there is room around the settlement
//       it.companies(unit, -1)                        or 1, for one it lost to come back
//       it.replace_mayor(city)
//       it.research(20)                               points for what it researches
//       it.truce("bandits", 30, 50)                   raiders leave it alone for 30 turns, and get 50 of strength out of it
//       it.chance(40, |it| .., |it| ..)               the one 40 times out of 100, or else the other, or nothing
//       it.unknown(|it| ..)                           not told before it is chosen
//       it.follow("riot", 5)                          another event, 5 turns later, about the same or about a third `city`
//       it.remember("signal", "dug")                  for `view.memory.signal` of every event from then on
//       it.nothing()                                  for it to be said
//
// One whose script fails is withdrawn for the rest of the game, and the log of the game says why.
import "scenarios/default/events/conquest" as conquest;
import "scenarios/default/events/daily_life" as daily_life;
import "scenarios/default/events/divisions" as divisions;
import "scenarios/default/events/raiders" as raiders;
import "scenarios/default/events/settlements" as settlements;
import "scenarios/default/events/signal" as signal;

// TODO: placeholder figures, here and in the events, to tune by playing.
fn define(scenario) {
    // one that comes by a clock leaves 3 turns without another; those that follow others or come at once do not wait
    scenario.define_event_pace(#{ quiet_turns: 3, most_a_turn: 3 });
    conquest::define(scenario);
    daily_life::define(scenario);
    divisions::define(scenario);
    raiders::define(scenario);
    settlements::define(scenario);
    signal::define(scenario);
}
