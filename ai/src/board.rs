//! The field, to play orders out on.
//!
//! A `Board` starts as what a nation knows, and goes on from there: a unit moved, an enemy driven off, a town
//! taken, by the rules of `core` themselves, for it is a `Theatre` like the world. Nothing done on it is done in
//! the game. An attack comes to what it does on average, and its forecast tells of the rest. It stops at what the
//! units do: supply is not worked out again after a capture, and a nation that lost its last town stays on.
//!
//! It is made to be copied: what no order changes is shared by all the copies of one, and so is a unit until one
//! of them touches it.

use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use asterra_core::{
    game::state::TileIndex,
    hex_map::{coordinates::CubeCoords, shape::RectangularHexMapShape},
    simulation::{
        combat::{self, AttackRefusal, Blow, CombatRules, Forecast},
        experience::Tiers,
        ids::{NationId, SimulationID, UnitId},
        military::{Unit, UnitTemplate},
        movement::{self, Reachable, StepRefusal, Walk},
        strength::StrengthOutcome,
        theatre::{Ground, KnownTo, Post, Theatre},
    },
};

#[derive(Clone, Debug)]
pub struct Board {
    field: Rc<Field>,
    units: BTreeMap<UnitId, Rc<Unit>>,
    seats: Rc<Vec<(TileIndex, NationId)>>,
    posts: Rc<Vec<Post>>,
}

/// What nothing done on a board changes.
#[derive(Debug)]
struct Field {
    /// Whose knowledge it is.
    nation: NationId,
    shape: RectangularHexMapShape,
    rules: Option<CombatRules>,
    tiers: Tiers,
    templates: BTreeMap<SimulationID, UnitTemplate>,
    ground: Vec<Option<Ground>>,
    explored: Vec<bool>,
    barred: Vec<TileIndex>,
    is_conquest_on: bool,
    /// Where the supply of each nation with units on it reaches.
    supplied: BTreeMap<NationId, Vec<bool>>,
    /// The raiders among them that were paid off, each with the nation they leave alone.
    paid_off: BTreeSet<(NationId, NationId)>,
}

impl Board {
    /// What a nation knows: see `NationView::theatre`.
    pub fn new(known: KnownTo<'_>) -> Self {
        let shape = known.shape();
        let tiles = 0..shape.tiles_count() as TileIndex;
        let units: BTreeMap<_, _> = known
            .units()
            .map(|(id, unit)| (id, Rc::new(unit.clone())))
            .collect();
        let templates: BTreeSet<_> = units.values().map(|unit| unit.template()).collect();
        let nations: BTreeSet<_> = units.values().map(|unit| unit.owner()).collect();
        let pairs = nations
            .iter()
            .flat_map(|&raiders| nations.iter().map(move |&nation| (raiders, nation)));
        let field = Field {
            nation: known.nation,
            shape,
            rules: known.combat_rules().cloned(),
            tiers: known.tiers().clone(),
            templates: templates
                .into_iter()
                .filter_map(|id| Some((id.clone(), known.unit_template(id)?.clone())))
                .collect(),
            ground: tiles.clone().map(|tile| known.ground(tile)).collect(),
            explored: tiles.clone().map(|tile| known.is_explored(tile)).collect(),
            barred: known.barred_to(known.nation),
            is_conquest_on: known.is_conquest_on(),
            paid_off: pairs
                .filter(|&(raiders, nation)| known.is_paid_off(raiders, nation))
                .collect(),
            supplied: nations
                .into_iter()
                .map(|nation| {
                    let supplied = tiles.clone().map(|tile| known.supplies(nation, tile));
                    (nation, supplied.collect())
                })
                .collect(),
        };
        Self {
            field: Rc::new(field),
            units,
            seats: Rc::new(known.seats().collect()),
            posts: Rc::new(known.posts().collect()),
        }
    }

    /// Whose knowledge it started from.
    pub fn nation(&self) -> NationId {
        self.field.nation
    }

    /// Where a unit can get to.
    pub fn reach(&self, unit: UnitId) -> Option<Reachable> {
        movement::reach(self, unit)
    }

    /// What would come of a unit attacking another from where it stands.
    pub fn forecast(
        &self,
        unit: UnitId,
        target: UnitId,
    ) -> Result<Option<Forecast>, AttackRefusal> {
        combat::weigh_up(self, unit, target)
    }

