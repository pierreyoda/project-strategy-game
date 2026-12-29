// The market every nation has, where it buys and sells goods for credits. Each has prices of its own, which only
// its own trades move.
//
// A good changes hands by the `lot`: `buy` is what one usually costs, `sell` what one usually brings in. How the
// prices move is in percent of the usual one: each lot bought makes the next one dearer by a `step` and each lot
// sold makes it cheaper by as much, between the `lowest` and the `highest`, and every turn brings a price back
// by its `recovery`: that much of the way left.
//
// It is a way out for a nation that runs short, not a way to do without mines and factories: hence what lies
// between buying and selling, and the price of all but the metals. Those are at 4 credits each, less or plus 30%:
// at 5, a recycling plant would earn more by selling what it makes than it costs.
// TODO: placeholder prices, to tune with the economy.
fn define(scenario) {
    scenario.define_market(#{
        step: 2, recovery: 5, lowest: 20, highest: 300,
        goods: #{
            metals: #{ lot: 10, buy: 52, sell: 28 },
            oil: #{ lot: 5, buy: 40, sell: 10 },
            uranium: #{ lot: 1, buy: 40, sell: 10 },
            small_arms: #{ lot: 100, buy: 25, sell: 3 },
            vehicles: #{ lot: 1, buy: 110, sell: 15 }
        }
    });
}
