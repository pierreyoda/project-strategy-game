// What there is to say of raiders.

// The raids there are on it, one alert each: soon while they gather, now once they are on their way. A click goes to
// what they are after, then to where they come from if that is known.
fn announced(view, alerts) {
    for raid in view.raids {
        let is_out = raid.sets_out_in <= 0;
        let rows = [#{ label: raid.raiders, note: `from the ${raid.side}` }];
        if raid.count != () {
            rows.push(#{ label: "Raiders", value: raid.count });
        }
        let opens = [#{ tile: raid.target }];
        if raid.lair != () {
            opens.push(#{ tile: raid.lair });
        }
        alerts.raise(#{
            id: `raid_${raid.from}_${raid.target.q}_${raid.target.r}`,
            level: if is_out { "critical" } else { "warning" },
            icon: "raid",
            title: `Raid on ${name_of(view, raid.target)}`,
            figure: if is_out { "on its way" } else { in_turns(raid.sets_out_in) },
            text: if is_out {
                "They go home once they have sacked a settlement, or lost enough."
            } else {
                "They gather at their lair, then set out together."
            },
            rows: rows,
            opens: opens
        });
    }
}

// The truces that are about to end, a few turns ahead.
fn truces_ending(view, alerts) {
    for truce in view.truces {
        if truce.turns <= 3 {
            alerts.raise(#{
                id: `truce_${truce.from}`,
                level: "warning",
                icon: "raid",
                title: `The truce with the ${truce.kind} ends`,
                figure: if truce.turns == 1 { "last turn" } else { `${truce.turns} turns left` },
                text: "From then on, they may raid us again."
            });
        }
    }
}

// What stands on a tile of its own, by name.
fn name_of(view, tile) {
    for settlement in view.settlements {
        if settlement.tile.q == tile.q && settlement.tile.r == tile.r {
            return settlement.name;
        }
    }
    "an outpost"
}

fn in_turns(turns) {
    if turns == 1 { "next turn" } else { `in ${turns} turns` }
}
