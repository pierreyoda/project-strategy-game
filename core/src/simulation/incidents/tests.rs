use std::collections::BTreeSet;

use rand::Rng;

use crate::simulation::ids::{EntityIndex, NationId, SettlementId, SimulationID, UnitId};

use super::{Incidents, Subject, stream_of};

fn event(id: &str) -> SimulationID {
    SimulationID::new_abstract_id(id)
}

fn nation(index: usize) -> NationId {
    NationId::from_index(index)
}

fn town(index: usize) -> Subject {
    Subject::Settlement(SettlementId::from_index(index))
}

#[test]
fn test_every_draw_has_a_stream_of_its_own() {
    let events = ["riot", "scandal", "harvest", "signal", "signal_2"];
    let streams: BTreeSet<u32> = (0..4)
        .flat_map(|of| events.map(|id| (of, id)))
        .flat_map(|(of, id)| (0..50).map(move |draw| stream_of(nation(of), &event(id), draw)))
        .collect();
    assert_eq!(streams.len(), 4 * 5 * 50);
    // frozen: another number, and no game replays
    assert_eq!(stream_of(nation(1), &event("riot"), 2), 290_101_772);
}

#[test]
fn test_an_event_more_changes_nothing_of_the_others() {
    let whose = (7, nation(0));
    let draw =
        |incidents: &mut Incidents, id: &str| incidents.rng_for(whose, &event(id)).next_u64();
    let mut alone = Incidents::default();
    let riots = [(); 3].map(|()| draw(&mut alone, "riot"));
    assert_ne!(riots[0], riots[1]);
    let mut among = Incidents::default();
    let others = [(); 3].map(|()| {
        draw(&mut among, "harvest");
        draw(&mut among, "riot")
    });
    assert_eq!(riots, others);
}

#[test]
fn test_what_is_about_something_goes_with_it() {
    let whose = (7, nation(0));
    let unit = Subject::Unit(UnitId::from_index(3));
    let mut incidents = Incidents::default();
    let first = incidents.clock(whose, &event("riot"), town(3)).clone();
    assert_eq!(
        *incidents.clock(whose, &event("riot"), town(3)),
        first,
        "set once"
    );
    incidents.clock(whose, &event("riot"), town(4));
    incidents.clock(whose, &event("mutiny"), unit);

    let other = incidents.clone();
    assert!(!incidents.forget(town(5)));
    assert_eq!(incidents, other);
    assert!(incidents.forget(town(3)));
    assert!(!incidents.forget(town(3)), "nothing is left of it");
    assert_ne!(
        *incidents.clock(whose, &event("riot"), town(3)),
        first,
        "the next to be given its ID starts anew"
    );
    assert!(incidents.forget(unit), "told apart from a settlement");
}
