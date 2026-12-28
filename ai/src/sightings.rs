//! Where the units of rivals were last seen.
//!
//! A `NationView` tells of those in sight right now, and forgets one as soon as it steps into the fog. This
//! remembers them, out of what the nation saw alone: how long to believe it is for a script to say.

use std::collections::BTreeMap;

use asterra_core::{
    game::{GameTurnScalar, ai::NationView, events::GameEvent},
    hex_map::coordinates::CubeCoords,
    simulation::{
        fog::TileVisibility,
        ids::{NationId, SimulationID, UnitId},
        strength::Strength,
    },
};

/// A unit of a rival's, as it was when it was last seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sighting {
    pub owner: NationId,
    pub template: SimulationID,
    pub tile: CubeCoords,
    pub strength: Strength,
    /// The turn it was last seen on.
    pub turn: GameTurnScalar,
    /// Whether it is in sight right now.
    pub in_sight: bool,
    /// Whether its tile was seen since, without it: it is somewhere else.
    pub has_left: bool,
}

/// Every unit of a rival's one nation saw, whole, as of the last time it looked.
#[derive(Debug, Default)]
pub struct Sightings(BTreeMap<UnitId, Sighting>);

impl Sightings {
    /// By unit, in the order of their IDs.
    pub fn iter(&self) -> impl Iterator<Item = (UnitId, &Sighting)> {
        self.0.iter().map(|(&id, sighting)| (id, sighting))
    }

    /// Bring them up to date with what the nation sees.
    pub fn look(&mut self, view: &NationView<'_>) {
        // everyone is told when a nation falls, and its units with it
        self.0.retain(|_, seen| !view.has_fallen(seen.owner));
        for seen in self.0.values_mut() {
            seen.in_sight = false;
            seen.has_left |= view.visibility(seen.tile) == TileVisibility::Visible;
        }
        for (id, unit) in view.visible_foreign_units() {
            let sighting = Sighting {
                owner: unit.owner(),
                template: unit.template().clone(),
                tile: unit.position(),
                strength: unit.strength(),
                turn: view.turn(),
                in_sight: true,
                has_left: false,
            };
            // over whatever had its ID before it: one that is free is given again
            self.0.insert(id, sighting);
        }
    }

    /// Forget the units that were destroyed, out of what the nation is told came of its own orders.
    pub fn hear(&mut self, events: &[GameEvent]) {
        for event in events {
            if let GameEvent::UnitDestroyed { unit, .. } = event {
                self.0.remove(unit);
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
