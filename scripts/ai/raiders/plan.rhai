// How raiders play, whichever side they are: bandits, aliens. What sets them apart is all in `weights`.
//
// Each turn, in this order:
// - their lairs: one that has gathered enough for it sends a raid: `raids` picks on whom, and with what. Until it sets
//   out, and while there is none, its raiders stay around it.
// - their fights: whoever could attack anything does, when `ai/common/battle` finds it worth it, an attack at a time.
//   Those around a lair only fight who comes next to them.
// - their raids: everyone marches so as to be there together. One that took too much turns back, on a side that minds.
// - the others, on their way back, keep away from everyone.
//
// They found no lair and raise no guard: the rules see to it, wherever there is room and strength for it.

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

    let fight = #{
        figures: figures.fights,
        prizes: marches::prizes(view, bands, figures),
        survey: survey,
        // whoever paid them is none to attack already, by the rules
        spared: [],
        roles: marches::roles(view, bands)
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
    if !marches::come_back(view, orders, field, survey) {
        orders.look_again();
    }
}
