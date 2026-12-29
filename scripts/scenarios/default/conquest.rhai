// What becomes of a settlement a rival takes.
//
// A division takes the one it enters there and then, or an outpost, if it has the `zone_companies` it takes to
// hold the ground (see `combat.rhai`). All that was under way in the settlement is lost - its works, the division
// it was raising, unfinished districts and buildings - and someone else runs it. An outpost is taken as it stands.
// Either supplies its new owner at once. A nation that loses its last settlement is out of the game, and the last
// one left wins.
//
// `settlement` is as its nation had it: #{ stage, capital, population }. Of its people, `leaving` go for good, out
// of 100; its buildings are "kept", or "razed" with it. To `throw` says why it cannot be taken.
// TODO: placeholder figure, to tune once rivals take each other's.
fn captured(settlement) {
    #{ leaving: 30, buildings: "kept" }
}
