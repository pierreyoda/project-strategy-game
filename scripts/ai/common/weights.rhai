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
// How much less it wants of a division for each it has of the same kind, out of a hundred.
fn sameness() { 10 }
// The turns of upkeep a division is counted to cost.
fn turns_of_service() { 200 }

// -- What it puts aside for it

// Of a hundred of what it nets a turn, what goes to its army while it wants for something.
fn war_share() { 40 }
// The turns longer it may have a settlement wait for its next level, to have all of it at once.
fn war_delay() { 5 }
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
