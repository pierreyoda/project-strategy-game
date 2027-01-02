// What there is to say of its research.

// That it researches nothing, with something left to learn: what the turn makes will go to nothing.
fn idle(view, alerts) {
    let research = view.research;
    if research == () || !research.queue.is_empty() || research.points <= 0.0 {
        return;
    }
    // those it can start at once: not known, with all they need known
    let known = view.technologies.filter(|technology| technology.known).map(|technology| technology.id);
    let open = view.technologies.filter(|technology| {
        !technology.known && technology.needs.all(|need| known.contains(need))
    });
    if open.is_empty() {
        return;
    }
    let choices = open.map(|technology| #{
        name: technology.name,
        turns: (technology.left / research.points).ceiling().to_int()
    });
    choices.sort(|first, second| first.turns - second.turns);
    alerts.raise(#{
        id: "research",
        level: "warning",
        icon: "research",
        title: "Nothing is being researched",
        figure: `${points(research.points)} a turn lost`,
        text: "What the nation makes goes to nothing until a technology is picked.",
        // the quickest few
        rows: choices.extract(0, 4).map(|choice| #{
            label: choice.name,
            note: if choice.turns == 1 { "1 turn" } else { `${choice.turns} turns` }
        }),
        opens: [#{ panel: "research" }]
    });
}

// "5 points", "0.8 points".
fn points(points) {
    let whole = points.to_int();
    if points == whole.to_float() {
        if whole == 1 { "1 point" } else { `${whole} points` }
    } else {
        `${points} points`
    }
}
