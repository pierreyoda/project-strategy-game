// What the player is alerted to, along the top of the screen.
//
// Run every time the player is shown the world: after each of their orders, and after each turn. It
// reads the view an AI script reads, but for the map itself - what is on a tile, supply, land, where
// units can go - and all it can do is raise alerts:
//
//     alerts.raise(#{
//         id: "population_full",         // tells it from the others, and from one time to the next
//         level: "warning",              // "critical", something goes wrong now; "warning", it soon
//                                        // will; "notice", something could be done
//         icon: "population",            // one of the client's `icons`, in `icons.ts`
//         title: "Population full",
//         figure: "2 settlements",       // optional, like all that follows: the gist of it in figures
//         text: "Nobody more can ...",
//         rows: [...],                   // its details, a line each
//         opens: [...]                   // where a click goes: first the one, then the next
//     });
//
// A row is about a `settlement` or a `building`, by its ID, or about a `division`, by its type and the `tile`
// it is on - the client names them - or about whatever its `label` says. It may have a `note` after its name, and ends in a `value`, with or without the most it
// can be, `of`; or in a `change`, more or less of something.
//
// A place to open is a panel, #{ panel: "electricity" } or "research", a unit, #{ unit: 7 }, a `tile` of the map,
// #{ tile: offset(4, 2) }, or a side of a settlement, #{ settlement: 3, page: "people" } - or "districts",
// "balance", "divisions" or "mayor". An alert with several shows how many.
//
// The player can put away a warning or a notice. It is back once it is more pressing, leads somewhere it did
// not, or was no longer raised and is again: so an alert that gets worse keeps its `id`.
import "alerts/default/divisions" as divisions;
import "alerts/default/electricity" as electricity;
import "alerts/default/people" as people;
import "alerts/default/raids" as raids;
import "alerts/default/research" as research;
import "alerts/default/settlements" as settlements;

fn alerts(view, alerts) {
    raids::announced(view, alerts);
    raids::truces_ending(view, alerts);
    settlements::lost(view, alerts);
    divisions::attacked(view, alerts);
    electricity::balance(view, alerts);
    people::housing(view, alerts);
    research::idle(view, alerts);
}
