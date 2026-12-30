// What people live by. A turn, a unit of food feeds `per_food` of them and one of water `per_water`,
// a unit begun being used up; `per_credit` pay a credit between them, and `per_research` make a research
// point: enough for what `research.rhai` has first. A settlement whose people are fed, lit and have room
// grows by `growth` percent - on what the turn makes of food and water beyond its use, never on the stock.
// One that cannot feed or house them all loses `leaving` percent. Either way `fewest` at least come or go.
// A district houses `district_housing` once laid out, on top of what its settlement's level and its
// buildings do; and `founders` settle a new foothold.
// TODO: placeholder figures, to tune with the economy.
fn define(scenario) {
    scenario.define_population(#{
        per_food: 1000, per_water: 2000, per_credit: 400, per_research: 1000,
        growth: 4, leaving: 5, fewest: 10,
        district_housing: 500, founders: 100
    });
}
