//! What he owns: small businesses, homes, and the tower when the story ended that way. The businesses bring money every day, and he
//! comes to the counter to collect it; now and then somebody else is there first.

use crate::{
    between, chance, craft,
    dialog::Row,
    garage::{self, Garage},
    goods, house,
    money::{self, dollars},
    shops::{Kind, SHOPS, Shop},
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    f32::consts::PI,
};

/// How the story ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum End {
    #[default]
    Open,
    /// The book burnt: nobody owes rent any more, and the bank has gone to lunch.
    Burnt,
    /// The player owns 412 homes, and nobody at the diner looks up.
    Signed,
}
impl End {
    /// Why the story keeps this place shut.
    pub fn shuts(self, kind: Kind) -> Option<&'static str> {
        (self == End::Burnt && kind == Kind::Bank).then_some("Closed for lunch")
    }
    /// Food on the house.
    pub fn treats(self, kind: Kind) -> bool {
        self == End::Burnt && kind == Kind::Diner
    }
    /// Nobody there looks up when he comes in.
    pub fn snubs(self, kind: Kind) -> bool {
        self == End::Signed && kind == Kind::Diner
    }
    /// What the keeper says when he comes to the counter.
    pub fn greeting(self, kind: Kind) -> Option<&'static str> {
        match self {
            End::Burnt if kind == Kind::Diner => Some("Put that away. Nobody pays in here."),
            End::Signed if kind != Kind::Diner => Some("Let me get the door for you."),
            _ => None,
        }
    }
}

/// A shop that is for sale. Everything about the place itself is in [`SHOPS`].
#[derive(Clone, Copy, Debug)]
pub struct Business {
    pub shop: &'static str,
    pub price: i64,
    /// What it brings in a day of the game, which is 48 minutes, after its rent.
    pub takings: i64,
}
const fn business_of(shop: &'static str, price: i64, takings: i64) -> Business {
    Business { shop, price, takings }
}
/// Cheapest first: the first pays for itself in three days, the last in nearly seven.
pub const BUSINESSES: [Business; 9] = [
    business_of("barber", 900, 300),
    business_of("corner-1", 1_500, 460),
    business_of("pizza-1", 2_400, 680),
    business_of("liquor-1", 3_500, 900),
    business_of("volt-1", 5_000, 1_200),
    business_of("outfitter", 7_500, 1_600),
    business_of("burger-1", 11_000, 2_100),
    business_of("armory", 17_000, 2_900),
    business_of("gas-1", 25_000, 3_800),
];
/// A till holds the takings of this many days, then nothing is added.
pub const KEPT_DAYS: i64 = 3;
/// Ten dollars a day from each of the 412 addresses.
pub const RENT: i64 = 4_120;
/// The share of days on which somebody robs a business.
const RAIDS: f32 = 0.13;

pub fn business(shop: &str) -> Option<&'static Business> {
    BUSINESSES.iter().find(|b| b.shop == shop)
}
impl Business {
    /// Without rent a quarter more is left.
    pub fn daily(&self, end: End) -> i64 {
        if end == End::Burnt { self.takings * 5 / 4 } else { self.takings }
    }
    pub fn place(&self) -> &'static Shop {
        SHOPS.iter().find(|s| s.id == self.shop).expect("every business is a shop")
    }
    /// The hour of this day at which somebody comes for the till, on the few days when somebody does.
    pub fn raid_hour(&self, day: u32) -> Option<f32> {
        let seed = self.seed();
        let (from, to) = self.place().kind.hours();
        (chance(seed, day, 21) < RAIDS).then(|| between(seed, day, 22, from + 0.5, to - 0.5))
    }
    /// How much of the waiting money such a robbery takes.
    pub fn raid_share(&self, day: u32) -> f32 {
        between(self.seed(), day, 23, 0.5, 1.0)
    }
    fn seed(&self) -> u32 {
        self.price as u32
    }
}

/// True when there is anything to do at the counter of this shop.
pub fn serves(shop: &Shop) -> bool {
    !goods::sold_at(shop.kind).is_empty()
        || matches!(shop.kind, Kind::Dealer | Kind::TowLot | Kind::Broker | Kind::Clothes)
        || business(shop.id).is_some()
}

