// Every figure its war is played by, in one place, to tune: what it wants, what it dares and how much it puts into
// it. The other modules say what each is for; the figures of the units, the ground and the prices are the
// scenario's, and read from the view.
// TODO: first guesses, to compare with each other in duels and to tune by playing.

// -- Its army: see `arming.rhai`

// The divisions it wants for each of its settlements, and those it wants on top to go and take its rivals'.
fn garrison() { 1 }
fn attackers() { 4 }
// Those it leaves out of its army, to look around.
fn scouts() { 1 }
// Of a hundred credits it nets a turn, those its divisions may take in upkeep.
fn upkeep_share() { 40 }
// Of a hundred people a settlement houses, those it keeps when it raises a division.
fn people_kept() { 50 }
fn people_kept_pressed() { 20 }
// How much less it wants of a division for each it has of the same kind, out of a hundred.
fn sameness() { 10 }
// The turns of upkeep a division is counted to cost.
fn turns_of_service() { 200 }

// -- What it puts aside for it

// Of a hundred of what it nets a turn, what goes to its army while it wants for something.
fn war_share() { 40 }
// The same while more could come for its settlements than it has to hold them.
fn pressed_share() { 80 }
// The turns longer it may have a settlement wait for its next level, to have all of it at once.
fn war_delay() { 5 }
fn pressed_delay() { 40 }
// The turns it waits for something to be made or dug before it buys it.
fn patience() { 25 }
// What a unit of a good nobody sells counts for, in credits.
fn priceless() { 5 }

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

// -- What it holds: see `goals.rhai`

// What its divisions have to count for when attacked, for a hundred of what could come: the ground helps them, and
// those who come lose some on the way.
fn held_by() { 60 }
// What a settlement and an outpost are worth holding, next to each other.
fn settlement() { 100 }
fn outpost() { 20 }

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
