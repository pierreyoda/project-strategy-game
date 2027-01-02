//! Events, as a scenario writes them: when each one comes, and what each of its options does.
//!
//! ```rhai
//! scenario.define_event(#{
//!     id: "crowded", about: "settlement", again_after: 40,
//!     title: "No room left",
//!     text: |view, city| `Families sleep in the stairwells of ${city.name}.`,
//!     trigger: |view, city| if city.people < city.housing { never() } else { about(20) },
//!     options: [
//!         #{ id: "shelters", text: "Put up shelters", cost: #{ credits: 200 },
//!            effect: |view, city, it| it.effects(city, 10, #{ housing: percent(20) }) },
//!         #{ id: "wait", text: "They will manage",
//!            effect: |view, city, it| it.chance(40, |it| it.people(city, percent(-10))) }
//!     ]
//! });
//! ```
//!
//! What an option does is run as the event happens, to be shown before it is chosen: all it does is write
//! consequences down, through the `it` it is handed. Nothing there is touches the game.

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use rhai::{Dynamic, Engine, FLOAT, FnPtr, INT, ImmutableString, Map, NativeCallContext};

use asterra_core::simulation::{
    economy::ConstructionCosts,
    effects::{Figure, Modifier},
    ids::{EntityIndex, SettlementId, SimulationID, UnitId},
    incidents::{
        Subject,
        consequences::Consequence,
        table::{Coming, HappeningKind, Incident, IncidentPace, SharedClock, SubjectKind, Timing},
    },
    resources::{Resource, ResourceQuantity},
};

pub mod waiting;

use super::{ScriptResult, common::Fields, effects::read_effects, entity_id, memory::plain_from};

/// The icon of an event that names none.
const ICON: &str = "info";

/// The longest wait there is any point in, in turns.
const LONGEST_WAIT: INT = 100_000;

/// What each event is about, by its ID: for one that follows to be about the right thing.
pub type Abouts = BTreeMap<String, SubjectKind>;

/// Something a script says as it is, or works out as the event happens.
#[derive(Clone, Debug)]
pub enum Told<T> {
    Plain(T),
    Asked(FnPtr),
}

/// An event, as a scenario defines it.
#[derive(Clone, Debug)]
pub struct EventDefinition {
    pub incident: Incident,
    pub title: Told<String>,
    pub text: Told<String>,
    pub trigger: Option<FnPtr>,
    pub options: Vec<OptionDefinition>,
}

#[derive(Clone, Debug)]
pub struct OptionDefinition {
    pub id: String,
    pub text: Told<String>,
    pub cost: Told<ConstructionCosts>,
    /// Whether it can be chosen, and why not.
    pub when: Option<FnPtr>,
    pub effect: Option<FnPtr>,
}

impl EventDefinition {
    pub fn read(definition: &Map) -> ScriptResult<Self> {
        let fields = Fields::new(
            "an event",
            definition,
            &[
                "id",
                "icon",
                "about",
                "title",
                "text",
                "trigger",
                "on",
                "clock",
                "again_after",
                "options",
            ],
        )?;
        let id = fields.text("id")?;
        let what = format!("event `{id}`");
        let fields = fields.of(&what);
        let trigger = function(&what, &fields, "trigger")?;
        let on = fields.optional_text("on")?;
        let on = on.map(|name| {
            let known = HappeningKind::ALL.into_iter();
            let kind = known.clone().find(|kind| kind.name() == name);
            kind.ok_or_else(|| {
                let known: Vec<&str> = known.map(HappeningKind::name).collect();
                format!(
                    "{what} comes on `{name}`, which never happens; it takes {}",
                    known.join(", ")
                )
            })
        });
        let clock = fields.optional_text("clock")?;
        let coming = match (on.transpose()?, clock) {
            (Some(_), Some(_)) => {
                return Err(
                    format!("{what} comes `on` something or by a `clock`, not both").into(),
                );
            }
            (Some(kind), None) => Coming::After(kind),
            (None, Some(clock)) => Coming::Sharing(SimulationID::new_abstract_id(&clock)),
            (None, None) if trigger.is_some() => Coming::ByItself,
            (None, None) => Coming::Called,
        };
        let options = fields.maps("options")?;
        let options: Vec<OptionDefinition> = options
            .iter()
            .map(|option| OptionDefinition::read(&what, option))
            .collect::<ScriptResult<_>>()?;
        for (place, option) in options.iter().enumerate() {
            if options[..place].iter().any(|other| other.id == option.id) {
                return Err(format!("{what} has two options `{}`", option.id).into());
            }
        }
        if !options.iter().any(OptionDefinition::is_always_open) {
            return Err(format!(
                "{what} needs an option without a `cost` or a `when`, for whoever can choose no other"
            )
            .into());
        }
        Ok(Self {
            incident: Incident {
                id: SimulationID::new_abstract_id(&id),
                icon: fields.optional_text("icon")?.unwrap_or(ICON.to_string()),
                about: read_about(&what, fields.optional_text("about")?)?,
                coming,
                has_trigger: trigger.is_some(),
                again_after: fields.optional_number("again_after")?,
            },
            title: text(&what, &fields, "title")?,
            text: text(&what, &fields, "text")?,
            trigger,
            options,
        })
    }
}

