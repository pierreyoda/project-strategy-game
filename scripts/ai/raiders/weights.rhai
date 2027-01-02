// What each side of raiders is like, in figures, to tune. What it is made of is the scenario's: see its `raiders.rhai`.
//
// Their `turns_kept` are few: they look again after each attack, and over 48 duels did no better with eight, which took
// three times as long on the turns they strike.
// TODO: first guesses, to tune by playing.

fn of(side) {
    if side == "aliens" { aliens() } else { bandits() }
}

// Bandits go for what is rich and weakly held, wait for their time, and turn back once they have lost half.
fn bandits() {
    #{
        // what they want of a place: something for what it is, so much for a hundred credits its nation has and for a
        // hundred people, and for each level of its buildings
        appetite: #{ settlement: 50, outpost: 20, lair: 10 },
        riches: 10, people: 4, industry: 0,
        // how far on foot, in half points, a place is worth half of what it is next door
        long_way: 30,
        // the fewest raiders worth a raid
        fewest: 2,
        // what a place takes to get into with nobody in it, and with someone, for a hundred of what they stand for
        walls: 14, held_by: 105,
        // the chance, out of a hundred, they go for without waiting for more strength
        dares: 90,
        // of a hundred companies, those without which they turn back
        turns_back: 50,
        // the turns they wait for each other at most
        patience: 8,
        fights: #{
            own_company: 60, their_company: 100, destroyed: 200, driven_off: 300,
            target: 3000, outpost: 400, way_open: 40, cover: 6, turns_kept: 2
        }
    }
}

// Aliens go for whoever makes the most noise, and never turn back.
fn aliens() {
    #{
        appetite: #{ settlement: 50, outpost: 20, lair: 10 },
        riches: 0, people: 2, industry: 10,
        long_way: 30,
        fewest: 2,
        walls: 14, held_by: 105,
        dares: 95,
        turns_back: 0,
        patience: 8,
        fights: #{
            own_company: 30, their_company: 100, destroyed: 200, driven_off: 300,
            target: 3000, outpost: 400, way_open: 40, cover: 2, turns_kept: 2
        }
    }
}
