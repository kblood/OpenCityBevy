//! What the shops sell.

use crate::{dialog::Row, shops::Kind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    Health(f32),
    Vest,
    /// A weapon, with this many rounds in all.
    Weapon(&'static str, u32),
    /// Rounds for the gun in his hands.
    Rounds(&'static str, u32),
    /// A new look: the seed the figure is dressed from.
    Look(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Goods {
    pub id: &'static str,
    pub name: &'static str,
    pub price: i64,
    pub gives: Gives,
}
const fn goods(id: &'static str, name: &'static str, price: i64, gives: Gives) -> Goods {
    Goods { id, name, price, gives }
}
const fn food(id: &'static str, name: &'static str, price: i64, health: f32) -> Goods {
    goods(id, name, price, Gives::Health(health))
}

/// The combat crate counts a full vest as this much armour.
pub const FULL_VEST: f32 = 40.0;

const FIRST_AID: Goods = food("first_aid", "First aid kit", 25, 50.0);
const MARKET: &[Goods] = &[
    FIRST_AID,
    goods("vest", "Stab vest", 60, Gives::Vest),
    food("snack_bar", "Snack bar", 2, 4.0),
    food("sandwich", "Sandwich", 5, 14.0),
    food("bread_loaf", "Bread", 3, 12.0),
    food("apple", "Apple", 1, 6.0),
];
const CORNER: &[Goods] = &[
    food("snack_bar", "Snack bar", 2, 4.0),
    food("crisps", "Crisps", 2, 3.0),
    food("hot_dog", "Hot dog", 4, 12.0),
    food("sandwich", "Sandwich", 5, 14.0),
    food("tin_beans", "Tin of beans", 2, 10.0),
    food("bandage", "Bandage", 4, 15.0),
];
const PHARMACY: &[Goods] = &[
    food("bandage", "Bandage", 4, 15.0),
    food("painkillers", "Painkillers", 9, 10.0),
    food("antiseptic", "Antiseptic", 6, 8.0),
    food("first_aid", "First aid kit", 24, 45.0),
];
const BURGERS: &[Goods] = &[
    food("burger", "Burger", 7, 20.0),
    food("fries", "Fries", 3, 8.0),
    food("nuggets", "Nuggets", 5, 14.0),
    food("salad", "Salad", 7, 16.0),
];
const DINER: &[Goods] = &[
    food("breakfast_plate", "Breakfast plate", 10, 34.0),
    food("pancakes", "Pancakes", 8, 24.0),
    food("pastry", "Pastry", 3, 8.0),
    food("salad", "Salad", 7, 16.0),
];
const PIZZA: &[Goods] = &[food("pizza_slice", "Pizza slice", 4, 14.0), food("pizza_pie", "Whole pizza", 14, 45.0)];
const GUNS: &[Goods] = &[
    goods("pistol", "Kestrel Service", 95, Gives::Weapon("pistol", 45)),
    goods("shotgun", "Brant Pump", 260, Gives::Weapon("shotgun", 18)),
    goods("smg", "Harrier SMG", 320, Gives::Weapon("smg", 90)),
    goods("rifle", "Corvid AR", 420, Gives::Weapon("rifle", 90)),
    goods("pistol-rounds", "15 pistol rounds", 15, Gives::Rounds("pistol", 15)),
    goods("shotgun-rounds", "6 shells", 18, Gives::Rounds("shotgun", 6)),
    goods("smg-rounds", "30 SMG rounds", 22, Gives::Rounds("smg", 30)),
    goods("rifle-rounds", "30 rifle rounds", 30, Gives::Rounds("rifle", 30)),
    goods("vest", "Ballistic vest", 60, Gives::Vest),
];
const PAWN: &[Goods] =
    &[goods("bat", "Ash Bat", 25, Gives::Weapon("bat", 0)), goods("knife", "Shear Field Knife", 60, Gives::Weapon("knife", 0))];
/// The names say nothing about colours: the figure decides what a seed looks like.
const CLOTHES: &[Goods] = &[
    goods("look-1", "Quayside set", 40, Gives::Look(1_101)),
    goods("look-2", "Night shift set", 40, Gives::Look(2_202)),
    goods("look-3", "Sunday set", 40, Gives::Look(3_303)),
    goods("look-4", "Market day set", 40, Gives::Look(4_404)),
    goods("look-5", "Hill walk set", 40, Gives::Look(5_505)),
    goods("look-6", "Old town set", 40, Gives::Look(6_606)),
];

pub fn sold_at(kind: Kind) -> &'static [Goods] {
    match kind {
        Kind::Market => MARKET,
        Kind::Corner | Kind::Fuel | Kind::Liquor => CORNER,
        Kind::Pharmacy => PHARMACY,
        Kind::Burgers => BURGERS,
        Kind::Diner => DINER,
        Kind::Pizza => PIZZA,
        Kind::Guns => GUNS,
        Kind::Pawn => PAWN,
        Kind::Clothes => CLOTHES,
        Kind::Barber | Kind::Bank | Kind::Electronics | Kind::Dealer | Kind::TowLot | Kind::Broker => &[],
    }
}

/// What matters about the customer.
#[derive(Clone, Debug, Default)]
pub struct Buyer {
    pub health: f32,
    pub full: f32,
    pub armour: f32,
    /// The weapon in his hands.
    pub holds: String,
    /// The rounds he has for it, without those that are loaded.
    pub rounds: u32,
    pub look: u32,
}

/// The most rounds he can carry for a gun beside the loaded ones. The combat crate throws away what is more.
pub fn most_rounds(gun: &str) -> u32 {
    match gun {
        "pistol" => 75,
        "shotgun" => 30,
        "smg" | "rifle" => 150,
        _ => 0,
    }
}

pub fn refusal(gives: Gives, buyer: &Buyer) -> Option<&'static str> {
    match gives {
        Gives::Health(_) if buyer.health >= buyer.full - 0.5 => Some("Health is full"),
        Gives::Vest if buyer.armour >= FULL_VEST - 0.5 => Some("Armour is full"),
        Gives::Rounds(gun, _) if buyer.holds != gun => Some("Hold the gun it is for"),
        // Only what he holds is known here.
        Gives::Weapon(it, 0) if buyer.holds == it => Some("You have one"),
        Gives::Weapon(it, n) | Gives::Rounds(it, n) if buyer.holds == it && buyer.rounds + n > most_rounds(it) => {
            Some("You cannot carry that many rounds")
        }
        Gives::Look(seed) if buyer.look == seed => Some("You are wearing it"),
        _ => None,
    }
}

/// `free` when it is on the house.
pub fn rows(kind: Kind, buyer: &Buyer, free: bool) -> Vec<Row> {
    let note = |gives| match gives {
        Gives::Health(h) => format!("+{h} health"),
        Gives::Vest => "Full armour".into(),
        Gives::Weapon(_, n) if n > 0 => format!("With {n} rounds"),
        _ => String::new(),
    };
    let row = |g: &Goods| {
        let (price, house) = if free { (0, "On the house · ") } else { (g.price, "") };
        Row::new(g.id, g.name, price).note(format!("{house}{}", note(g.gives))).refused(refusal(g.gives, buyer))
    };
    sold_at(kind).iter().map(row).collect()
}
