// How raiders on a raid get there together, how the others get home, and how those at home guard it.
import "ai/common/groups" as groups;
import "ai/common/moves" as moves;
import "ai/common/threat" as threat;
import "ai/common/weights" as common;

// The raids that are out: `[#{ lair, target, units, turns, last, strikes }]`, `turns` being how many each of its `units` is
// away from its target, `last` the most of them and `strikes` whether they are close enough together to go for it. Those
// of a beaten raid are `turned`: their target is their lair.
fn bands(view, orders, survey, figures) {
    let out = #{};
    for unit in view.units {
        if unit.leave == "free" {
            let name = `${unit.lair}`;
            out[name] = (out[name] ?? []) + [unit];
        }
    }
    // what each was as it set out
    let before = view.memory.bands ?? #{};
    let now = #{};
    let bands = [];
    for lair in view.lairs {
        let name = `${lair.id}`;
        let units = out[name];
        if units == () || lair.raid == () {
            continue;
        }
        let companies = 0;
        for unit in units {
            companies += unit.strength.companies - unit.strength.lost;
        }
        let first = before[name] ?? #{ companies: companies, since: view.turn };
        now[name] = first;
        let band = #{
            lair: lair,
            target: lair.raid.target,
            units: units,
            turned: companies * 100 < first.companies * figures.turns_back
        };
        if band.turned {
            band.target = lair.tile;
        }
        // whoever cannot make it is not waited for
        let waits = view.turn - first.since < figures.patience;
        bands.push(timed(view, band, survey, waits));
    }
    orders.remember("bands", now);
    bands
}

fn timed(view, band, survey, waits) {
    let on_foot = view.ways_to([band.target], 2 * common::farthest(), false);
    let over = view.ways_to([band.target], 2 * common::farthest(), true);
    band.turns = #{};
    band.last = 0;
    for unit in band.units {
        let division = threat::division_of(unit, survey);
        let left = (if division.climbs { over } else { on_foot }).at(unit.tile);
        let turns = groups::turns_to(if left == () { () } else { -left }, division);
        band.turns[`${unit.id}`] = turns;
        if waits && turns != () && turns > band.last {
            band.last = turns;
        }
    }
    band.strikes = !band.turned && band.last <= 1;
    band
}

// What there is for them to walk into: what they are after, above all, and the outposts and lairs on their way, but for
// those of whoever paid them.
fn prizes(view, bands, figures) {
    let prizes = [];
    for band in bands {
        if !band.turned {
            prizes.push(#{ tile: band.target, worth: figures.fights.target, ends: true });
        }
    }
    let paid_by = view.paid_by;
    for outpost in view.foreign_outposts {
        if !paid_by.contains(outpost.owner) && !prizes.some(|prize| prize.tile == outpost.tile) {
            prizes.push(#{ tile: outpost.tile, worth: figures.fights.outpost, ends: true });
        }
    }
    prizes
}

// What each may do in a fight: see `battle::engage`. At home, one always stays on the lair, for nobody to slip in, and the
// others go for who comes near: `grounds` is how far.
fn roles(view, bands) {
    let roles = #{};
    let posts = view.lairs.map(|lair| lair.tile);
    for unit in view.units {
        roles[`${unit.id}`] = switch unit.leave {
            "back" => "away",
            "home" if !posts.some(|tile| tile == unit.tile) => "guard",
            _ => "hold"
        };
    }
    for band in bands {
        if band.strikes {
            for unit in band.units {
                roles[`${unit.id}`] = "strike";
            }
        }
    }
    roles
}

// The ground each of those at home keeps to: that around its lair.
fn grounds(view) {
    let grounds = #{};
    for lair in view.lairs {
        for unit in view.units {
            if unit.lair == lair.id && unit.leave == "home" {
                grounds[`${unit.id}`] = #{ tile: lair.tile, within: lair.ground };
            }
        }
    }
    grounds
}

// Have someone stand on each lair: whoever enters it destroys it. When nobody does - the one who did was driven off, or set
// out on a raid - the best at it of those around goes there. The field they leave.
fn keep_watch(view, orders, field, survey) {
    for lair in view.lairs {
        let mine = field.mine;
        if mine.some(|unit| unit.tile == lair.tile) {
            continue;
        }
        let best = ();
        for unit in view.units {
            if unit.lair != lair.id || unit.leave != "home" || unit.has_attacked {
                continue;
            }
            let defence = threat::defence_of(unit, threat::division_of(unit, survey));
            if (best == () || defence > best.defence) && field.reachable(unit.id).some(|spot| spot.tile == lair.tile) {
                best = #{ id: unit.id, defence: defence };
            }
        }
        if best != () {
            field = moves::play(orders, field, best.id, #{ to: lair.tile }) ?? field;
        }
    }
    field
}

// Have a raid get on. Nobody gets further ahead than a turn, and nobody comes within reach of their target before they all
// do. Returns whether everyone is done, and the field they leave: `#{ done, field }`. One that comes up to ground out of
// sight may be stopped there, and the others wait for the next look at the field.
fn go_on(view, orders, field, band, survey) {
    let nothing = view.tile_map(0);
    let units = band.units;
    units.sort(|a, b| (band.turns[`${a.id}`] ?? 999) - (band.turns[`${b.id}`] ?? 999));
    for unit in units {
        let turns = band.turns[`${unit.id}`];
        if turns == () || !band.turned && (turns < band.last - 1 || turns <= 1 && !band.strikes) {
            continue;
        }
        let division = threat::division_of(unit, survey);
        field = moves::towards(view, orders, field, unit, division, [band.target], nothing, common::farthest());
        let there = field.unit(unit.id).tile;
        // once one of them sacked a town, the raid is over for the others too
        let enters = view.foreign_settlements.some(|seat| seat.tile == there);
        if enters || moves::is_unsure(view, unit.tile, there) {
            return #{ done: false, field: field };
        }
    }
    #{ done: true, field: field }
}

// Have those who are done go back to their lair, out of everyone's way. Returns whether they all did what they could.
fn come_back(view, orders, field, survey) {
    let homes = #{};
    for lair in view.lairs {
        homes[`${lair.id}`] = lair.tile;
    }
    let shunned = survey.danger.copy();
    // nor through a city they have nothing to do in any more
    for seat in view.foreign_settlements {
        shunned.stamp(seat.tile, 100, 0, 1);
    }
    for unit in view.units {
        let home = homes[`${unit.lair}`];
        if unit.leave == "back" && home != () {
            let division = threat::division_of(unit, survey);
            field = moves::towards(view, orders, field, unit, division, [home], shunned, common::farthest());
            if moves::is_unsure(view, unit.tile, field.unit(unit.id).tile) {
                return false;
            }
        }
    }
    true
}
