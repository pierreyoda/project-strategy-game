//! The market a nation trades goods for credits at.
//!
//! Each nation has a market of its own: the scenario says what is traded and at what price, and what a nation
//! buys and sells moves its own prices alone. A lot bought makes the next one dearer, a lot sold makes it
//! cheaper, and every turn brings a price some of the way back to what it usually is. Buying always costs
//! more than selling brings in, so that nobody lives off it: see `MarketRules::check`.
//!
//! A price is kept as a `Rate`, in thousandths of what it usually is, for the very same trade to come to the
//! very same credits everywhere: in a replay, for an AI that wonders, and in the client, which works it out
//! as well (`state/market.ts`).

use std::{
    collections::{BTreeMap, VecDeque},
    fmt,
};

use crate::game::state::{World, WorldMut};

use super::{
    ids::NationId,
    resources::{Resource, ResourceDataStorage, ResourceDataStore, ResourceQuantity, quantity},
    storage::{self, Storage},
};

/// So many lots of each good: bought above zero, sold below.
pub type Lots = BTreeMap<Resource, i64>;

/// How many turns of its prices a nation can look back on, the one being played included.
pub const TURNS_KEPT: usize = 30;

/// A price, in thousandths of what it usually is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rate(u16);

impl Rate {
    pub const USUAL: Self = Self(1000);

    /// So many hundredths of the usual price.
    pub const fn percent(percent: u16) -> Self {
        Self(percent.saturating_mul(10))
    }

    pub const fn from_thousandths(thousandths: u16) -> Self {
        Self(thousandths)
    }

    pub fn thousandths(self) -> u16 {
        self.0
    }

    /// What usually costs `price`, at this rate: to the nearest credit, a half going up.
    pub fn of(self, price: ResourceQuantity) -> ResourceQuantity {
        quantity((u64::from(price) * u64::from(self.0) + 500) / 1000)
    }
}

impl Default for Rate {
    fn default() -> Self {
        Self::USUAL
    }
}

/// What a good is traded for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Good {
    /// How much of it changes hands at once.
    pub lot: ResourceQuantity,
    /// What a lot usually costs, and what one usually brings in.
    pub buy: ResourceQuantity,
    pub sell: ResourceQuantity,
}

/// What the scenario makes of the market.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketRules {
    pub goods: BTreeMap<Resource, Good>,
    /// How far a lot moves the price of its good.
    pub step: Rate,
    /// How much of the way back to the usual one a turn brings a price, in hundredths.
    pub recovery: u8,
    /// How far a price goes, whatever is traded.
    pub lowest: Rate,
    pub highest: Rate,
}

impl MarketRules {
    /// Whether they hold together: `Err` says what does not. Above all, buying and selling back has to cost
    /// something wherever the price is, or credits would come out of nothing.
    pub fn check(&self) -> Result<(), String> {
        if self.goods.is_empty() {
            return Err("the market trades nothing".to_string());
        }
        if self.recovery > 100 {
            return Err("the market's `recovery` is in percent: 100 at most".to_string());
        }
        if self.lowest > Rate::USUAL || self.lowest.0 == 0 || self.highest < Rate::USUAL {
            return Err(
                "the market's prices go from a `lowest` of 1 to 100 percent to a `highest` of 100 or more"
                    .to_string(),
            );
        }
        for (&resource, good) in &self.goods {
            if resource == Resource::Credits || !resource.is_stored() {
                return Err(format!(
                    "the market trades {}, which is no good",
                    resource.name()
                ));
            }
            if good.lot == 0 {
                return Err(format!(
                    "the market trades {} by lots of none",
                    resource.name()
                ));
            }
            let pays_off = (self.lowest.0..=self.highest.0)
                .map(Rate)
                .find(|&rate| self.moved(rate, 1).of(good.sell) >= rate.of(good.buy));
            if let Some(rate) = pays_off {
                return Err(format!(
                    "the market sells {} for {} and buys it back for {}: it has to cost something",
                    resource.name(),
                    rate.of(good.buy),
                    self.moved(rate, 1).of(good.sell)
                ));
            }
        }
        Ok(())
    }

