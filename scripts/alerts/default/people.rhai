// What there is to say of its people.

fn housing(view, alerts) {
    let full = view.settlements.filter(|settlement| settlement.people > 0 && settlement.people >= settlement.housing);
    if full.is_empty() {
        return;
    }
    alerts.raise(#{
        id: "population_full",
        level: "warning",
        icon: "population",
        title: "Population full",
        figure: if full.len() == 1 { "1 settlement" } else { `${full.len()} settlements` },
        text: "Nobody more can move in: every home is taken.",
        rows: full.map(|settlement| #{ settlement: settlement.id, value: settlement.people, of: settlement.housing }),
        opens: full.map(|settlement| #{ settlement: settlement.id, page: "people" })
    });
}