/// A place to rest and save. The garage with the same id belongs to it.
#[derive(Clone, Copy, Debug)]
pub struct Home {
    pub id: &'static str,
    pub name: &'static str,
    /// 0: not for sale, the story gives it.
    pub price: i64,
    /// Where he stands before the door.
    pub door: Vec2,
}
pub const TOWER: &str = "sawgrass-tower";
/// Room for cars and nothing else.
pub const HALL: &str = "tidewater-hall";
pub const HOMES: [Home; 10] = [
    Home { id: "room-6", name: "Room 6, Ledger Motor Inn", price: 600, door: Vec2::new(-107.4, -186.0) },
    Home { id: "wren-flat", name: "Wren Flat", price: 4_500, door: Vec2::new(225.82, 14.3) },
    // Houses one walks into: see `house`.
    Home { id: "marsh-cabin", name: "Marsh Cabin", price: 2_200, door: Vec2::new(-580.0, 99.1) },
    Home { id: "gull-cabin", name: "Gull Cabin", price: 3_200, door: Vec2::new(578.0, -29.9) },
    Home { id: "ibis-bungalow", name: "Ibis Bungalow", price: 8_500, door: Vec2::new(458.0, -293.1) },
    Home { id: "heron-house", name: "Heron House", price: 55_000, door: Vec2::new(296.0, -620.9) },
    Home { id: HALL, name: "Tidewater Hall", price: 26_000, door: Vec2::new(284.5, 228.3) },
    Home { id: "alder", name: "Alder Apartments", price: 12_000, door: Vec2::new(344.7, 155.2) },
    Home { id: "alderbank", name: "Alderbank House", price: 38_000, door: Vec2::new(252.6, -288.9) },
    Home { id: TOWER, name: "Sawgrass Tower", price: 0, door: Vec2::new(492.03, 27.6) },
];
/// Where the lift of the tower lets him out on the roof, and where he looks: at the helicopter.
pub const ROOF: (Vec3, f32) = (Vec3::new(486.13, 107.36, 71.15), PI / 2.0);

impl Home {
    /// Before the end of the story the tower is somebody else's, and nobody sells it.
    pub fn there(&self, end: End) -> bool {
        self.price > 0 || end == End::Signed
    }
}

/// All that is his, as it is in the save.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Estate {
    pub homes: BTreeSet<String>,
    /// His businesses, and the money that waits in each.
    pub tills: BTreeMap<String, i64>,
    /// Rent that waits in the lobby of the tower.
    pub rent: i64,
    /// His aircraft, by model. His boats are in the water's part of the save.
    pub aircraft: BTreeSet<String>,
    /// Cars without papers that the dealer has taken today.
    pub fenced: u32,
    /// Meals in the fridge. All his homes share one, as his cars share a boot.
    pub meals: u32,
}

impl Estate {
    /// A loaded one, without what does not exist.
    pub fn tidy(mut self) -> Estate {
        self.homes.retain(|id| HOMES.iter().any(|h| h.id == id && h.price > 0));
        self.tills.retain(|id, _| business(id).is_some());
        self.tills.values_mut().for_each(|t| *t = (*t).clamp(0, money::MOST));
        self.aircraft.retain(|m| craft::AIRCRAFT.iter().any(|a| a.model == m));
        self.rent = self.rent.clamp(0, RENT * KEPT_DAYS);
        self.meals = self.meals.min(house::MEALS);
        self
    }
    pub fn has(&self, home: &Home, end: End) -> bool {
        if home.price == 0 { end == End::Signed } else { self.homes.contains(home.id) }
    }
    /// How many meals the fridge has room for; none has who has no fridge.
    pub fn larder(&self, end: End) -> Option<u32> {
        HOMES.iter().any(|h| h.id != HALL && self.has(h, end)).then(|| house::MEALS.saturating_sub(self.meals))
    }
    /// Whether this garage opens for him.
    pub fn opens(&self, g: &Garage) -> bool {
        !g.with_home || self.homes.contains(g.id)
    }