    /// Where so many lots leave a price, bought above zero and sold below.
    fn moved(&self, rate: Rate, lots: i32) -> Rate {
        let moved = i32::from(rate.0).saturating_add(lots.saturating_mul(i32::from(self.step.0)));
        let within = moved.clamp(i32::from(self.lowest.0), i32::from(self.highest.0));
        Rate(within as u16)
    }

    /// Where a turn leaves a price: some of the way back, and all of it in the end, since what is left of the
    /// way is rounded down.
    fn eased(&self, rate: Rate) -> Rate {
        let away = i32::from(rate.0) - i32::from(Rate::USUAL.0);
        let left = away * (100 - i32::from(self.recovery)) / 100;
        Rate((i32::from(Rate::USUAL.0) + left) as u16)
    }

    /// What a trade comes to at a nation's `prices`, whether or not it can have it.
    pub fn quote(&self, prices: &Prices, lots: &Lots) -> Result<Quote, TradeRefusal> {
        let mut quote = Quote::default();
        for (&resource, &count) in lots.iter().filter(|&(_, &count)| count != 0) {
            let good = self
                .goods
                .get(&resource)
                .ok_or(TradeRefusal::NotTraded(resource))?;
            let mut left = count.unsigned_abs();
            // more than anybody holds
            let amount = u64::from(good.lot)
                .checked_mul(left)
                .and_then(|amount| ResourceQuantity::try_from(amount).ok())
                .ok_or(TradeRefusal::TooMany(resource))?;
            let mut rate = prices.rate_of(resource);
            while left > 0 {
                let (price, next) = if count > 0 {
                    (i64::from(rate.of(good.buy)), self.moved(rate, 1))
                } else {
                    (-i64::from(rate.of(good.sell)), self.moved(rate, -1))
                };
                // the rest all go at a price that moves no further, however many they are
                let lots = if next == rate { left } else { 1 };
                quote.cost = quote.cost.saturating_add(price.saturating_mul(lots as i64));
                left -= lots;
                rate = next;
            }
            let side = if count > 0 {
                &mut quote.bought
            } else {
                &mut quote.sold
            };
            side.insert(resource, amount);
            quote.rates.insert(resource, rate);
        }
        if quote.rates.is_empty() {
            return Err(TradeRefusal::Nothing);
        }
        Ok(quote)
    }
}

/// What a trade comes to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quote {
    /// The credits it costs: below zero, those it brings in.
    pub cost: i64,
    pub bought: BTreeMap<Resource, ResourceQuantity>,
    pub sold: BTreeMap<Resource, ResourceQuantity>,
    /// Where it leaves the price of each good in it.
    pub rates: BTreeMap<Resource, Rate>,
}

impl Quote {
    /// The trade in a sentence, once it is made.
    pub fn told(&self) -> String {
        let listed = |goods: &BTreeMap<Resource, ResourceQuantity>| {
            let goods: Vec<String> = goods
                .iter()
                .map(|(&resource, &amount)| match (resource, amount) {
                    (Resource::Vehicles, 1) => "1 vehicle".to_string(),
                    _ => format!("{amount} {}", resource.label()),
                })
                .collect();
            goods.join(", ")
        };
        let credits = match self.cost.unsigned_abs() {
            1 => "1 credit".to_string(),
            credits => format!("{credits} credits"),
        };
        match (self.bought.is_empty(), self.sold.is_empty()) {
            (false, true) => format!("Bought {} for {credits}.", listed(&self.bought)),
            (true, _) => format!("Sold {} for {credits}.", listed(&self.sold)),
            (false, false) => format!(
                "Bought {} and sold {}: {credits} {}.",
                listed(&self.bought),
                listed(&self.sold),
                if self.cost > 0 { "paid" } else { "earned" }
            ),
        }
    }
}

/// Why a nation cannot have a trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TradeRefusal {
    /// The scenario has no market.
    NoMarket,
    Nothing,
    NotTraded(Resource),
    /// More than a stockpile ever holds.
    TooMany(Resource),
    /// It has room for `room` more only.
    NoRoom {
        resource: Resource,
        room: ResourceQuantity,
    },
    /// It holds less than it sells, or than the whole comes to.
    Short {
        resource: Resource,
        missing: ResourceQuantity,
    },
}

