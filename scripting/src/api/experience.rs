//! Experience: the tiers a scenario defines, as they are read and as scripts see them, and what its rules are handed of
//! who did what.

use rhai::{Dynamic, INT, ImmutableString, Map};

use asterra_core::simulation::{
    combat::{BEST_ODDS, WORST_ODDS},
    experience::{Bonuses, Deed, Endurance, Engagement, Fighter, Find, Tier, Tiers, Toll},
};

use super::{ScriptResult, common::Fields, view::template_name};

/// The most a bonus moves the odds: from one end of a scenario's tables to the other.
const MOST_ODDS: u8 = (BEST_ODDS - WORST_ODDS) as u8;

/// The most chevrons there is room for on the map.
const MOST_CHEVRONS: u8 = 5;

/// `#{ tiers: [#{ id: "green", name: "Green", from: 0 }, ...] }`, the one units start in first.
pub fn read_tiers(definition: &Map) -> ScriptResult<Tiers> {
    let fields = Fields::new("experience", definition, &["tiers"])?;
    let tiers = fields.maps("tiers")?;
    if tiers.is_empty() {
        return Err("experience has no tiers".into());
    }
    let tiers = tiers.iter().map(read_tier).collect::<ScriptResult<_>>()?;
    Ok(Tiers::new(tiers)?)
}

fn read_tier(definition: &Map) -> ScriptResult<Tier> {
    let fields = Fields::new(
        "a tier",
        definition,
        &["id", "name", "from", "chevrons", "bonuses"],
    )?;
    let id = fields.text("id")?;
    let what = format!("the tier `{id}`");
    let fields = fields.of(&what);
    let bonuses = fields.optional_map("bonuses")?.unwrap_or_default();
    Ok(Tier {
        name: fields.text("name")?,
        from: fields.number("from")?,
        chevrons: up_to(MOST_CHEVRONS, &what, &fields, "chevrons")?,
        bonuses: read_bonuses(&format!("what {what} gives"), &bonuses)?,
        id,
    })
}

/// What a tier gives: nothing of what it leaves out.
fn read_bonuses(what: &str, bonuses: &Map) -> ScriptResult<Bonuses> {
    let fields = Fields::new(
        what,
        bonuses,
        &[
            "attack",
            "defence",
            "recovery",
            "movement",
            "sight",
            "overruns",
            "digs_in_at_once",
            "shortage",
        ],
    )?;
    let longer = fields.optional_map("shortage")?.unwrap_or_default();
    let of_shortage = format!("the `shortage` of {what}");
    let longer = Fields::new(
        &of_shortage,
        &longer,
        &["no_attack", "suppressed", "losing"],
    )?;
    Ok(Bonuses {
        attack: up_to(MOST_ODDS, what, &fields, "attack")?,
        defence: up_to(MOST_ODDS, what, &fields, "defence")?,
        recovery: fields.optional_number("recovery")?.unwrap_or(0),
        movement: fields.optional_number("movement")?.unwrap_or(0),
        sight: fields.optional_number("sight")?.unwrap_or(0),
        overruns: up_to(100, what, &fields, "overruns")?,
        digs_in_at_once: fields.optional_flag("digs_in_at_once")?.unwrap_or(false),
        shortage: Endurance {
            no_attack: longer.optional_number("no_attack")?.unwrap_or(0),
            suppressed: longer.optional_number("suppressed")?.unwrap_or(0),
            losing: longer.optional_number("losing")?.unwrap_or(0),
        },
    })
}

