//! What a scenario's divisions learn from what they do, as its script says.

use rhai::{FuncArgs, INT};

use asterra_core::simulation::experience::{Deed, ExperienceRules, Fighter};

use crate::{
    api::{deed_figures, fighter_figures},
    scenario::Rule,
};

/// What divisions learn, as a scenario's `fn earned(division, deed)` and `fn reinforced(division)` say: the
/// `ExperienceRules` a game is set up with.
///
/// Both are handed a division as it stands, `#{ unit, raider, experience, tier, companies, most }`, `most` being how
/// many companies it was raised with. The first is handed what it did as well, and returns the experience that is
/// worth. `deed.did` tells which of these it is:
///
/// - `"fought"`, for each of the two in a fight that is still there after it: `#{ attacking, odds, enemy, own, other,
///   helped_by }`. `enemy` is a division, as it was before the fight. `own` and `other` are what it cost the two,
///   `#{ lost, suppressed, destroyed, fell_back, cornered }`. `helped_by` is how many more divisions had attacked an
///   enemy it destroyed, that turn;
/// - `"helped_destroy"`, for each of those: `#{ enemy, others }`, where `others` is how many more attacked it;
/// - `"took_settlement"`: `#{ stage, capital }`, as it was before;
/// - `"took_outpost"`: `#{ outpost, level }`, with the ID of its template;
/// - `"cleared_lair"`: `#{ raiders, level }`;
/// - `"found"`, for the first division of a nation to see something of another's: `#{ what }`, which is
///   `"settlement"`, `"outpost"` or `"lair"`.
///
/// The second returns the experience a division is left with once one of the companies it lost is replaced. It is
/// handed the division as it is before that.
#[derive(Debug)]
pub struct ScriptedExperienceRules {
    pub(crate) earned: Rule,
    pub(crate) reinforced: Rule,
}

impl ExperienceRules for ScriptedExperienceRules {
    fn earned(&self, by: &Fighter, deed: &Deed) -> Result<u32, String> {
        experience(&self.earned, (fighter_figures(by), deed_figures(deed)))
    }

    fn reinforced(&self, unit: &Fighter) -> Result<u32, String> {
        experience(&self.reinforced, (fighter_figures(unit),))
    }
}

/// The experience a rule answers with.
fn experience(rule: &Rule, args: impl FuncArgs) -> Result<u32, String> {
    let told: INT = rule.call(args, "a whole number")?;
    u32::try_from(told).map_err(|_| rule.failure(format!("there is no experience like {told}")))
}
