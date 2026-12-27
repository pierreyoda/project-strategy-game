// What there is to say of its electricity.

fn electricity(view, alerts) {
    let power = view.power;
    let alert = #{ id: "electricity", opens: [#{ panel: "electricity" }] };
    if !power.short.is_empty() || !power.dark.is_empty() {
        alert.level = "critical";
        alert.icon = "unpowered";
        alert.title = "No more electricity";
        alert.figure = `${-power.balance} short`;
        // a settlement cannot be switched off: with nothing else short, the turn does end
        alert.text = if power.short.is_empty() {
            "There is not enough for every settlement. In the dark, its works wait and nobody more comes."
        } else {
            "There is not enough for everything. The turn can't end until enough is switched off."
        };
        alert.rows = going_without(view) + power_coming(view);
    } else if runs_low(power) {
        alert.level = "warning";
        alert.icon = "electricity";
        alert.title = "Electricity is low";
        alert.figure = if power.balance == 0 { "None to spare" } else { `${power.balance} to spare` };
        alert.text = `${power.supply} made each turn, ${power.demand} drawn. ` + if power.balance + power.coming < 0 {
            "What is being built will take more than is left."
        } else {
            "Another building may leave some without."
        };
        alert.rows = power_coming(view);
    } else {
        return;
    }
    alerts.raise(alert);
}

// Whether there is enough electricity, but hardly: 1 left at most, or less than a tenth of what is made;
// or not enough any more once the works under way are done.
fn runs_low(power) {
    power.demand > 0
        && (power.balance <= 1 || power.balance * 10 < power.supply || power.balance + power.coming < 0)
}

// A line for each building and settlement going without, with what it asks for.
fn going_without(view) {
    let rows = [];
    let buildings = view.buildings + view.outposts + view.outbuildings;
    for id in view.power.short {
        let building = buildings.find(|building| building.id == id);
        rows.push(#{ building: id, note: "goes without", change: power_at(view, building, building.level) });
    }
    for id in view.power.dark {
        let settlement = view.settlements.find(|settlement| settlement.id == id);
        rows.push(#{ settlement: id, note: "in the dark", change: -settlement.level.electricity });
    }
    rows
}

// A line for each works under way that will change what electricity there is.
fn power_coming(view) {
    let rows = [];
    for building in view.buildings + view.outposts + view.outbuildings {
        if building.works == () || building.switched_off {
            continue;
        }
        let change = power_at(view, building, building.level + 1) - power_at(view, building, building.level);
        if change != 0 {
            // out of supply, its works wait
            let note = if building.cut_off { "cut off" } else { in_turns(building.works.turns_left) };
            rows.push(#{ building: building.id, note: note, change: change });
        }
    }
    for settlement in view.settlements {
        if settlement.works == () || settlement.next_level == () {
            continue;
        }
        let change = settlement.level.electricity - settlement.next_level.electricity;
        if change != 0 {
            rows.push(#{ settlement: settlement.id, note: in_turns(settlement.works.turns_left), change: change });
        }
    }
    rows
}

// What a building adds to its nation's electricity at a level: below zero, what it draws. Nothing at
// level 0, as it is first being built.
fn power_at(view, building, level) {
    if level == 0 {
        return 0;
    }
    let templates = view.templates_of(building.settlement);
    let figures = templates.find(|template| template.id == building.template).levels[level - 1];
    amount(figures.production, "electricity") - amount(figures.maintenance, "electricity")
}

// How much of a resource a set of figures holds: none when it does not name it.
fn amount(figures, resource) {
    let value = figures[resource];
    if value == () { 0 } else { value }
}

fn in_turns(turns) {
    if turns == 1 { "next turn" } else { `in ${turns} turns` }
}