impl fmt::Display for TradeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoMarket => write!(f, "there is no market"),
            Self::Nothing => write!(f, "nothing is bought or sold"),
            Self::NotTraded(resource) => {
                write!(f, "the market does not trade {}", resource.label())
            }
            Self::TooMany(resource) => {
                write!(f, "that is more {} than there is", resource.label())
            }
            Self::NoRoom { resource, room } => {
                write!(f, "there is room for {room} more {}", resource.label())
            }
            Self::Short { resource, missing } => {
                write!(f, "{missing} more {} needed", resource.label())
            }
        }
    }
}

/// What a nation's trades have made of the price of a good.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Price {
    now: Rate,
    /// Where each of the last turns left it, the oldest first: `TURNS_KEPT` at most, this one included.
    past: VecDeque<Rate>,
}

/// A nation's own prices. One it never traded at is the usual one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prices(BTreeMap<Resource, Price>);

impl Prices {
    /// Those of a nation whose goods are at the given rates, with no past to look back on.
    pub fn at(rates: impl IntoIterator<Item = (Resource, Rate)>) -> Self {
        let priced = |(resource, now)| {
            let past = VecDeque::new();
            (resource, Price { now, past })
        };
        Self(rates.into_iter().map(priced).collect())
    }

    pub fn rate_of(&self, resource: Resource) -> Rate {
        self.0.get(&resource).map_or(Rate::USUAL, |price| price.now)
    }

    /// Where each of the last turns left the price of a good, the oldest first, and this one not counted.
    pub fn past_of(&self, resource: Resource) -> impl Iterator<Item = Rate> + '_ {
        self.0
            .get(&resource)
            .into_iter()
            .flat_map(|price| price.past.iter().copied())
    }

    fn end_turn(&mut self, rules: &MarketRules) {
        for &resource in rules.goods.keys() {
            let price = self.0.entry(resource).or_default();
            price.past.push_back(price.now);
            while price.past.len() >= TURNS_KEPT {
                price.past.pop_front();
            }
            price.now = rules.eased(price.now);
        }
    }
}

/// The market as one nation has it: the rules, its own prices, and what it has to trade with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Market {
    rules: MarketRules,
    prices: Prices,
    stockpile: ResourceDataStorage,
    limits: Storage,
}

impl Market {
    /// None in a world where nothing is traded.
    pub fn of(world: &World, nation: NationId) -> Option<Self> {
        let trader = world.nations().get(nation)?;
        Some(Self {
            rules: world.market_rules()?.clone(),
            prices: trader.prices().clone(),
            stockpile: trader.resources().clone(),
            limits: storage::limits_of(world, nation),
        })
    }

    pub fn rules(&self) -> &MarketRules {
        &self.rules
    }

    pub fn prices(&self) -> &Prices {
        &self.prices
    }

    /// How much more of a resource the nation can take in.
    pub fn room_for(&self, resource: Resource) -> ResourceQuantity {
        // no pile grows past what a quantity holds, limit or not
        storage::room_for(&self.limits, &self.stockpile, resource, 0)
            .min(ResourceQuantity::MAX - self.stockpile.quantity_of(resource))
    }

    /// What a trade comes to, whether or not the nation can have it: what there is to save up for.
    pub fn price(&self, lots: &Lots) -> Result<Quote, TradeRefusal> {
        self.rules.quote(&self.prices, lots)
    }

