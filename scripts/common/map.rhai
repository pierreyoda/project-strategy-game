fn random_neighbor(view, at, rng, filter) {
    let neighbors = [];
    let neighbor_filter = if filter != () { filter } else { |_tile| true };
    for neighbor in view.neighbors(at) {
        if !neighbor_filter.call(neighbor) {
            continue;
        }
        neighbors.push(neighbor)
    }
    if neighbors.is_empty() {
        return ();
    }
    neighbors[rng.range(0, neighbors.len())]
}
