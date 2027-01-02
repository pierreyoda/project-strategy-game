// How raiders play, whichever side they are: bandits, aliens. What sets them apart is all in `weights`.
//
// Each turn, in this order:
// - their lairs: one that has gathered enough for it sends a raid: `raids` picks on whom, and with what. Until it sets
//   out, and while there is none, its raiders stay around it.
// - their guards: one of those at home always stands on the lair, and goes back there when it was driven off.
// - their fights: whoever could attack anything does, when `ai/common/battle` finds it worth it, an attack at a time.
//   Those around a lair go for who comes near it, and no further. Whoever stands on it only strikes from there.
// - their raids: everyone marches so as to be there together. One that took too much turns back, on a side that minds.
// - the others, on their way back, keep away from everyone.
//
// They found no lair and raise no guard: the rules see to it, wherever there is room and strength for it. Nor do guards
// ever go on a raid: those who do come out for it.

import "ai/common/battle" as battle;
import "ai/common/threat" as threat;
import "ai/raiders/marches" as marches;
import "ai/raiders/raids" as raids;
import "ai/raiders/weights" as weights;

fn plan(view, orders, rng) {
    let figures = weights::of(view.side);
    let survey = threat::survey(view);
    // called again each time they fought
    if view.memory.ordered != view.turn {
        orders.remember("ordered", view.turn);
        raids::order(view, orders, survey, figures);
    }
    if view.units.is_empty() {
        return;
    }
    let bands = marches::bands(view, orders, survey, figures);
    let ordered = orders.count;
    marches::keep_watch(view, orders, view.board, survey);
    if orders.count > ordered {
        orders.look_again();
        return;
    }

    let fight = #{
        figures: figures.fights,
        prizes: marches::prizes(view, bands, figures),
        survey: survey,
        // whoever paid them is none to attack already, by the rules
        spared: [],
        roles: marches::roles(view, bands),
        grounds: marches::grounds(view)
    };
    if battle::engage(view, orders, fight) {
        orders.look_again();
        return;
    }

    let field = view.board;
    for band in bands {
        let march = marches::go_on(view, orders, field, band, survey);
        if !march.done {
            orders.look_again();
            return;
        }
        field = march.field;
    }
    // whoever set out may have left it to nobody
    field = marches::keep_watch(view, orders, field, survey);
    if !marches::come_back(view, orders, field, survey) {
        orders.look_again();
    }
}