    /// What a trade comes to, or why the nation cannot have it: it has to hold what it sells, to have room for
    /// what it buys, and to be able to pay for the whole.
    pub fn offer(&self, lots: &Lots) -> Result<Quote, TradeRefusal> {
        let quote = self.price(lots)?;
        for (&resource, &amount) in &quote.sold {
            let held = self.stockpile.quantity_of(resource);
            if held < amount {
                let missing = amount - held;
                return Err(TradeRefusal::Short { resource, missing });
            }
        }
        for (&resource, &amount) in &quote.bought {
            let room = self.room_for(resource);
            if room < amount {
                return Err(TradeRefusal::NoRoom { resource, room });
            }
        }
        let missing = quote.cost - i64::from(self.stockpile.quantity_of(Resource::Credits));
        if missing > 0 {
            return Err(TradeRefusal::Short {
                resource: Resource::Credits,
                missing: ResourceQuantity::try_from(missing).unwrap_or(ResourceQuantity::MAX),
            });
        }
        Ok(quote)
    }
}

/// Make a trade a nation was offered.
pub fn trade(world: &mut WorldMut<'_>, nation: NationId, quote: &Quote) {
    let Some(trader) = world.nation_mut(nation) else {
        return;
    };
    let stockpile = trader.resources_mut();
    for (&resource, &amount) in &quote.sold {
        stockpile.consume(resource, amount);
    }
    for (&resource, &amount) in &quote.bought {
        stockpile.replenish(resource, amount);
    }
    let credits = quantity(quote.cost.unsigned_abs());
    if quote.cost > 0 {
        stockpile.consume(Resource::Credits, credits);
    } else {
        stockpile.replenish(Resource::Credits, credits);
    }
    let prices = trader.prices_mut();
    for (&resource, &rate) in &quote.rates {
        prices.0.entry(resource).or_default().now = rate;
    }
}

