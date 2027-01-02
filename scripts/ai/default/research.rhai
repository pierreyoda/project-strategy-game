// What it learns: what it has the most use for now, for the points that takes, with all that has to be known first.
import "ai/common/arming" as arming;
import "ai/default/means" as means;
import "ai/default/worth" as worth;

// What technologies are worth to it, next to each other. One it has no use for yet is worth a little all the same: it
// ends up learning everything.
// TODO: first guesses, to compare with each other in duels and to tune by playing.

fn someday() { 1 }
// A level for each building of its own that is below it, and how many times more when what that gives is waited for.
fn level() { 10 }
fn waited_for() { 3 }
// The first laboratory and each of its next levels: all the rest comes sooner for it.
fn laboratory() { 60 }
// A division it would raise rather than those it can.
fn division() { 15 }
// A bonus, by the figure it moves: the faster its people come, the sooner everything does, while a few percent more of
// what little it makes are not worth the next level of a single building.
fn bonus(figure) {
    switch figure {
        "growth" => 40,
        "production" => 8,
        _ => 5
    }
}

// Pick what to learn after what it is on already: ahead of time, for what that leaves over not to be lost.
fn choose(view, orders, upkeep) {
    let research = view.research;
    if research == () || research.queue.len() > 1 {
        return;
    }
    let queue = research.queue;
    let wanted = waited(view, upkeep);
    let left = #{};
    let worths = #{};
    let open = [];
    for technology in view.technologies {
        if technology.known || queue.contains(technology.id) {
            continue;
        }
        open.push(technology.id);
        left[technology.id] = technology.left;
        worths[technology.id] = worth_of(view, technology, wanted);
    }
    let best = ();
    let best_rate = 0.0;
    for technology in open {
        let way = [];
        let points = 0.0;
        let worth = 0;
        for step in view.research_route(technology) {
            if !queue.contains(step) {
                way.push(step);
                points += left[step];
                worth += worths[step];
            }
        }
        let rate = worth / points;
        if best == () || rate > best_rate {
            best = way;
            best_rate = rate;
        }
    }
    if best != () {
        orders.research(queue + best);
    }
}

// What its people want for, what its settlements' next levels wait for, and what its army does.
fn waited(view, upkeep) {
    let wanted = [view.memory.feed];
    for settlement in view.settlements {
        wanted += settlement.wants;
        wanted.push(means::awaited(view, settlement, upkeep));
    }
    wanted.filter(|what| what != ())
}

// What it would do with a technology now.
fn worth_of(view, technology, wanted) {
    let worth = someday();
    for unlocked in technology.buildings {
        let template = view.templates.find(|template| template.id == unlocked.template);
        // it raises no outpost, nor anything beside one
        if template != () {
            worth += worth_of_level(view, template, unlocked.level, wanted);
        }
    }
    for unlocked in technology.units {
        // of those it can raise and this one
        let choice = arming::best_of(view, view.unit_templates.filter(|unit| unit.unlocked || unit.id == unlocked));
        if choice != () && choice.id == unlocked {
            worth += division();
        }
    }
    for effect in technology.effects {
        worth += bonus(effect.figure);
    }
    worth
}

// What it would do with a level of a building.
fn worth_of_level(view, template, number, wanted) {
    let next = template.levels[number - 1];
    if worth::is_laboratory(template) {
        return laboratory();
    }
    let worth = 0;
    for building in view.buildings {
        if building.template != template.id || building.level >= number {
            continue;
        }
        // no more than its deposit yields
        let current = if building.level == 0 { means::unbuilt() } else { template.levels[building.level - 1] };
        if template.deposit != () && worth::gives(view, template, next, building.tile, template.deposit)
            <= worth::gives(view, template, current, building.tile, template.deposit) {
            continue;
        }
        let is_wanted = wanted.some(|what| worth::gives(view, template, next, building.tile, what) > 0);
        worth += if is_wanted { waited_for() * level() } else { level() };
    }
    worth
}
