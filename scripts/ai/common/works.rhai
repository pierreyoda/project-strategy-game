// What its army has its economy keep going: whether something could run, and when it is of no use for now.

// Whether what a building uses up comes in, electricity included: credits are for whoever pays to see to.
fn can_run(view, level) {
    lacks(view, level) == ()
}

// Of what a building uses up, what does not come in: `()` when all of it does.
fn lacks(view, level) {
    for resource in level.maintenance.keys() {
        let used = level.maintenance[resource];
        let spare = if resource == "credits" {
            used
        } else if resource == "electricity" {
            view.power.balance + view.power.coming
        } else {
            view.income[resource] ?? 0
        };
        if spare < used {
            return resource;
        }
    }
    ()
}

// The factory to switch off, for nothing it makes fits any more and it is paid and lit all the same, or to switch on again,
// once what is left would fit without it: `#{ building, on }`, `()` for none.
fn to_switch(view) {
    for factory in view.outbuildings {
        let maker = view.outbuilding_templates.find(|template| template.id == factory.template);
        if maker == () || factory.level == 0 || factory.works != () || factory.cut_off {
            continue;
        }
        let level = maker.levels[factory.level - 1];
        let full = false;
        for resource in level.production.keys() {
            let most = view.storage[resource];
            full = most != () && (view.stockpile[resource] ?? 0) >= most;
        }
        if factory.switched_off {
            if !full && can_run(view, level) {
                return #{ building: factory.id, on: true };
            }
        } else if full {
            return #{ building: factory.id, on: false };
        }
    }
    ()
}