impl OptionDefinition {
    fn read(event: &str, definition: &Map) -> ScriptResult<Self> {
        let what = format!("an option of {event}");
        let known = ["id", "text", "cost", "when", "effect"];
        let fields = Fields::new(&what, definition, &known)?;
        let id = fields.text("id")?;
        let what = format!("option `{id}` of {event}");
        let fields = fields.of(&what);
        let cost = match function_at(&fields, "cost") {
            Some(asked) => Told::Asked(asked),
            None => Told::Plain(fields.stocks("cost")?),
        };
        Ok(Self {
            text: text(&what, &fields, "text")?,
            cost,
            when: function(&what, &fields, "when")?,
            effect: function(&what, &fields, "effect")?,
            id,
        })
    }

    /// Whether anyone can choose it at any time, which shows without running anything.
    fn is_always_open(&self) -> bool {
        let is_free = match &self.cost {
            Told::Plain(cost) => cost.values().all(|&amount| amount == 0),
            Told::Asked(_) => false,
        };
        is_free && self.when.is_none()
    }
}

/// What an option costs, as a function of a script's works it out.
pub fn read_cost(what: &str, cost: Map) -> ScriptResult<ConstructionCosts> {
    let cost = Map::from([("cost".into(), Dynamic::from_map(cost))]);
    Fields::new(what, &cost, &["cost"])?.stocks("cost")
}

fn read_about(what: &str, about: Option<String>) -> ScriptResult<SubjectKind> {
    let Some(about) = about else {
        return Ok(SubjectKind::Nation);
    };
    let kind = SubjectKind::ALL
        .into_iter()
        .find(|kind| kind.name() == about);
    kind.ok_or_else(|| {
        let known = SubjectKind::ALL.map(SubjectKind::name).join(", ");
        format!("{what} is about a `{about}`; it takes {known}").into()
    })
}

fn function_at(fields: &Fields<'_>, key: &str) -> Option<FnPtr> {
    fields.value(key)?.clone().try_cast::<FnPtr>()
}

fn function(what: &str, fields: &Fields<'_>, key: &str) -> ScriptResult<Option<FnPtr>> {
    match (fields.value(key), function_at(fields, key)) {
        (Some(value), None) => {
            let kind = value.type_name();
            Err(format!("{what}'s `{key}` must be a function, not {kind}").into())
        }
        (_, function) => Ok(function),
    }
}

fn text(what: &str, fields: &Fields<'_>, key: &str) -> ScriptResult<Told<String>> {
    if let Some(asked) = function_at(fields, key) {
        return Ok(Told::Asked(asked));
    }
    let text = fields.text(key)?;
    if text.trim().is_empty() {
        return Err(format!("{what}'s `{key}` is blank").into());
    }
    Ok(Told::Plain(text))
}

/// A clock events share: `#{ id: "daily_life", every: 12, nothing: 10 }`.
pub fn read_clock(definition: &Map) -> ScriptResult<SharedClock> {
    let fields = Fields::new("an event clock", definition, &["id", "every", "nothing"])?;
    Ok(SharedClock {
        id: SimulationID::new_abstract_id(&fields.text("id")?),
        every: fields.number("every")?,
        nothing: fields.optional_number("nothing")?.unwrap_or(0),
    })
}

