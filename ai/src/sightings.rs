//! Where the units of rivals were last seen, and when each tile was.
//!
//! A `NationView` tells of what is in sight right now, and forgets a unit as soon as it steps into the fog. This
//! remembers, out of what the nation saw alone: how long to believe it is for a script to say.

use std::collections::BTreeMap;

use asterra_core::{
    game::{GameTurnScalar, ai::NationView, events::GameEvent},
    hex_map::{coordinates::CubeCoords, shape::RectangularHexMapShape},
    simulation::{
        fog::TileVisibility,
        ids::{NationId, SimulationID, UnitId},
        strength::Strength,
    },
};

use crate::tile_map::TileMap;

/// A unit of a rival's, as it was when it was last seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub owner: NationId,
    pub template: SimulationID,
    pub tile: CubeCoords,
    pub strength: Strength,
    pub experience: u32,
    /// The turn it was last seen on.
    pub turn: GameTurnScalar,
    /// Whether it is in sight right now.
    pub in_sight: bool,
    /// Whether its tile was seen since, without it: it is somewhere else.
    pub has_left: bool,
}

/// What one nation saw, whole, as of the last time it looked.
#[derive(Debug, Default)]
pub struct Sightings {
    /// Every unit of a rival's.
    units: BTreeMap<UnitId, Sighting>,
    /// Per tile, row-major: the last turn it looked and had it in sight. What it knew of before it ever looked is
    /// taken as seen then; `None` where it has never been.
    tiles: Vec<Option<GameTurnScalar>>,
}

impl Sightings {
    /// The units, in the order of their IDs.
    pub fn iter(&self) -> impl Iterator<Item = (UnitId, &Sighting)> {
        self.units.iter().map(|(&id, sighting)| (id, sighting))
    }

    /// How many turns ago each tile was last in sight, as of `turn`: nothing to tell of one never explored.
    pub fn turns_unseen(&self, shape: RectangularHexMapShape, turn: GameTurnScalar) -> TileMap {
        TileMap::telling(shape, |tile| {
            let seen = self.tiles.get(shape.index_of(tile)? as usize);
            let ago = turn.saturating_sub((*seen?)?);
            Some(i32::try_from(ago).unwrap_or(i32::MAX))
        })
    }

    /// Bring them up to date with what the nation sees.
    pub fn look(&mut self, view: &NationView<'_>) {
        let shape = view.shape();
        self.tiles.resize(shape.tiles_count(), None);
        for (seen, tile) in self.tiles.iter_mut().zip(shape.coords()) {
            match view.visibility(tile) {
                TileVisibility::Unexplored => {}
                TileVisibility::Fogged => {
                    seen.get_or_insert(view.turn());
                }
                TileVisibility::Visible => *seen = Some(view.turn()),
            }
        }

        // everyone is told when a nation falls, and its units with it
        self.units.retain(|_, seen| !view.has_fallen(seen.owner));
        for seen in self.units.values_mut() {
            seen.in_sight = false;
            seen.has_left |= view.visibility(seen.tile) == TileVisibility::Visible;
        }
        for (id, unit) in view.visible_foreign_units() {
            let sighting = Sighting {
                owner: unit.owner(),
                template: unit.template().clone(),
                tile: unit.position(),
                strength: unit.strength(),
                experience: unit.experience(),
                turn: view.turn(),
                in_sight: true,
                has_left: false,
            };
            // over whatever had its ID before it: one that is free is given again
            self.units.insert(id, sighting);
        }
    }