/// Have every nation's prices remember the turn, and ease.
pub fn end_turn(world: &mut WorldMut<'_>) {
    let Some(rules) = world.world().market_rules().cloned() else {
        return;
    };
    let traders = world.world().contenders();
    let traders: Vec<NationId> = traders.map(|(id, _)| id).collect();
    for id in traders {
        if let Some(nation) = world.nation_mut(id) {
            nation.prices_mut().end_turn(&rules);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        game::{
            commands::{CommandRejection, GameCommand},
            events::GameEvent,
            session::GameSession,
            state::World,
            turn::{StepBudget, TurnProgress},
        },
        hex_map::{HexMap, HexMapStorage, shape::RectangularHexMapShape, tile::HexMapTile},
        simulation::{
            ids::{NationId, SimulationID},
            nations::Nation,
            resources::{Resource, ResourceDataStore, ResourceQuantity},
        },
    };

    use super::{Good, Lots, MarketRules, Prices, Rate, TURNS_KEPT, TradeRefusal};

    /// Metals by 10 at 52 and 28, oil by 5 at 40 and 10, vehicles at 110 and 15.
    fn rules() -> MarketRules {
        let good = |lot, buy, sell| Good { lot, buy, sell };
        MarketRules {
            goods: [
                (Resource::Metals, good(10, 52, 28)),
                (Resource::Oil, good(5, 40, 10)),
                (Resource::Vehicles, good(1, 110, 15)),
            ]
            .into(),
            step: Rate(20),
            recovery: 5,
            lowest: Rate(200),
            highest: Rate(3000),
        }
    }

    fn lots<const N: usize>(lots: [(Resource, i64); N]) -> Lots {
        lots.into()
    }

    /// Two nations with a market, no land worth the name, and room for 100 oil: the first holds 1,000
    /// credits, 200 metals and 90 oil.
    struct Trading {
        session: GameSession,
        first: NationId,
        second: NationId,
    }

    impl Trading {
        fn new(rules: Option<MarketRules>) -> Self {
            let shape = RectangularHexMapShape::new(6, 4);
            let mut tiles = HexMapStorage::with_capacity(shape.tiles_count());
            for coords in shape.coords() {
                tiles.insert(coords, HexMapTile::from_properties(120));
            }
            let mut world = World::new(shape, HexMap::from_tiles(tiles));
            world.set_storage([(Resource::Oil, 100)].into());
            if let Some(rules) = rules {
                world.set_market_rules(rules);
            }
            let [first, second] = ["first", "second"].map(|name| {
                let id = SimulationID::new_abstract_id(name);
                let mut nation = Nation::new(id, name.to_string());
                let purse = nation.resources_mut();
                purse.replenish(Resource::Credits, 1000);
                purse.replenish(Resource::Metals, 200);
                purse.replenish(Resource::Oil, 90);
                world.register_nation(nation)
            });
            Self {
                session: GameSession::new(world, 7, first),
                first,
                second,
            }
        }

        fn trade<const N: usize>(
            &mut self,
            traded: [(Resource, i64); N],
        ) -> Result<(), CommandRejection> {
            let lots = lots(traded);
            self.session.submit(GameCommand::Trade { lots })
        }

        fn play_turn(&mut self) {
            self.session.begin_turn().expect("nothing in the way");
            while !matches!(
                self.session.step(StepBudget::default()),
                TurnProgress::Done { .. }
            ) {}
        }

        fn nation(&self, id: NationId) -> &Nation {
            self.session.world().nations().get(id).unwrap()
        }

        fn held(&self) -> [ResourceQuantity; 4] {
            use Resource::{Credits, Metals, Oil, Vehicles};
            let purse = self.nation(self.first).resources();
            [Credits, Metals, Oil, Vehicles].map(|resource| purse.quantity_of(resource))
        }

        fn rate(&self, resource: Resource) -> u16 {
            let prices = self.nation(self.first).prices();
            prices.rate_of(resource).thousandths()
        }
    }

    #[test]
    fn test_each_lot_moves_the_price_of_the_next() {
        let mut market = Trading::new(Some(rules()));
        market
            .trade([(Resource::Metals, 7)])
            .expect("enough credits");
        // 52, 53, 54, 55, 56, 57 and 58
        assert_eq!(market.held(), [1000 - 385, 270, 90, 0]);
        assert_eq!(market.rate(Resource::Metals), 1140);
        assert_eq!(market.rate(Resource::Oil), 1000, "each good has its own");

        market
            .trade([(Resource::Metals, -7)])
            .expect("it holds them");
        // back down the way it came, at the price of selling
        let earned: ResourceQuantity = [1140, 1120, 1100, 1080, 1060, 1040, 1020]
            .map(|rate| Rate(rate).of(28))
            .iter()
            .sum();
        assert_eq!(market.held(), [615 + earned, 200, 90, 0]);
        assert_eq!(market.rate(Resource::Metals), 1000);
    }

    #[test]
    fn test_a_trade_of_several_goods_is_paid_as_a_whole() {
        let mut market = Trading::new(Some(rules()));
        market.trade([(Resource::Metals, 16)]).expect("955 credits");
        assert_eq!(market.held(), [45, 360, 90, 0]);
        market.session.drain_events();
        // the vehicle alone would cost more than there is
        let vehicle = (Resource::Vehicles, 1);
        assert_eq!(
            market.trade([vehicle]),
            Err(CommandRejection::InsufficientResources {
                resource: Resource::Credits,
                missing: 65,
            })
        );
        market
            .trade([vehicle, (Resource::Metals, -3)])
            .expect("what it sells pays for it");
        // 37 for the first, then 36 and 36
        assert_eq!(market.held(), [45 + 109 - 110, 330, 90, 1]);
        let told = market.session.drain_events();
        assert_eq!(
            told,
            [GameEvent::Log {
                nation: Some(market.first),
                message: "Bought 1 vehicle and sold 30 metals: 1 credit paid.".to_string(),
            }]
        );
    }

    #[test]
    fn test_a_trade_is_refused_as_a_whole() {
        let mut market = Trading::new(Some(rules()));
        market.session.drain_events();
        let refused = |refusal: TradeRefusal| Err(CommandRejection::TradeRefused(refusal));
        let (metals, oil, water) = (Resource::Metals, Resource::Oil, Resource::Water);
        assert_eq!(market.trade([]), refused(TradeRefusal::Nothing));
        assert_eq!(market.trade([(metals, 0)]), refused(TradeRefusal::Nothing));
        assert_eq!(
            market.trade([(metals, 1), (water, 1)]),
            refused(TradeRefusal::NotTraded(water))
        );
        assert_eq!(
            market.trade([(metals, -1), (Resource::Credits, 1)]),
            refused(TradeRefusal::NotTraded(Resource::Credits))
        );
        let past_the_most = i64::from(ResourceQuantity::MAX) / 10 + 1;
        for count in [i64::MAX, i64::MIN, past_the_most] {
            assert_eq!(
                market.trade([(metals, count)]),
                refused(TradeRefusal::TooMany(metals)),
                "and at once"
            );
        }
        assert_eq!(
            market.trade([(metals, 1), (oil, 3)]),
            refused(TradeRefusal::NoRoom {
                resource: oil,
                room: 10,
            })
        );
        assert_eq!(
            market.trade([(metals, -21), (oil, 1)]),
            Err(CommandRejection::InsufficientResources {
                resource: metals,
                missing: 10,
            })
        );
        assert_eq!(market.held(), [1000, 200, 90, 0], "untouched");
        assert_eq!(market.rate(metals), 1000);
        assert_eq!(market.session.drain_events(), []);

        let mut without = Trading::new(None);
        assert_eq!(
            without.trade([(metals, 1)]),
            refused(TradeRefusal::NoMarket)
        );
    }

    #[test]
    fn test_a_price_goes_no_further_than_the_scenario_lets_it() {
        let rules = rules();
        let quoted = |count| {
            let quote = rules.quote(&Prices::default(), &lots([(Resource::Metals, count)]));
            quote.unwrap().rates[&Resource::Metals]
        };
        assert_eq!(quoted(100), rules.highest);
        assert_eq!(quoted(300), rules.highest);
        assert_eq!(quoted(-40), rules.lowest);
        assert_eq!(quoted(-300), rules.lowest);
    }

    /// However many they are, a lot is paid for as if each had been traded after the last.
    #[test]
    fn test_a_price_that_goes_no_further_is_that_of_all_the_lots_left() {
        let rules = rules();
        for way in [1, -1] {
            let mut prices = Prices::default();
            let mut paid = 0;
            for count in 1..=300 {
                let one = rules.quote(&prices, &lots([(Resource::Metals, way)]));
                let one = one.unwrap();
                paid += one.cost;
                prices = Prices::at(one.rates);
                let together = rules
                    .quote(&Prices::default(), &lots([(Resource::Metals, way * count)]))
                    .unwrap();
                assert_eq!(together.cost, paid, "{count} lots");
                assert_eq!(Prices::at(together.rates), prices, "{count} lots");
            }
        }

        // as much as a pile holds, and at once
        let most = i64::from(ResourceQuantity::MAX);
        let quote = rules.quote(&Prices::default(), &lots([(Resource::Vehicles, -most)]));
        let quote = quote.unwrap();
        assert_eq!(quote.sold[&Resource::Vehicles], ResourceQuantity::MAX);
        // 40 at 15 credits and less, then 3 credits for each of the others
        let first: i64 = (0..40)
            .map(|lot| i64::from(Rate(1000 - 20 * lot).of(15)))
            .sum();
        assert_eq!(quote.cost, -first - 3 * (most - 40));
    }

    #[test]
    fn test_prices_ease_back_to_exactly_what_they_usually_are() {
        let mut market = Trading::new(Some(rules()));
        market
            .trade([(Resource::Metals, 10), (Resource::Oil, -10)])
            .unwrap();
        let mut seen = vec![(market.rate(Resource::Metals), market.rate(Resource::Oil))];
        for _ in 0..60 {
            market.play_turn();
            seen.push((market.rate(Resource::Metals), market.rate(Resource::Oil)));
        }
        assert_eq!(
            seen[..4],
            [(1200, 800), (1190, 810), (1180, 820), (1171, 829)]
        );
        assert!(seen.is_sorted_by(|before, after| before.0 >= after.0 && before.1 <= after.1));
        assert_eq!(seen[60], (1000, 1000));

        let prices = market.nation(market.first).prices();
        let past: Vec<Rate> = prices.past_of(Resource::Metals).collect();
        assert_eq!(past.len(), TURNS_KEPT - 1);
        let last: Vec<Rate> = seen[31..60]
            .iter()
            .map(|&(metals, _)| Rate(metals))
            .collect();
        assert_eq!(past, last, "what each turn left it at, as it was shown");
    }

    #[test]
    fn test_trades_are_replayed_to_the_same_prices() {
        let mut played = Trading::new(Some(rules()));
        for turn in 0..12 {
            let metals = [3, -4, 2][turn % 3];
            let traded = [(Resource::Metals, metals), (Resource::Oil, -1)];
            played.trade(traded).expect("within its means");
            played.play_turn();
        }
        let mut replayed = Trading::new(Some(rules()));
        for logged in played.session.command_log() {
            while replayed.session.world().turn() < logged.turn {
                replayed.play_turn();
            }
            let command = logged.command.clone();
            replayed.session.submit(command).expect("as it was");
        }
        replayed.play_turn();
        assert_eq!(replayed.held(), played.held());
        let prices = |market: &Trading| market.nation(market.first).prices().clone();
        assert_eq!(prices(&replayed), prices(&played));
    }

    #[test]
    fn test_a_nation_moves_no_price_but_its_own() {
        let mut market = Trading::new(Some(rules()));
        let theirs = market.nation(market.second).prices().clone();
        market.trade([(Resource::Metals, 5)]).unwrap();
        assert_eq!(market.nation(market.second).prices(), &theirs);
        market.play_turn();
        let theirs = market.nation(market.second).prices();
        assert_eq!(theirs.rate_of(Resource::Metals), Rate::USUAL);
    }

    /// Whatever is bought and sold, and whenever, holding the same goods again leaves fewer credits.
    #[test]
    fn test_no_trading_makes_credits_out_of_nothing() {
        let rules = rules();
        let mut draw = 20_261_227u32;
        let mut below = |bound: u32| {
            draw = draw.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (draw >> 16) % bound
        };
        for _ in 0..500 {
            let mut prices = Prices::default();
            let mut spent = 0;
            let mut held = Lots::new();
            let mut deal = |prices: &mut Prices, traded: Lots| {
                let Ok(quote) = rules.quote(prices, &traded) else {
                    return;
                };
                spent += quote.cost;
                for (resource, rate) in quote.rates {
                    prices.0.entry(resource).or_default().now = rate;
                }
            };
            for _ in 0..12 {
                let resource =
                    [Resource::Metals, Resource::Oil, Resource::Vehicles][below(3) as usize];
                let count = i64::from(below(121)) - 60;
                *held.entry(resource).or_default() += count;
                deal(&mut prices, lots([(resource, count)]));
                for _ in 0..below(20) {
                    prices.end_turn(&rules);
                }
            }
            let back = held.iter().map(|(&resource, &count)| (resource, -count));
            deal(&mut prices, back.collect());
            assert!(spent > 0, "{spent} credits spent, for nothing");
        }
    }

    #[test]
    fn test_rules_that_would_make_credits_are_refused() {
        assert_eq!(rules().check(), Ok(()));
        let with = |change: fn(&mut MarketRules)| {
            let mut changed = rules();
            change(&mut changed);
            changed.check().expect_err("refused")
        };
        // 200 thousandths of 48 are 10, and 220 of 45 as well
        assert_eq!(
            with(|rules| {
                let metals = rules.goods.get_mut(&Resource::Metals).unwrap();
                (metals.buy, metals.sell) = (48, 45);
            }),
            "the market sells metals for 10 and buys it back for 10: it has to cost something"
        );
        assert!(with(|rules| rules.goods.clear()).contains("trades nothing"));
        assert!(with(|rules| rules.recovery = 101).contains("`recovery`"));
        assert!(with(|rules| rules.lowest = Rate(0)).contains("`lowest`"));
        assert!(with(|rules| rules.highest = Rate(999)).contains("`highest`"));
        assert!(
            with(|rules| rules.goods.get_mut(&Resource::Oil).unwrap().lot = 0)
                .contains("lots of none")
        );
        let electric = |rules: &mut MarketRules| {
            let good = rules.goods[&Resource::Oil];
            rules.goods.insert(Resource::Electricity, good);
        };
        assert!(with(electric).contains("electricity"));
    }
}