/// How many events come: `#{ quiet_turns: 3, most_a_turn: 3 }`.
pub fn read_pace(definition: &Map) -> ScriptResult<IncidentPace> {
    let known = ["quiet_turns", "most_a_turn"];
    let fields = Fields::new("the pace of events", definition, &known)?;
    let usual = IncidentPace::default();
    let quiet_turns = fields.optional_number("quiet_turns")?;
    let most_a_turn = fields.optional_number("most_a_turn")?;
    Ok(IncidentPace {
        quiet_turns: quiet_turns.unwrap_or(usual.quiet_turns),
        most_a_turn: most_a_turn.unwrap_or(usual.most_a_turn),
    })
}

/// What an option does, as its function says so: a shared handle, for what it wrote down to be read once it is done.
#[derive(Clone, Debug)]
pub struct Doing {
    written: Rc<RefCell<Vec<Consequence>>>,
    /// What the event is about.
    subject: Subject,
    abouts: Rc<Abouts>,
}

impl Doing {
    pub fn new(subject: Subject, abouts: Rc<Abouts>) -> Self {
        Self {
            written: Rc::default(),
            subject,
            abouts,
        }
    }

    /// Everything written down so far, or that nothing happens. Empties the handle.
    pub fn take(&self) -> Vec<Consequence> {
        let written = self.written.take();
        match written.is_empty() {
            true => vec![Consequence::Nothing],
            false => written,
        }
    }

    fn write(&self, consequence: Consequence) {
        self.written.borrow_mut().push(consequence);
    }

    /// What one of a script's functions writes down, apart from the rest.
    fn aside(&self, context: &NativeCallContext, write: &FnPtr) -> ScriptResult<Vec<Consequence>> {
        let aside = Self::new(self.subject, Rc::clone(&self.abouts));
        let _ = write.call_within_context::<Dynamic>(context, (aside.clone(),))?;
        Ok(aside.take())
    }

    fn chance(
        &self,
        context: &NativeCallContext,
        percent: INT,
        then: &FnPtr,
        otherwise: Option<&FnPtr>,
    ) -> ScriptResult<()> {
        let percent = read_percent("chance", percent)?;
        let otherwise = otherwise.map(|write| self.aside(context, write));
        self.write(Consequence::Chance {
            percent,
            then: self.aside(context, then)?,
            otherwise: otherwise.unwrap_or_else(|| Ok(vec![Consequence::Nothing]))?,
        });
        Ok(())
    }

    fn lasting(&self, place: Option<SettlementId>, turns: INT, effects: &Map) -> ScriptResult<()> {
        self.write(Consequence::Lasting {
            settlement: place,
            turns: read_turns("effects", turns)?,
            effects: read_effects("an option", effects)?,
        });
        Ok(())
    }

    fn follow(&self, event: &str, turns: INT, subject: Option<&Dynamic>) -> ScriptResult<()> {
        let about = self.abouts.get(event);
        let about = about.ok_or_else(|| format!("there is no event `{event}` to follow"))?;
        let subject = match (about, subject) {
            (SubjectKind::Nation, None) => Subject::Nation,
            (_, None) if self.subject.kind() == *about => self.subject,
            (SubjectKind::Settlement, Some(city)) => Subject::Settlement(settlement(city)?),
            (SubjectKind::Unit, Some(unit)) => Subject::Unit(entity(unit, "unit")?),
            (SubjectKind::Nation, Some(_)) => {
                return Err(
                    format!("event `{event}` is about the nation, and nothing else").into(),
                );
            }
            (_, None) => {
                let about = about.name();
                return Err(format!(
                    "event `{event}` is about a {about}: say which, `it.follow(\"{event}\", {turns}, {about})`"
                )
                .into());
            }
        };
        self.write(Consequence::Follow {
            incident: SimulationID::new_abstract_id(event),
            turns: read_turns("follow", turns)?,
            subject,
        });
        Ok(())
    }
}