    /// Have a unit go along a path, and take what it ends up on if it can. `Ok(None)` for one that is not there.
    pub fn walk(&mut self, id: UnitId, path: &[CubeCoords]) -> Result<Option<Walk>, StepRefusal> {
        let Some(unit) = self.unit(id) else {
            return Ok(None);
        };
        let walk = movement::walk(self, id, unit, path)?;
        if let Some(unit) = self.units.get_mut(&id) {
            let unit = Rc::make_mut(unit);
            unit.set_position(walk.to);
            unit.spend_movement(walk.spent);
        }
        self.take_ground(id);
        Ok(Some(walk))
    }

    /// Have a unit attack another, with what that comes to on average. `Ok(None)` when either is not there.
    pub fn attack(&mut self, unit: UnitId, target: UnitId) -> Result<Option<Blow>, AttackRefusal> {
        let Some(blow) = combat::play_out(self, unit, target)? else {
            return Ok(None);
        };
        self.change(unit, |attacker| {
            blow.spend(attacker);
            attacker.strength_mut().take(blow.attacker)
        });
        self.change(target, |defender| {
            blow.shake(defender);
            defender.strength_mut().take(blow.defender)
        });
        Ok(Some(blow))
    }

    /// Deal with a unit, and take it off if that destroys it.
    fn change(&mut self, id: UnitId, deal: impl FnOnce(&mut Unit) -> StrengthOutcome) {
        let outcome = self.units.get_mut(&id).map(|unit| deal(Rc::make_mut(unit)));
        if outcome == Some(StrengthOutcome::Destroyed) {
            self.units.remove(&id);
        }
    }

    /// The settlement or the outpost of a rival a unit stands on is its nation's, if it holds the ground.
    fn take_ground(&mut self, id: UnitId) {
        let Some(unit) = self.unit(id) else {
            return;
        };
        if !self.field.is_conquest_on || !combat::is_holding(self, unit) {
            return;
        }
        let owner = unit.owner();
        let Some(tile) = self.field.shape.index_of(unit.position()) else {
            return;
        };
        // copied for a change alone
        let is_prize = |at: TileIndex, of: NationId| at == tile && of != owner;
        if self.seats.iter().any(|&(at, of)| is_prize(at, of)) {
            let seats = Rc::make_mut(&mut self.seats).iter_mut();
            seats
                .filter(|(at, _)| *at == tile)
                .for_each(|seat| seat.1 = owner);
        }
        if self
            .posts
            .iter()
            .any(|post| is_prize(post.tile, post.owner))
        {
            let posts = Rc::make_mut(&mut self.posts).iter_mut();
            posts
                .filter(|post| post.tile == tile)
                .for_each(|post| post.owner = owner);
        }
    }
}

impl Theatre for Board {
    fn shape(&self) -> RectangularHexMapShape {
        self.field.shape
    }

    fn combat_rules(&self) -> Option<&CombatRules> {
        self.field.rules.as_ref()
    }

    fn tiers(&self) -> &Tiers {
        &self.field.tiers
    }

    fn unit_template(&self, id: &SimulationID) -> Option<&UnitTemplate> {
        self.field.templates.get(id)
    }

    fn ground(&self, tile: TileIndex) -> Option<Ground> {
        self.field.ground.get(tile as usize).copied().flatten()
    }

    fn is_explored(&self, tile: TileIndex) -> bool {
        let explored = self.field.explored.get(tile as usize);
        explored.is_some_and(|&explored| explored)
    }

    fn units(&self) -> impl Iterator<Item = (UnitId, &Unit)> {
        self.units.iter().map(|(&id, unit)| (id, &**unit))
    }

    fn unit(&self, id: UnitId) -> Option<&Unit> {
        self.units.get(&id).map(|unit| &**unit)
    }

    fn barred_to(&self, nation: NationId) -> Vec<TileIndex> {
        if nation == self.field.nation {
            self.field.barred.clone()
        } else {
            Vec::new()
        }
    }

    fn seats(&self) -> impl Iterator<Item = (TileIndex, NationId)> {
        self.seats.iter().copied()
    }

    fn is_conquest_on(&self) -> bool {
        self.field.is_conquest_on
    }

    fn posts(&self) -> impl Iterator<Item = Post> {
        self.posts.iter().copied()
    }

    fn supplies(&self, nation: NationId, tile: TileIndex) -> bool {
        let supplied = self.field.supplied.get(&nation);
        supplied.is_some_and(|supplied| supplied.get(tile as usize) == Some(&true))
    }

    fn is_paid_off(&self, raiders: NationId, nation: NationId) -> bool {
        self.field.paid_off.contains(&(raiders, nation))
    }
}