/// A tier as scripts see it: as a scenario defines it, with all that it gives.
pub fn tier_figures(tier: &Tier) -> Map {
    let given = tier.bonuses;
    let later = given.shortage;
    let shortage = figures([
        ("no_attack", INT::from(later.no_attack).into()),
        ("suppressed", INT::from(later.suppressed).into()),
        ("losing", INT::from(later.losing).into()),
    ]);
    let bonuses = figures([
        ("attack", INT::from(given.attack).into()),
        ("defence", INT::from(given.defence).into()),
        ("recovery", INT::from(given.recovery).into()),
        ("movement", INT::from(given.movement).into()),
        ("sight", INT::from(given.sight).into()),
        ("overruns", INT::from(given.overruns).into()),
        ("digs_in_at_once", given.digs_in_at_once.into()),
        ("shortage", shortage.into()),
    ]);
    figures([
        ("id", tier.id.clone().into()),
        ("name", tier.name.clone().into()),
        ("from", INT::from(tier.from).into()),
        ("chevrons", INT::from(tier.chevrons).into()),
        ("bonuses", bonuses.into()),
    ])
}

/// The ID of the tier so much experience is in; empty in a scenario without any.
pub fn tier_id(tiers: &Tiers, experience: u32) -> ImmutableString {
    let tier = tiers.at(experience);
    tier.map_or_else(ImmutableString::new, |tier| tier.id.as_str().into())
}

/// A number no higher than `most`, 0 when it is left out.
fn up_to(most: u8, what: &str, fields: &Fields<'_>, key: &str) -> ScriptResult<u8> {
    let number = fields.optional_number(key)?.unwrap_or(0);
    if number > most {
        return Err(format!("{what} has a `{key}` of {number}; it goes up to {most}").into());
    }
    Ok(number)
}

/// A division as the rules weigh it: `#{ unit, raider, experience, tier, companies, most }`.
pub fn fighter_figures(fighter: &Fighter) -> Map {
    figures([
        ("unit", template_name(&fighter.template).into()),
        ("raider", fighter.is_raider.into()),
        ("experience", INT::from(fighter.experience).into()),
        ("tier", fighter.tier.clone().into()),
        ("companies", INT::from(fighter.companies).into()),
        ("most", INT::from(fighter.most).into()),
    ])
}

/// What a division did: `did` tells which kind of deed it is, and the rest goes with the kind.
pub fn deed_figures(deed: &Deed) -> Map {
    match deed {
        Deed::Fought(fight) => fight_figures(fight),
        Deed::HelpedDestroy { enemy, others } => figures([
            ("did", "helped_destroy".into()),
            ("enemy", fighter_figures(enemy).into()),
            ("others", INT::from(*others).into()),
        ]),
        Deed::TookSettlement { stage, capital } => figures([
            ("did", "took_settlement".into()),
            ("stage", stage.name().into()),
            ("capital", (*capital).into()),
        ]),
        Deed::TookOutpost { template, level } => figures([
            ("did", "took_outpost".into()),
            ("outpost", template_name(template).into()),
            ("level", INT::from(*level).into()),
        ]),
        Deed::ClearedLair { raiders, level } => figures([
            ("did", "cleared_lair".into()),
            ("raiders", template_name(raiders).into()),
            ("level", INT::from(*level).into()),
        ]),
        Deed::Found(find) => {
            let what = match find {
                Find::Settlement => "settlement",
                Find::Outpost => "outpost",
                Find::Lair => "lair",
            };
            figures([("did", "found".into()), ("what", what.into())])
        }
    }
}

fn fight_figures(fight: &Engagement) -> Map {
    figures([
        ("did", "fought".into()),
        ("attacking", fight.attacking.into()),
        ("odds", INT::from(fight.odds).into()),
        ("enemy", fighter_figures(&fight.enemy).into()),
        ("own", toll_figures(fight.own).into()),
        ("other", toll_figures(fight.other).into()),
        ("helped_by", INT::from(fight.helped_by).into()),
    ])
}

fn toll_figures(toll: Toll) -> Map {
    figures([
        ("lost", INT::from(toll.lost).into()),
        ("suppressed", INT::from(toll.suppressed).into()),
        ("destroyed", toll.destroyed.into()),
        ("fell_back", toll.fell_back.into()),
        ("cornered", toll.cornered.into()),
    ])
}

fn figures<const N: usize>(figures: [(&str, Dynamic); N]) -> Map {
    let figures = figures.into_iter();
    figures
        .map(|(name, figure)| (name.into(), figure))
        .collect()
}