/// Something of the nation's a script was shown, or its ID alone.
fn entity<I: EntityIndex>(of: &Dynamic, what: &str) -> ScriptResult<I> {
    let id = of.read_lock::<Map>().and_then(|map| map.get("id").cloned());
    let id = id.as_ref().unwrap_or(of).as_int();
    let id = id.map_err(|_| format!("{of} is no {what}, nor the ID of one"))?;
    entity_id(id, what)
}

fn settlement(of: &Dynamic) -> ScriptResult<SettlementId> {
    entity(of, "settlement")
}

fn read_percent(what: &str, percent: INT) -> ScriptResult<u8> {
    let read = u8::try_from(percent).ok().filter(|percent| *percent <= 100);
    read.ok_or_else(|| format!("{what}({percent}) is out of range: from 0 to 100").into())
}

fn read_turns(what: &str, turns: INT) -> ScriptResult<u16> {
    let read = u16::try_from(turns).ok().filter(|&turns| turns > 0);
    read.ok_or_else(|| format!("`it.{what}` takes 1 turn at least, not {turns}").into())
}

/// So many of each resource, `#{ credits: 50 }`.
fn amounts(what: &str, of: Map) -> ScriptResult<Vec<(Resource, ResourceQuantity)>> {
    let of = Map::from([(what.into(), Dynamic::from_map(of))]);
    let fields = Fields::new("an option", &of, &[what])?;
    Ok(fields.stocks(what)?.into_iter().collect())
}

/// When an event comes, as `about(20)` and the others say.
#[derive(Clone, Copy, Debug)]
pub struct ScriptTiming(pub Timing);

fn about(turns: FLOAT) -> ScriptResult<ScriptTiming> {
    if !(1.0..=LONGEST_WAIT as FLOAT).contains(&turns) {
        return Err(format!(
            "about({turns}) is out of range: from 1 turn to {LONGEST_WAIT}, and `never()` past that"
        )
        .into());
    }
    let hundredths = (turns * 100.0).round() as u32;
    Ok(ScriptTiming(Timing::About(Figure::shared(hundredths, 100))))
}

