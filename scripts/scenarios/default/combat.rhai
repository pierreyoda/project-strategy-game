// What fighting comes to, on the model of Unity of Command 2. A division attacks an enemy next to it, once a
// turn, and it is settled at once. Any nation but one's own is an enemy.
//
// The odds of an attack are 3 times the logarithm in base 3 of the attack of the one over the defence of the
// other, each company that fights counting for so much of it (see `divisions.rhai`): 0 between equals, 3 at
// three to one. The ground, forts and armour then shift them. What comes of it is read in the tables below,
// which go from odds of -3 to 9: past either end, nothing gets any worse or better.
//
// What each side loses, and whether the defender falls back, are each read at odds of their own, moved by a
// `swing` drawn for it: the chances, in percent, of 2 lower, 1 lower, as they are, 1 higher and 2 higher.
// TODO: first guesses, from fights played by the thousand; to tune by playing.
fn define(scenario) {
    scenario.define_combat(#{
        swing: [6, 24, 40, 24, 6],
        // odds:                -3  -2  -1   0   1   2   3   4   5   6    7    8    9
        // the companies the attacker loses; one is suppressed when it loses none
        attacker_loses:      [  3,  3,  2,  1,  1,  1,  0,  0,  0,  0,   0,   0,   0],
        // those the defender loses
        defender_loses:      [  0,  0,  0,  1,  1,  1,  2,  2,  2,  3,   3,   4,   5],
        // those suppressed when it loses none and holds, whatever the swing
        defender_suppressed: [  0,  1,  2,  3,  3,  3,  3,  3,  3,  3,   3,   3,   3],
        // the chances, in percent, that it falls back: at odds 1 better for each company that attacks cost it
        // earlier in the turn. With nowhere to go, all it has is suppressed instead
        falls_back:          [  0,  0,  0,  0, 10, 30, 50, 70, 80, 90, 100, 100, 100],
        // the chances, in percent, that an attacker which cleared the tile can attack again
        overruns:            [  0,  0,  0,  0,  0,  0,  0, 10, 30, 50,  70,  80,  90],
        // what helps a defender, by how much it lowers the odds: the ground - the better of the two on wooded
        // hills - a settlement of its own under it, and a whole turn there without moving nor attacking. A fort
        // says how much it `shelters` those on it in `outposts.rhai`
        cover: #{ forest: 1, hills: 1, mountains: 2, rough_ice: 1, settlement: 1, dug_in: 1 },
        // what an attacker's armour does: raises them in the `open` and on hills, against a division without any;
        // lowers them in forests, mountains and rough ice, and against settlements and forts
        armor: #{ open: 2, rough: 1 },
        // how many of the others next to its target help whoever hunts in packs, as raiders do: each raises the odds by 1
        pack: 2,
        // the companies that have to be fit to fight for a division to hold the ground around it: enemies stop
        // there, and their supply does not get through
        zone_companies: 3,
        // what being out of supply costs, unpaid ones likewise, by how many turns in a row: from some on, a
        // division can no longer attack; later, all its companies are suppressed; and in the end it is losing
        // some, `loses` a turn, if an enemy stands next to it. Before all that, it recovers none
        shortage: #{ no_attack: 2, suppressed: 3, losing: 4, loses: 2 }
    });
}
