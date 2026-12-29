// Where it can build.
import "ai/default/means" as means;
import "ai/default/seats" as seats;
import "ai/default/worth" as worth;

// The key a tile is kept under in a set of tiles.
fn key(tile) {
    `${tile.q},${tile.r}`
}

// The land it can build on:
// - `sites`, the deposits it can extract, the richest first, and the settlement of what is built there;
// - `free`, the districts laid out with nothing on them, by settlement;
// - `open`, the tiles a settlement could lay its next one out on, by settlement;
// - `claims`, the deposits on nobody's land it would claim by laying one out on them, by settlement;
// - `rooms`, by settlement: how many more buildings its districts can take in all, those to lay out included, as `left`;
//   how many of those are kept for what its people will want and it has none of yet, as `reserved`; and whether its
//   districts could never house enough people for its next level, as `cramped`.
fn land_of(view, templates) {
    let extracted = #{};
    for template in seats::offered(view) {
        if template.deposit != () {
            extracted[template.deposit] = true;
        }
    }
    let taken = #{};
    for building in view.buildings + view.outposts {
        taken[key(building.tile)] = true;
    }
    // a settlement's own tile is left to the settlement
    for settlement in view.settlements {
        taken[key(settlement.tile)] = true;
    }
    let sites = [];
    // the tiles a district can be laid out on
    let plain = #{};
    for tile in view.territory {
        let terrain = view.terrain(tile);
        if taken.contains(key(tile)) || terrain == "deep_water" || terrain == "shallow_water" {
            continue;
        }
        let deposit = view.deposit(tile);
        if deposit != () && deposit.level > 0 && extracted.contains(deposit.resource) {
            sites.push(#{ tile: tile, deposit: deposit, settlement: seats::seat_for(view, tile) });
        }
        plain[key(tile)] = true;
    }
    sites.sort(|first, second| second.deposit.level - first.deposit.level);
    // but for the richest deposit of each resource, kept for its extractor
    let kept = #{};
    let apart = #{};
    for site in sites {
        if !kept.contains(site.deposit.resource) {
            kept[site.deposit.resource] = true;
            apart[key(site.tile)] = true;
            plain.remove(key(site.tile));
        }
    }

    let free = [];
    let open = [];
    let claims = [];
    let rooms = #{};
    for settlement in view.settlements {
        let left = 0;
        for district in settlement.districts {
            if plain.contains(key(district.tile)) {
                free.push(#{ settlement: settlement.id, tile: district.tile });
                left += 1;
                plain.remove(key(district.tile));
            }
        }
        rooms[`${settlement.id}`] = #{ left: left, reserved: 0, cramped: false };
    }
    // settlements close enough share tiles: each counts for the first of them
    let counted = #{};
    for settlement in view.settlements {
        let left = 0;
        if settlement.district_terms != () {
            let bare = [];
            let rich = [];
            for tile in settlement.district_sites {
                if counted.contains(key(tile)) {
                    continue;
                }
                counted[key(tile)] = true;
                let spot = #{ settlement: settlement.id, tile: tile };
                let deposit = view.deposit(tile);
                let claimed = view.owner(tile) == () && deposit != () && deposit.level > 0
                    && extracted.contains(deposit.resource);
                if claimed {
                    claims.push(#{ spot: spot, deposit: deposit, terms: settlement.district_terms });
                }
                if claimed || apart.contains(key(tile)) {
                    rich.push(spot);
                } else {
                    bare.push(spot);
                }
            }
            // a deposit is left to an extractor for as long as there is other ground. Then it takes a
            // district too, which an extractor stands on as well: bare, it would keep a settlement from
            // ever growing past the tiles next to it
            let spots = if bare.is_empty() { rich } else { bare };
            open += spots;
            let most = settlement.most_districts - settlement.districts.len();
            left = if spots.len() > most { most } else { spots.len() };
        }
        let next = settlement.next_level;
        let more = settlement.level.districts.to - settlement.districts.len();
        let ground = ground_left(view, settlement, taken);
        if more > ground {
            more = ground;
        }
        let room = rooms[`${settlement.id}`];
        room.left += left;
        room.cramped = next == () || settlement.housing + more * settlement.district_housing < next.people;
        rooms[`${settlement.id}`] = room;
    }

    let has_farm = false;
    let habitats = #{};
    for building in view.buildings {
        let first = seats::template_of(templates, building).levels[0];
        has_farm = has_farm || means::amount(first.production, "food") > 0;
        if first.housing > 0 {
            habitats[`${building.settlement}`] = true;
        }
    }
    // one farm feeds them all, wherever it is; a habitat houses only those of its settlement
    let farm = !has_farm && seats::offered(view).some(|template| means::amount(template.levels[0].production, "food") > 0);
    let habitat = seats::offered(view).some(|template| template.levels[0].housing > 0);
    for settlement in view.settlements {
        let name = `${settlement.id}`;
        let room = rooms[name];
        if farm && (room.left > 0 || view.settlements.len() == 1) {
            room.reserved = 1;
            farm = false;
        }
        if habitat && room.cramped && !habitats.contains(name) {
            room.reserved = 1;
        }
        rooms[name] = room;
    }
    #{ sites: sites, free: free, open: open, claims: claims, rooms: rooms }
}

// Whether the districts of `settlement`, or of any for `()`, have room for more than what is kept for its people.
fn has_spare_room(land, settlement) {
    for name in land.rooms.keys() {
        let room = land.rooms[name];
        if (settlement == () || name == `${settlement}`) && room.left > room.reserved {
            return true;
        }
    }
    false
}

// How many tiles of the two rings around a settlement a district could still come to, sooner or later:
// `taken` are those built on.
fn ground_left(view, settlement, taken) {
    let seen = #{};
    seen[key(settlement.tile)] = true;
    for district in settlement.districts {
        seen[key(district.tile)] = true;
    }
    let left = 0;
    for next in view.neighbors(settlement.tile) {
        for tile in [next] + view.neighbors(next) {
            if seen.contains(key(tile)) {
                continue;
            }
            seen[key(tile)] = true;
            let owner = view.owner(tile);
            if !taken.contains(key(tile)) && view.entry_cost(tile) != ()
                && (owner == () || owner == view.nation) {
                left += 1;
            }
        }
    }
    left
}

// Those of `spots` that are `settlement`'s, or all of them for `()`.
fn spots_of(spots, settlement) {
    if settlement == () {
        return spots;
    }
    let own = [];
    for spot in spots {
        if spot.settlement == settlement {
            own.push(spot);
        }
    }
    own
}

// Lay a district out around `settlement`, or any for `()`. Returns whether it did.
fn lay_out(view, orders, rng, upkeep, land, settlement) {
    for at in view.settlements {
        let spots = spots_of(land.open, at.id);
        if (settlement != () && at.id != settlement) || spots.is_empty() {
            continue;
        }
        // a district has no upkeep of its own: its cost is all it asks
        if means::affordable(view, at.district_terms.cost, upkeep) {
            orders.lay_out_district(at.id, spots[rng.range(0, spots.len())].tile);
            return true;
        }
    }
    false
}

// Build on a free district of `settlement`, or of any for `()`; without one, lay a district out for it.
// Returns whether it ordered either.
fn place(view, orders, rng, upkeep, land, template, settlement) {
    let free = spots_of(land.free, settlement);
    if free.is_empty() {
        return lay_out(view, orders, rng, upkeep, land, settlement);
    }
    orders.construct_building(template.id, free[rng.range(0, free.len())].tile);
    true
}

// What a building's `first` level asks on a district of `settlement`, or of any for `()`: the price of the
// district with its own, when there is none free to build it on.
fn with_its_ground(view, land, first, settlement) {
    if !spots_of(land.free, settlement).is_empty() {
        return first;
    }
    for at in view.settlements {
        if (settlement == () || at.id == settlement) && !spots_of(land.open, at.id).is_empty() {
            first.cost = means::adjusted(first.cost, at.district_terms.cost, #{});
            return first;
        }
    }
    first
}

// Whether the districts have room left for `settlement`, or for any for `()`.
fn has_room(land, settlement) {
    !spots_of(land.free, settlement).is_empty() || !spots_of(land.open, settlement).is_empty()
}

// Build it in place of an industry of `settlement`, or of any for `()`: the one at the lowest level,
// then the one that earns the least - none that gives `what`. Returns whether it did.
fn replace_industry(view, orders, templates, template, settlement, what) {
    let worst = ();
    let worst_level = 0;
    let worst_earned = 0;
    for building in view.buildings {
        let industry = seats::template_of(templates, building);
        if !worth::is_industry(industry) || building.level == 0
            || (settlement != () && building.settlement != settlement) {
            continue;
        }
        let level = industry.levels[building.level - 1];
        if worth::gives(view, industry, level, building.tile, what) > 0 {
            continue;
        }
        let earned = means::amount(level.production, "credits") - means::amount(level.maintenance, "credits");
        if worst == () || building.level < worst_level
            || (building.level == worst_level && earned < worst_earned) {
            worst = building;
            worst_level = building.level;
            worst_earned = earned;
        }
    }
    if worst == () {
        return false;
    }
    orders.demolish_building(worst.id);
    orders.construct_building(template.id, worst.tile);
    true
}
