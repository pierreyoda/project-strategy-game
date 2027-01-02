// Experience: what divisions learn from what they do, and what it makes of them.
//
// A division starts in the first tier and goes on to the next ones as it learns, each `from` so much experience. A
// tier gives its own `bonuses` and nothing of those before it. Its `chevrons` tell it on the map.
//
// What `bonuses` can hold, all of it on top of the division's own figures:
//   - `attack` and `defence`: how much better the odds of its attacks are, and how much worse those of attacks on it.
//     Three are as good as three times the companies: see `combat.rhai`;
//   - `recovery`: how many more suppressed companies it brings back a turn;
//   - `movement` in points, and `sight` in tiles;
//   - `overruns`: added to its chances, out of 100, of attacking again once it cleared a tile;
//   - `digs_in_at_once`: whether it is dug in as soon as it stops, unless it attacked, rather than after a whole turn;
//   - `shortage`: how many turns later each effect of being out of supply comes, `no_attack`, `suppressed` and
//     `losing` as in `combat.rhai`.
//
// Attack gets more of them than defence on purpose. With 2 in defence, a division dug in in a city could not be driven
// off by any number of green infantry. With 1, it takes tanks, experience or cutting its supply.
// TODO: first figures, to tune by playing one nation against another.
fn define(scenario) {
    let holds_out = #{ no_attack: 1, suppressed: 1 };
    scenario.define_experience(#{ tiers: [
        #{ id: "green", name: "Green", from: 0 },
        #{ id: "hardened", name: "Hardened", from: 30, chevrons: 1,
           bonuses: #{ attack: 1, recovery: 1 } },
        #{ id: "veteran", name: "Veteran", from: 80, chevrons: 2,
           bonuses: #{ attack: 2, defence: 1, recovery: 1, digs_in_at_once: true, shortage: holds_out } },
        #{ id: "elite", name: "Elite", from: 160, chevrons: 3,
           bonuses: #{ attack: 3, defence: 1, recovery: 1, digs_in_at_once: true, shortage: holds_out,
                       movement: 1, overruns: 30 } }
    ] });
}

// What a division learns from something it did, `deed.did`. What else there is to know of a deed depends on which it
// is, and is told next to each. `division` is #{ unit, raider, experience, tier, companies, most }, `most` being how
// many companies it was raised with. Training will come with headquarters: nothing is learned by sitting in a city.
fn earned(division, deed) {
    // raiders grow stronger with their lair instead
    if division.raider { return 0; }
    switch deed.did {
        // it fought another, and is still there
        "fought" => from_fight(deed),
        // it had attacked an `enemy` that another division then destroyed in the same turn, as `others` more had
        "helped_destroy" => against(deed.enemy, share_of_kill(deed.others)),
        // `stage` and `capital` tell what it was
        "took_settlement" => 20,
        // `outpost` and `level` do
        "took_outpost" => 8,
        // `raiders` and `level` do
        "cleared_lair" => 20,
        // it is the first of its nation's to see a "settlement", an "outpost" or a "lair" of another's
        "found" => if division.unit == "recon_division" && deed.what != "outpost" { 6 } else { 0 },
        _ => 0
    }
}

// The experience a division is left with once one of its companies is replaced, out of what it has before. Recruits
// know half of what the others do: an infantry division that misses one company loses a sixteenth of it, and one of
// tanks a tenth.
fn reinforced(division) {
    let others = division.companies;
    division.experience * (2 * others + 1) / (2 * (others + 1))
}

// What either side of a fight learns: #{ attacking, odds, enemy, own, other, helped_by }. `own` and `other` are what it
// cost the two of them, #{ lost, suppressed, destroyed, fell_back, cornered }, in companies for the first two.
fn from_fight(fight) {
    let own = fight.own;
    let other = fight.other;
    let learned = other.lost * 4 + other.suppressed * 2 + own.lost * 2;
    if other.destroyed { learned += share_of_kill(fight.helped_by); }
    if fight.attacking {
        if other.fell_back { learned += 4; }
        // it cleared the tile against the odds
        if fight.odds < 0 && (other.fell_back || other.destroyed) { learned += 4; }
    } else if !own.fell_back {
        // it held, maybe against the odds
        learned += if fight.odds >= 3 { 8 } else { 4 };
    }
    against(fight.enemy, learned)
}

// What destroying a division is worth to each of those that attacked it that turn.
fn share_of_kill(others) {
    6 / (others + 1)
}

// Raiders teach half of what other divisions do.
fn against(enemy, learned) {
    if enemy.raider { learned / 2 } else { learned }
}
