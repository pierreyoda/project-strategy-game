// What there is to say of its divisions.

// Those a rival attacked since the player's last turn: a click goes from one to the next.
fn attacked(view, alerts) {
    let attacked = view.units_attacked;
    if attacked.is_empty() {
        return;
    }
    let standing = attacked.filter(|division| !division.destroyed);
    let destroyed = attacked.len() - standing.len();
    alerts.raise(#{
        id: "attacked",
        level: "critical",
        icon: "attack",
        title: if attacked.len() == 1 { "Division attacked" } else { "Divisions attacked" },
        figure: if destroyed > 0 { `${destroyed} destroyed` } else { `${attacked.len()}` },
        rows: attacked.map(|division| #{
            division: division.type,
            tile: division.tile,
            note: what_happened(division)
        }),
        opens: standing.map(|division| #{ unit: division.id })
    });
}

// "1 company lost, 2 suppressed, fell back".
fn what_happened(division) {
    if division.destroyed {
        return "destroyed";
    }
    let told = [];
    if division.lost > 0 {
        told.push(if division.lost == 1 { "1 company lost" } else { `${division.lost} companies lost` });
    }
    if division.suppressed > 0 {
        told.push(`${division.suppressed} suppressed`);
    }
    told.push(if division.fell_back { "fell back" } else { "held" });
    let text = "";
    for part in told {
        text += if text == "" { part } else { ", " + part };
    }
    text
}