    /// Forget the units that were destroyed, out of what the nation is told came of its own orders.
    pub fn hear(&mut self, events: &[GameEvent]) {
        for event in events {
            if let GameEvent::UnitDestroyed { unit, .. } = event {
                self.units.remove(unit);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use asterra_core::{
        game::{
            ai::{ControllerSlot, NationController, NationView},
            commands::GameCommand,
            events::GameEvent,
            session::GameSession,
            state::World,
            turn::{StepBudget, TurnProgress},
        },
        hex_map::{
            HexMap, HexMapStorage,
            coordinates::{CubeCoords, OffsetCoords},
            shape::RectangularHexMapShape,
            tile::HexMapTile,
        },
        simulation::{
            ids::{NationId, SimulationID, UnitId},
            military::{Unit, UnitTemplate},
            nations::Nation,
            strength::Recovery,
        },
    };

    use super::Sightings;

    fn at(col: i16) -> CubeCoords {
        OffsetCoords::new(col, 2).into()
    }

    /// A plain of 16 by 5. The player has a scout on (4, 2) and another far away; a rival nobody plays has
    /// one on (5, 2). All see and go two tiles.
    struct Plain {
        session: GameSession,
        us: NationId,
        them: NationId,
        near: UnitId,
        rival: UnitId,
    }

    impl Plain {
        fn new() -> Self {
            let shape = RectangularHexMapShape::new(16, 5);
            let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
            for coords in shape.coords() {
                tiles.insert(coords, HexMapTile::from_properties(120));
            }
            let mut world = World::new(shape, HexMap::from_tiles(tiles));
            let id = SimulationID::new_abstract_id("scout");
            let scout = UnitTemplate::new(id, "scout".to_string(), 2, 2, 4, Recovery::All);
            let [us, them] = ["us", "them"].map(|name| {
                let id = SimulationID::new_abstract_id(name);
                world.register_nation(Nation::new(id, name.to_string()))
            });
            let near = world.place_unit(Unit::recruit(&scout, us, at(4)));
            let rival = world.place_unit(Unit::recruit(&scout, them, at(5)));
            world.register_unit_template(scout);
            Self {
                session: GameSession::new(world, 3, us),
                us,
                them,
                near,
                rival,
            }
        }

        fn go(&mut self, path: &[i16]) {
            let path = path.iter().copied().map(at).collect();
            let unit = self.near;
            let order = GameCommand::MoveUnit { unit, path };
            self.session.submit(order).expect("a way");
        }

        fn end_turn(&mut self) {
            self.session.begin_turn().expect("nothing to settle");
            while !matches!(
                self.session.step(StepBudget::default()),
                TurnProgress::Done { .. }
            ) {}
        }

        fn look(&self, sightings: &mut Sightings) {
            sightings.look(&NationView::new(self.session.world(), self.us));
        }
    }

    /// The only one there is: where it was, on which turn, whether it is in sight and whether it left.
    fn only(sightings: &Sightings) -> (CubeCoords, u32, bool, bool) {
        let all: Vec<_> = sightings.iter().collect();
        assert_eq!(all.len(), 1);
        let seen = all[0].1;
        (seen.tile, seen.turn, seen.in_sight, seen.has_left)
    }

    #[test]
    fn test_a_unit_is_remembered_where_it_was_last_seen() {
        let mut plain = Plain::new();
        let mut sightings = Sightings::default();
        plain.look(&mut sightings);
        assert_eq!(only(&sightings), (at(5), 1, true, false));

        plain.go(&[3, 2]);
        plain.look(&mut sightings);
        assert_eq!(only(&sightings), (at(5), 1, false, false), "out of sight");
        plain.end_turn();
        plain.look(&mut sightings);
        assert_eq!(only(&sightings), (at(5), 1, false, false), "a turn ago");

        plain.go(&[3]);
        plain.look(&mut sightings);
        assert_eq!(only(&sightings), (at(5), 2, true, false), "still there");
    }

    #[test]
    fn test_a_tile_is_remembered_by_the_turn_it_was_last_in_sight() {
        let mut plain = Plain::new();
        let mut sightings = Sightings::default();
        let ago = |plain: &Plain, sightings: &Sightings| -> Vec<_> {
            let world = plain.session.world();
            let ago = sightings.turns_unseen(world.shape(), world.turn());
            [2, 6, 7].map(|col| ago.at(at(col))).to_vec()
        };
        plain.look(&mut sightings);
        assert_eq!(ago(&plain, &sightings), [Some(0), Some(0), None]);

        plain.go(&[3, 2]);
        plain.end_turn();
        plain.end_turn();
        plain.look(&mut sightings);
        assert_eq!(ago(&plain, &sightings), [Some(0), Some(2), None]);

        // whoever starts looking now cannot tell how long ago that was
        let mut late = Sightings::default();
        plain.look(&mut late);
        assert_eq!(ago(&plain, &late), [Some(0), Some(0), None]);
        plain.end_turn();
        plain.look(&mut late);
        assert_eq!(ago(&plain, &late), [Some(0), Some(1), None]);
    }

    /// Has its nation's only unit go along a path, the first turn.
    #[derive(Debug)]
    struct Leaver(Vec<i16>);

    impl NationController for Leaver {
        fn name(&self) -> &str {
            "leaver"
        }

        fn plan(&mut self, view: &NationView<'_>, _: StepBudget) -> Vec<GameCommand> {
            let (unit, _) = view.own_units().next().expect("one");
            let path: Vec<_> = self.0.drain(..).map(at).collect();
            let order = (!path.is_empty()).then_some(GameCommand::MoveUnit { unit, path });
            order.into_iter().collect()
        }
    }

    #[test]
    fn test_a_unit_whose_tile_is_seen_empty_is_somewhere_else() {
        let mut plain = Plain::new();
        let leaver = ControllerSlot::Ai(Box::new(Leaver(vec![6, 7])));
        plain.session.set_controller(plain.them, leaver);
        let mut sightings = Sightings::default();
        plain.look(&mut sightings);
        plain.go(&[3, 2]);
        plain.end_turn();
        plain.look(&mut sightings);
        assert_eq!(
            only(&sightings),
            (at(5), 1, false, false),
            "nobody saw it go"
        );

        plain.go(&[3]);
        plain.look(&mut sightings);
        assert_eq!(only(&sightings), (at(5), 1, false, true));
        plain.go(&[2]);
        plain.look(&mut sightings);
        assert_eq!(only(&sightings), (at(5), 1, false, true), "nor is it back");
    }

    #[test]
    fn test_a_unit_destroyed_by_its_own_orders_is_forgotten() {
        let plain = Plain::new();
        let mut sightings = Sightings::default();
        plain.look(&mut sightings);
        sightings.hear(&[GameEvent::UnitDestroyed {
            unit: plain.rival,
            nation: plain.us,
            tile: 0,
        }]);
        assert_eq!(sightings.iter().count(), 0);
    }
}
