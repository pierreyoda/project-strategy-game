use crate::{
    game::projection::{self, LairMeta, RaidMeta, SnapshotMeta, Viewer},
    simulation::{
        ids::{NationId, UnitId},
        incidents::consequences::Consequence,
        raiders::{RaiderRules, Reward, raids::Bearing},
        resources::Resource,
    },
};

use super::{BAND, DIVISION, Land, at, named, rules};

const OURS: (i16, i16) = (4, 4);

/// `rules`, camps rising after 7 turns with a band to guard them, 50 metals to find there.
fn rewarding() -> RaiderRules {
    let mut rules = rules();
    let bandits = rules.sides.get_mut(&named("bandits")).unwrap();
    bandits.levels[0].guards = vec![named(BAND)];
    bandits.levels[0].rises_after = Some(7);
    bandits.levels[0].reward = Reward {
        goods: [(Resource::Metals, 50)].into(),
        research: 0,
    };
    rules
}

impl Land {
    fn shown_to(&self, viewer: impl Into<Viewer>) -> SnapshotMeta {
        projection::snapshot(self.world(), viewer.into(), 1).meta
    }

    fn raids_shown_to(&self, nation: NationId) -> Vec<RaidMeta> {
        let mut nations = self.shown_to(nation).nations.into_iter();
        let nation = nations.find(|shown| shown.id == nation.raw());
        nation.expect("it is in the game").raids
    }

    fn lairs_shown_to(&self, viewer: impl Into<Viewer>) -> Vec<LairMeta> {
        self.shown_to(viewer).lairs
    }

    /// Give the camp strength, and credits its raiders stole.
    fn fill(&mut self, strength: u32, credits: u32) {
        let camp = self.camp;
        self.write(|world| {
            let camp = world.building_mut(camp).unwrap();
            let stolen = [(Resource::Credits, credits)].into();
            camp.lair_mut().unwrap().take_in(&stolen, strength);
        });
    }

    /// Have our nation look at the camp, from next to it.
    fn watch_the_camp(&mut self) -> UnitId {
        let scout = self.place(DIVISION, self.us, (14, 2));
        self.session.look_around_for(self.us);
        scout
    }

    fn leave(&mut self, scout: UnitId) {
        self.write(|world| world.remove_unit(scout));
        self.session.look_around_for(self.us);
    }
}

#[test]
fn test_everyone_is_told_which_nations_are_raiders() {
    let land = Land::new();
    let shown = land.shown_to(land.us).nations;
    let sides: Vec<_> = shown.iter().map(|it| it.raiders.as_deref()).collect();
    assert_eq!(sides, [None, None, Some("bandits"), Some("aliens")]);
}

#[test]
fn test_lairs_are_told_from_outposts() {
    let land = Land::new();
    let templates = land.shown_to(land.us).building_templates;
    let lairs = templates.iter().filter(|template| template.lair);
    let mut lairs: Vec<_> = lairs.map(|template| template.id.as_str()).collect();
    lairs.sort_unstable();
    assert_eq!(lairs, ["camp", "nest"]);
}

#[test]
fn test_a_raid_is_told_to_the_nation_it_is_on_alone() {
    let mut land = Land::new();
    land.fill(200, 0);
    assert!(land.raids_shown_to(land.us).is_empty());
    land.raid(OURS, &[BAND, BAND]).unwrap();
    // it has never been near the camp: it is not told where the raid comes from, nor how strong it is
    let told = RaidMeta {
        from: land.bandits.raw(),
        target: land.world().tile_index(at(OURS)).unwrap(),
        side: Bearing::East,
        sets_out_in: 3,
        lair: None,
        count: None,
    };
    assert_eq!(land.raids_shown_to(land.us), [told]);
    assert!(land.raids_shown_to(land.them).is_empty());
    let theirs = land.shown_to(land.them).nations;
    assert!(theirs.iter().all(|nation| nation.raids.is_empty()));
}

#[test]
fn test_a_raid_from_a_lair_in_sight_is_told_in_full() {
    let mut land = Land::new();
    land.fill(200, 0);
    let camp = land.world().tile_index(at((14, 1)));
    let scout = land.watch_the_camp();
    land.raid(OURS, &[BAND, BAND]).unwrap();
    let told = |land: &Land| {
        let [raid] = land.raids_shown_to(land.us).try_into().unwrap();
        (raid.sets_out_in, raid.lair, raid.count)
    };
    assert_eq!(told(&land), (3, camp, Some(2)));
    land.end_turn();
    // those that came out count as well as those yet to
    assert_eq!(told(&land), (2, camp, Some(2)));
    // the camp stays on its map, but for what goes on there
    land.leave(scout);
    assert_eq!(told(&land), (2, camp, None));
}

#[test]
fn test_how_many_raiders_there_are_is_not_told_once_they_are_out() {
    let mut land = Land::new();
    land.fill(200, 0);
    land.watch_the_camp();
    land.raid(OURS, &[BAND, BAND]).unwrap();
    (0..3).for_each(|_| land.end_turn());
    let [raid] = land.raids_shown_to(land.us).try_into().unwrap();
    assert_eq!((raid.sets_out_in, raid.count), (0, None));
}

#[test]
fn test_what_shows_of_a_lair() {
    let mut land = Land::under(rewarding());
    assert!(land.lairs_shown_to(land.us).is_empty());

    land.fill(120, 30);
    land.place_from(land.camp, BAND, (15, 2));
    let scout = land.watch_the_camp();
    let [camp] = land.lairs_shown_to(land.us).try_into().unwrap();
    assert_eq!((camp.building, camp.sends), (land.camp.raw(), 3));
    let all = [
        Consequence::gain(Resource::Credits, 30),
        Consequence::gain(Resource::Metals, 50),
    ];
    assert_eq!(camp.finds, all);
    let seen = camp.seen.expect("it is in sight");
    assert_eq!((seen.strength, seen.keeps), (120, 300));
    assert_eq!(seen.rises_in, Some(7));
    assert_eq!(seen.guards, [(BAND.to_string(), 1)].into());
    assert_eq!(seen.loot, [(Resource::Credits, 30)].into());

    // from memory, only what every lair of its level has
    land.leave(scout);
    let [camp] = land.lairs_shown_to(land.us).try_into().unwrap();
    assert_eq!(camp.seen, None);
    assert_eq!(camp.finds, all[1..]);

    // the whole map shows it to anyone
    let whole = Viewer {
        nation: land.them,
        whole_map: true,
    };
    assert!(land.lairs_shown_to(land.them).is_empty());
    assert!(land.lairs_shown_to(whole)[0].seen.is_some());
}

#[test]
fn test_the_raiders_out_on_a_raid_are_no_guards() {
    let mut land = Land::under(rewarding());
    land.fill(300, 0);
    land.watch_the_camp();
    land.raid(OURS, &[BAND, BAND]).unwrap();
    land.end_turn();
    let [camp] = land.lairs_shown_to(land.us).try_into().unwrap();
    let guards = camp.seen.map(|seen| seen.guards);
    assert_eq!(guards, Some([(BAND.to_string(), 1)].into()));
}
