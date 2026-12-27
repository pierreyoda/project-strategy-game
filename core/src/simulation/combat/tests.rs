use crate::{
    game::{
        commands::{CommandRejection, GameCommand},
        events::GameEvent,
        session::GameSession,
        state::World,
        turn::{StepBudget, TurnProgress},
    },
    hex_map::{
        HexMap, HexMapStorage,
        coordinates::{CubeCoords, OffsetCoords},
        shape::RectangularHexMapShape,
        terrain::TerrainKind,
        tile::HexMapTile,
    },
    simulation::{
        ids::{NationId, SimulationID, UnitId},
        logistics::supply_area,
        military::{Unit, UnitTemplate, damage_unit},
        movement::{POINT, reachable},
        nations::Nation,
        settlements::{Settlement, SettlementLevel, SettlementLevels},
        strength::{Damage, Recovery},
    },
};

use super::CombatRules;

const INFANTRY: &str = "infantry";

fn named(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn at(col: i16, row: i16) -> CubeCoords {
    OffsetCoords::new(col, row).into()
}

fn template(id: &str) -> UnitTemplate {
    // sees as far as it goes in a turn, on open ground
    UnitTemplate::new(named(id), id.to_string(), 4, 2, 8, Recovery::UpTo(3))
}

fn rules() -> CombatRules {
    CombatRules { zone_companies: 3 }
}

/// Two nations on open ground, the first being played, and nothing else until it is placed.
struct Field {
    session: GameSession,
    us: NationId,
    them: NationId,
}

impl Field {
    fn new() -> Self {
        Self::with(Some(rules()), None)
    }

    /// With settlements that supply `range` points around them, one of the first nation's on (2, 4).
    fn supplied(range: u8) -> Self {
        Self::with(Some(rules()), Some(range))
    }

    fn with(rules: Option<CombatRules>, supply: Option<u8>) -> Self {
        let shape = RectangularHexMapShape::new(14, 9);
        let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
        for coords in shape.coords() {
            tiles.insert(coords, HexMapTile::from_properties(120));
        }
        let mut world = World::new(shape, HexMap::from_tiles(tiles));
        world.paint_terrain(&vec![TerrainKind::Flat; shape.tiles_count()]);
        world.register_unit_template(template(INFANTRY));
        if let Some(rules) = rules {
            world.set_combat_rules(rules);
        }
        let [us, them] = ["us", "them"]
            .map(|name| world.register_nation(Nation::new(named(name), name.to_string())));
        if supply.is_some() {
            world.set_settlement_levels(SettlementLevels::new(vec![SettlementLevel {
                supply,
                ..SettlementLevel::default()
            }]));
        }
        let mut field = Self {
            session: GameSession::new(world, 11, us),
            us,
            them,
        };
        if supply.is_some() {
            let seat = Settlement::found("Seat".to_string(), us, at(2, 4));
            field.session.write(|world| world.insert_settlement(seat));
        }
        field
    }

    fn world(&self) -> &World {
        self.session.world()
    }

    fn place(&mut self, owner: NationId, col: i16, row: i16) -> UnitId {
        let mut unit = Unit::recruit(&template(INFANTRY), owner, at(col, row));
        unit.refill_movement(4 * POINT);
        self.session.write(|world| world.insert_unit(unit))
    }

    fn hit(&mut self, unit: UnitId, lost: u8, suppressed: u8) {
        self.session.write(|world| {
            damage_unit(
                world,
                unit,
                Damage { lost, suppressed },
                &mut Default::default(),
            )
        });
    }

    fn unit(&self, unit: UnitId) -> &Unit {
        self.world().units().get(unit).expect("it stands")
    }

    fn go(&mut self, unit: UnitId, path: &[(i16, i16)]) -> Result<(), CommandRejection> {
        let path = path.iter().map(|&(col, row)| at(col, row)).collect();
        self.session.submit(GameCommand::MoveUnit { unit, path })
    }

    fn play_turn(&mut self) {
        self.session.begin_turn().expect("nothing holds it back");
        while !matches!(
            self.session.step(StepBudget::default()),
            TurnProgress::Done { .. }
        ) {}
    }

    /// Whether the first nation supplies a tile, as things stand.
    fn supplies(&self, col: i16, row: i16) -> bool {
        let index = self.world().tile_index(at(col, row)).unwrap();
        supply_area(self.world(), self.us).contains(index as usize)
    }

    /// What the first nation's preview says of a tile: what is left of the unit's movement there.
    fn left_at(&self, unit: UnitId, col: i16, row: i16) -> Option<u8> {
        let index = self.world().tile_index(at(col, row)).unwrap();
        let reach = reachable(self.world(), self.us, unit)?;
        let at = reach.tiles.iter().position(|&tile| tile == index)?;
        Some(self.unit(unit).movement_left() - reach.costs[at])
    }

    fn told(&mut self) -> Vec<String> {
        let events = self.session.drain_events().into_iter();
        let lines = events.filter_map(|event| match event {
            GameEvent::Log { message, .. } => Some(message),
            _ => None,
        });
        lines.collect()
    }
}

#[test]
fn test_a_unit_stops_next_to_an_enemy_that_holds_its_ground() {
    let mut field = Field::new();
    let ours = field.place(field.us, 3, 4);
    field.place(field.them, 6, 4);
    field.told();
    assert_eq!(field.go(ours, &[(4, 4), (5, 4), (5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(5, 4), "no further");
    assert_eq!(field.unit(ours).movement_left(), 0);
    assert_eq!(
        field.told(),
        ["A rival's division stops the unit on its way."]
    );

    // it can leave from there, but only for one step where the enemy still holds the ground
    field.play_turn();
    assert_eq!(field.go(ours, &[(5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(5, 5));
    field.play_turn();
    assert_eq!(field.go(ours, &[(4, 5), (3, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(3, 5), "clear of it");
    assert_eq!(field.unit(ours).movement_left(), 2 * POINT);
}

#[test]
fn test_a_worn_out_enemy_holds_nothing_and_neither_does_anyone_without_rules() {
    let mut field = Field::new();
    let ours = field.place(field.us, 3, 4);
    let theirs = field.place(field.them, 6, 4);
    field.hit(theirs, 1, 5);
    assert_eq!(field.go(ours, &[(4, 4), (5, 4), (5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(4, 5));

    let mut field = Field::with(None, None);
    let ours = field.place(field.us, 3, 4);
    field.place(field.them, 6, 4);
    assert_eq!(field.go(ours, &[(4, 4), (5, 4), (5, 5), (4, 5)]), Ok(()));
    assert_eq!(field.unit(ours).position(), at(4, 5));
}

#[test]
fn test_the_preview_tells_of_the_enemies_in_sight_and_of_no_other() {
    let mut field = Field::new();
    let ours = field.place(field.us, 2, 4);
    field.place(field.them, 6, 4);
    // three tiles away, and it sees two: nothing says that it would be stopped
    field.go(ours, &[(3, 4)]).unwrap();
    assert_eq!(field.left_at(ours, 5, 4), Some(POINT));
    field.go(ours, &[(4, 4)]).unwrap();
    assert_eq!(field.unit(ours).movement_left(), 2 * POINT);
    assert_eq!(field.left_at(ours, 5, 4), Some(0), "now it does");
    assert_eq!(field.left_at(ours, 4, 5), Some(POINT));
}

#[test]
fn test_supply_does_not_get_through_ground_an_enemy_holds() {
    let mut field = Field::supplied(5);
    assert!(field.supplies(5, 4) && field.supplies(7, 4));
    let theirs = field.place(field.them, 6, 4);
    assert!(!field.supplies(5, 4), "next to it");
    assert!(field.supplies(4, 4));

    // a unit of its own there keeps the way open
    field.place(field.us, 5, 4);
    assert!(field.supplies(5, 4));

    // and the seat is supplied whatever stands next to it
    let next_door = field.place(field.them, 3, 4);
    assert!(field.supplies(2, 4));
    assert!(!field.supplies(3, 4) && !field.supplies(4, 4));

    // one that holds nothing only takes the tile it stands on
    field.hit(next_door, 0, 6);
    field.hit(theirs, 0, 6);
    assert!(field.supplies(4, 4) && !field.supplies(3, 4));
}
