// The levels of a settlement. It is founded a foothold, and raised when its nation orders it: that
// takes `people` living there, then `cost` at once and `turns` of works. A level is never lost,
// whatever becomes of its people. At each, it houses `housing` people itself, takes so many `districts`
// at most, and draws `electricity` every turn: it is served before any building but the plants, and
// cannot be switched off - one left in the dark does no works. It supplies the land around it as far
// as `supply` movement points go: hills and forests shorten it, water and a rival's unit stop it. A
// unit out of supply does not bring its suppressed companies back, and from its second turn there has
// half its movement.
//
// Its districts come with its level and with its people both: `from` that many once raised, then one more
// for every `per` people beyond those the level takes, up to `to`. A plain number is as many whoever lives
// there. People who leave take none away: a settlement with more than it may have lays out no other. They
// fill the six tiles next to it, then the twelve around those, water and what is built on aside.
//
// A level with `recruits_above` raises divisions, one at a time, out of its people beyond that many.
// TODO: placeholder figures, to tune with the economy.
fn define(scenario) {
    scenario.define_settlement_levels(#{
        foothold: #{ housing: 1500, electricity: 1, supply: 5,
                     districts: #{ from: 1, to: 2, per: 500 } },
        colony: #{ people: 1000, cost: #{ credits: 300, metals: 150 }, turns: 4,
                   housing: 3000, electricity: 2, supply: 5, recruits_above: 1000,
                   districts: #{ from: 4, to: 6, per: 1500 } },
        town: #{ people: 5000, cost: #{ credits: 800, metals: 400 }, turns: 6,
                 housing: 8000, electricity: 4, supply: 5, recruits_above: 1000,
                 districts: #{ from: 7, to: 10, per: 4000 } },
        city: #{ people: 20000, cost: #{ credits: 2000, metals: 1000 }, turns: 10,
                 housing: 20000, electricity: 8, supply: 5, recruits_above: 1000,
                 districts: #{ from: 11, to: 18, per: 4000 } }
    });
}

// What a settlement's next district costs and takes. A district is a building slot it lays out on one
// of the two rings around it, and any building but an extractor stands on one. `settlement` is
// #{ districts, stage, capital, population }: the districts it has, those being laid out included;
// `stage`, the level it was raised to, "foothold" to "city"; `capital`, whether its nation rules from
// it. Returns #{ cost, turns } - or `throw` why it cannot have one, the reason its order is refused
// with. It is not asked about a settlement with all the districts its level and its people allow.
// TODO: placeholder figures, to tune with the economy.
fn district(settlement) {
    let n = settlement.districts;
    #{ cost: #{ credits: 100 + 50 * n, metals: 40 + 20 * n }, turns: 2 + n / 2 }
}