pub fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<ScriptTiming>("Timing")
        // not now: what was waited so far is kept
        .register_fn("never", || ScriptTiming(Timing::Never))
        // in so many turns on average, were things to stay as they are
        .register_fn("about", |turns: INT| about(turns as FLOAT))
        .register_fn("about", about)
        .register_fn("now", || ScriptTiming(Timing::Now))
        // for one on a shared clock: how likely it is to be the one that comes, against the others
        .register_fn("weight", |weight: INT| -> ScriptResult<ScriptTiming> {
            let weight = u32::try_from(weight)
                .map_err(|_| format!("weight({weight}) is out of range: 0 at least"))?;
            Ok(ScriptTiming(Timing::Weight(weight)))
        })
        // for one that comes `on` something: so many times out of 100
        .register_fn("chance", |percent: INT| -> ScriptResult<ScriptTiming> {
            let percent = read_percent("chance", percent)?;
            Ok(ScriptTiming(Timing::Chance(percent)))
        });
    engine
        .register_type_with_name::<Doing>("Doing")
        .register_fn("gain", |it: &mut Doing, of: Map| -> ScriptResult<()> {
            // no more than there is room for
            for (resource, amount) in amounts("gain", of)? {
                it.write(Consequence::gain(resource, amount));
            }
            Ok(())
        })
        .register_fn("lose", |it: &mut Doing, of: Map| -> ScriptResult<()> {
            // no more than there is: what has to be paid is a `cost`
            for (resource, amount) in amounts("lose", of)? {
                it.write(Consequence::Lose { resource, amount });
            }
            Ok(())
        })
        .register_fn(
            "people",
            // so many more in a settlement, or fewer, or `percent(-10)` of them
            |it: &mut Doing, city: Dynamic, change: INT| -> ScriptResult<()> {
                let units = i32::try_from(change)
                    .map_err(|_| format!("{change} is no number of people"))?;
                it.write(Consequence::People {
                    settlement: settlement(&city)?,
                    change: Modifier::units(units),
                });
                Ok(())
            },
        )
        .register_fn(
            "people",
            |it: &mut Doing, city: Dynamic, change: Modifier| -> ScriptResult<()> {
                it.write(Consequence::People {
                    settlement: settlement(&city)?,
                    change,
                });
                Ok(())
            },
        )
        .register_fn(
            "effects",
            // what moves a settlement's figures for so many turns, this one included: written like a trait's
            |it: &mut Doing, city: Dynamic, turns: INT, effects: Map| -> ScriptResult<()> {
                it.lasting(Some(settlement(&city)?), turns, &effects)
            },
        )
        .register_fn(
            "effects",
            // or those of all the nation has
            |it: &mut Doing, turns: INT, effects: Map| it.lasting(None, turns, &effects),
        )
        .register_fn(
            "unit",
            // one comes out next to a settlement, if there is room
            |it: &mut Doing, city: Dynamic, template: ImmutableString| -> ScriptResult<()> {
                it.write(Consequence::Unit {
                    template: SimulationID::new_abstract_id(&template),
                    settlement: settlement(&city)?,
                });
                Ok(())
            },
        )
        .register_fn(
            "companies",
            // so many a unit lost come back, or it loses more: it is gone with the last of them
            |it: &mut Doing, unit: Dynamic, change: INT| -> ScriptResult<()> {
                let change = i8::try_from(change)
                    .map_err(|_| format!("{change} is no number of companies"))?;
                it.write(Consequence::Companies {
                    unit: entity::<UnitId>(&unit, "unit")?,
                    change,
                });
                Ok(())
            },
        )
        .register_fn(
            "replace_mayor",
            |it: &mut Doing, city: Dynamic| -> ScriptResult<()> {
                it.write(Consequence::ReplaceMayor {
                    settlement: settlement(&city)?,
                });
                Ok(())
            },
        )
        .register_fn(
            "research",
            // points for what its nation researches
            |it: &mut Doing, points: INT| -> ScriptResult<()> {
                let points = u32::try_from(points)
                    .map_err(|_| format!("{points} is no number of research points"))?;
                it.write(Consequence::Research { points, lost: 0 });
                Ok(())
            },
        )
        .register_fn(
            "truce",
            // raiders leave the nation alone for so many turns, this one included, and their lair gets so much strength
            |it: &mut Doing,
             raiders: ImmutableString,
             turns: INT,
             strength: INT|
             -> ScriptResult<()> {
                let strength = u32::try_from(strength)
                    .map_err(|_| format!("{strength} is no strength for a lair to get"))?;
                it.write(Consequence::Truce {
                    raiders: SimulationID::new_abstract_id(&raiders),
                    turns: read_turns("truce", turns)?,
                    strength,
                });
                Ok(())
            },
        )
        .register_fn("nothing", |it: &mut Doing| it.write(Consequence::Nothing))
        .register_fn(
            "chance",
            // one or the other, the first so many times out of 100: both are shown, with the odds
            |context: NativeCallContext,
             it: &mut Doing,
             percent: INT,
             then: FnPtr,
             otherwise: FnPtr| {
                it.chance(&context, percent, &then, Some(&otherwise))
            },
        )
        .register_fn(
            "chance",
            // or nothing
            |context: NativeCallContext, it: &mut Doing, percent: INT, then: FnPtr| {
                it.chance(&context, percent, &then, None)
            },
        )
        .register_fn(
            "unknown",
            // something the nation is only told of once it has happened
            |context: NativeCallContext, it: &mut Doing, write: FnPtr| -> ScriptResult<()> {
                let written = it.aside(&context, &write)?;
                it.write(Consequence::Unknown(written));
                Ok(())
            },
        )
        .register_fn(
            "follow",
            // another event happens so many turns later, to the same settlement or unit if it is about one
            |it: &mut Doing, event: ImmutableString, turns: INT| it.follow(&event, turns, None),
        )
        .register_fn(
            "follow",
            |it: &mut Doing, event: ImmutableString, turns: INT, subject: Dynamic| {
                it.follow(&event, turns, Some(&subject))
            },
        )
        .register_fn(
            "remember",
            // plain data, read back as `view.memory.name` by every event from then on; `()` to forget it. Nobody is
            // told
            |context: NativeCallContext,
             it: &mut Doing,
             name: ImmutableString,
             value: Dynamic|
             -> ScriptResult<()> {
                let value = plain_from(&value, context.engine())?;
                it.write(Consequence::Remember {
                    name: name.to_string(),
                    value,
                });
                Ok(())
            },
        );
}