    /// A new day: every till fills up. Returns all that waits for him now.
    pub fn morning(&mut self, end: End) -> i64 {
        self.fenced = 0;
        for (shop, waiting) in &mut self.tills {
            let daily = business(shop).map_or(0, |b| b.daily(end));
            // Money from better days stays.
            *waiting = (*waiting + daily).min(daily * KEPT_DAYS).max(*waiting);
        }
        if end == End::Signed {
            self.rent = (self.rent + RENT).min(RENT * KEPT_DAYS);
        }
        self.tills.values().sum::<i64>() + self.rent
    }
    /// Robbers were at the till. Returns what they have.
    pub fn robbed(&mut self, b: &Business, day: u32) -> i64 {
        let Some(waiting) = self.tills.get_mut(b.shop) else { return 0 };
        let gone = (*waiting as f32 * b.raid_share(day)).round() as i64;
        *waiting -= gone;
        gone
    }

    /// What the hint at the counter of this shop adds to its name: that it is for sale, or that money waits there.
    pub fn hint(&self, shop: &str) -> String {
        match (business(shop), self.tills.get(shop)) {
            (Some(b), None) => format!(" · business for sale, {}", dollars(b.price)),
            (Some(_), Some(&waiting)) if waiting > 0 => format!(" · {} waiting", dollars(waiting)),
            _ => String::new(),
        }
    }
    /// The list of a counter with what the business itself has to offer: its money, or the whole of it.
    pub fn with_business(&self, shop: &str, end: End, mut rows: Vec<Row>) -> Vec<Row> {
        let Some(b) = business(shop) else { return rows };
        let daily = dollars(b.daily(end));
        match self.tills.get(shop) {
            Some(&waiting) => {
                let empty = (waiting == 0).then_some("Nothing yet · come back tomorrow");
                let row = Row { payout: true, easy: true, ..Row::new("takings", "Collect the takings", waiting) };
                rows.insert(0, row.note(format!("Yours · {daily} a day, for {KEPT_DAYS} days at most")).refused(empty));
            }
            None => rows.push(Row::new("business", "Buy the business", b.price).note(format!("Brings {daily} a day · collect it here"))),
        }
        rows
    }
    pub fn home_rows(&self, home: &Home, end: End) -> Vec<Row> {
        if !self.has(home, end) {
            let cars = match garage::find(home.id).map_or(0, |g| g.bays) {
                0 => String::new(),
                1 => " and a garage for one car".into(),
                n => format!(" and a garage for {n} cars"),
            };
            let note = match home.id {
                HALL => format!("Nothing but{}", cars.trim_start_matches(" and")),
                id if house::find(id).is_some() => {
                    let up = if id == house::ALDER { "Fifth floor, a view. " } else { "" };
                    format!("{up}A bed, a kitchen, a cabinet for weapons{}", if cars.is_empty() { " and a shower" } else { &cars })
                }
                _ => format!("A bed, a save{cars}"),
            };
            return vec![Row::new("buy", "Buy it", home.price).note(note)];
        }
        let mut rows = vec![Row::new("rest", "Rest and save", 0).note("Full health, then choose a slot").easy()];
        rows.push(Row::new("sleep", "Sleep until morning", 0).note("Full health, and a new day").easy());
        rows.push(Row::new("wardrobe", "Wardrobe", 0).note("Your clothes, before the mirror").easy());
        let empty = (self.meals == 0).then_some("Empty · a market has groceries");
        rows.push(
            Row::new("eat", "Eat from the fridge", 0).note(format!("{} of {} meals", self.meals, house::MEALS)).easy().refused(empty),
        );
        rows.push(Row::new("coffee", "A cup of coffee", 0).note(format!("+{} health", house::CUP)).easy());
        rows.push(Row::new("guns", "Weapons cabinet", 0).note("The same in all your homes").easy());
        if home.id == TOWER {
            let empty = (self.rent == 0).then_some("Nothing yet · come back tomorrow");
            let rent = Row { payout: true, easy: true, ..Row::new("rent", "Collect the rent", self.rent) };
            rows.insert(0, rent.note(format!("412 addresses · {} a day", dollars(RENT))).refused(empty));
            rows.push(Row::new("up", "Lift to the roof", 0).note("Your helicopter stands there").easy());
        }
        rows
    }
}
