// What there is to say of the settlements it lost.

// Those a rival took since the player's last turn, and that they have not taken back.
fn lost(view, alerts) {
    let lost = view.settlements_lost;
    if lost.is_empty() {
        return;
    }
    alerts.raise(#{
        id: "settlement_lost",
        level: "critical",
        icon: "settlement",
        title: if lost.len() == 1 { "Settlement lost" } else { "Settlements lost" },
        figure: `${lost.len()}`,
        rows: lost.map(|settlement| #{ label: settlement.name }),
        opens: lost.map(|settlement| #{ tile: settlement.tile })
    });
}
