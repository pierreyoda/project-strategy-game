// What laying a road asks. `cost` is a tile's on open plains, paid when the road is ordered, and
// `rough` how many times that it is on hills, on ice or in a forest. A road gets on by
// `tiles_per_turn`, and costs nothing once laid. It goes neither over mountains nor over water. Units
// and supply go along it at half a movement point a tile, whoever laid it. The streets a settlement
// has to its districts are roads too, that come by themselves and for free.
// TODO: placeholder figures, to tune with the economy.
fn define(scenario) {
    scenario.define_roads(#{ cost: #{ credits: 20, metals: 10 }, rough: 2, tiles_per_turn: 1 });
}
