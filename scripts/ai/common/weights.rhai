// Every figure its war is played by, in one place, to tune: what it wants, what it dares and how much it puts into
// it. The other modules say what each is for; the figures of the units, the ground and the prices are the
// scenario's, and read from the view.
// TODO: first guesses, to compare with each other in duels and to tune by playing.

// -- Its army: see `arming.rhai`

// The divisions it wants for each of its settlements, and those it wants on top to go and take its rivals'.
fn garrison() { 1 }
fn attackers() { 6 }
// Those it leaves out of its army, to look around.
fn scouts() { 1 }
// Of a hundred credits it nets a turn, those its divisions may take in upkeep.
fn upkeep_share() { 40 }
// Of a hundred people a settlement houses, those it keeps when it raises a division.
fn people_kept() { 50 }
fn people_kept_pressed() { 20 }
// Or else, of a hundred that live there.
fn people_left() { 80 }
// How much less it wants of a division for each it has of the same kind, out of a hundred.
fn sameness() { 10 }
// The turns of upkeep a division is counted to cost.
fn turns_of_service() { 200 }

// -- What it puts aside for it

// Of a hundred of what it nets a turn, what goes to its army while it wants for something.
fn war_share() { 40 }
// The same while more could come for its settlements than it has to hold them.
fn pressed_share() { 80 }
// And while raiders are after it: they keep coming, and wear its divisions out.
fn raided_share() { 65 }
// The turns longer it may have a settlement wait for its next level, to have all of it at once.
fn war_delay() { 5 }
fn pressed_delay() { 40 }
fn raided_delay() { 15 }
// The same for what makes all its arms from then on: a fort and its factory.
fn works_delay() { 40 }
// The turns it waits for something to be made or dug before it buys it.
fn patience() { 25 }
// What a unit of a good nobody sells counts for, in credits.
fn priceless() { 5 }

// -- Its outposts: see `sites.rhai`

// How far around its own settlements it leaves the ground to their districts, in tiles: no outpost stands closer
// than two tiles away anyway.
fn left_to_districts() { 2 }

// -- Its forts

// How far from a settlement one is best, in tiles, and how much less it is worth for each beyond, out of a hundred.
fn fort_distance() { 3 }
fn too_far() { 20 }
// How much more it is worth for each tile it is on the way to a rival, and on ground that covers it.
fn on_the_way() { 10 }
fn covered() { 20 }

// -- Its rivals' divisions: see `threat.rhai`

// The turns it remembers one for, believing less and less that it is where it was.
fn memory() { 12 }
// How many turns away one already counts whole for what it could come and attack.
fn soon() { 2 }
// What raiders count for when they attack, for a hundred of what they would each on their own.
fn pack() { 140 }
// What those of a raid it has yet to see attack with: three bands of bandits by turn 50, and five by turn 150.
fn raiders(turn) { 16 + turn / 6 }

// -- What it holds: see `goals.rhai`

// What its divisions have to count for when attacked, for a hundred of what could come: the ground helps them, and
// those who come lose some on the way.
fn held_by() { 60 }
// What a settlement and an outpost are worth to it, next to each other, to hold or to take.
fn settlement() { 100 }
fn outpost() { 20 }
// A lair of raiders', to take only: they come back for as long as it stands.
fn lair() { 40 }

// -- Its scouts: see `scouting.rhai`

// What a tile is worth a look: for each turn it was out of sight, up to so many of them, when it never saw it, and
// when something waits for it to.
fn long_ago() { 15 }
fn never_seen() { 100 }
fn awaited() { 5000 }
// What it has to see more for each turn it takes to get there, and for each point it could be attacked with there.
fn turn_of_walk() { 200 }
fn caution() { 100 }
// How much more there has to be to see elsewhere for it to turn round, out of a hundred.
fn resolve() { 60 }
// How many tiles it goes before it looks again: fewer than it sees, for nothing to be a surprise.
fn stride() { 2 }

// -- Its marches: see `moves.rhai`

// The movement points further than which it does not look for a way.
fn farthest() { 80 }
// The half points it goes out of its way for each point it could be attacked with.
fn detour() { 1 }

// -- What it goes for: see `goals.rhai`

// What its divisions have to count for when they attack, for a hundred of what holds a place. Played out, it takes six to
// get through one as strong as each of them that is dug in in a settlement: each attack wears it out for the next.
fn attack_by() { 550 }
// What it takes to be in a settlement it has not seen for long: an infantry division.
fn unseen_guard() { 16 }
// The same for a lair, whose raiders have no town around them: an infantry division beats gun trucks, and two a brute.
// One it has not seen for long has gun trucks at least.
fn clear_by() { 180 }
fn lair_guard() { 8 }
// The chance it gives itself at the least, out of a hundred, for a place it is far too weak for: it can get stronger.
fn hope() { 20 }
// How much further than its supply, in half points, a place is worth half of what it is next to it.
fn long_way() { 40 }
// How much better another goal has to be for it to change its mind, out of a hundred.
fn commitment() { 50 }

// -- Its army on its way: see `groups.rhai` and `lines.rhai`

// Of a hundred companies, those a division needs to have left to be sent anywhere.
fn fit() { 60 }
// How far out of supply it goes and takes something, in half points: what its slowest walk while they still can attack.
fn raid() { 8 }
// Of a hundred of what a goal takes, what they need to go on once they are on their way.
fn nerve() { 80 }
// How far from what carries supply already another outpost is of any use, in tiles.
fn relay_distance() { 4 }

// -- Its fights: see `battle.rhai`

fn fights() {
    #{
        // what a company is worth to it: one of its own, and one of theirs
        own_company: 120,
        their_company: 100,
        // what destroying a division is worth on top of its companies, and driving one off
        destroyed: 150,
        driven_off: 60,
        // what it is worth to walk into a place, and of a hundred of that, how much it is for nobody to be left there
        settlement: 2000,
        outpost: 400,
        lair: 800,
        way_open: 25,
        // how much of the danger of a tile the ground makes up for, by how much it lowers the odds
        cover: 6,
        // how many of the turns it plays out it goes on with after each division
        turns_kept: 8
    }
}
