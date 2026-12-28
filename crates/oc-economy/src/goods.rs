//! What the shops sell.

use crate::{dialog::Row, shops::Kind};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives {
    /// Eaten where it is bought.
    Health(f32),
    /// Goes into the pocket, for later.
    Packed(f32),
    /// So many meals for the fridge at home.
    Groceries(u32),
    Vest,
    /// Twice a vest.
    Plates,
    /// A part for the gun that [`Fits`] names.
    Silencer,
    Magazine,
    Sight,
    Lamp,
    /// So many of something to throw.
    Thrown(&'static str, u32),
    /// A weapon, with this many rounds in all.
    Weapon(&'static str, u32),
    /// Rounds for the gun in his hands.
    Rounds(&'static str, u32),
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

const fn packed(id: &'static str, name: &'static str, price: i64, health: f32) -> Goods {
    goods(id, name, price, Gives::Packed(health))
}

/// The combat crate counts a full vest as this much armour.
pub const FULL_VEST: f32 = 40.0;
/// And plates as this much.
pub const FULL_PLATES: f32 = 80.0;

const FIRST_AID: Goods = packed("first_aid", "First aid kit", 25, 50.0);
const WATER: Goods = packed("water_bottle", "Bottle of water", 2, 5.0);
const MARKET: &[Goods] = &[
    FIRST_AID,
    goods("vest", "Stab vest", 60, Gives::Vest),
    packed("snack_bar", "Snack bar", 2, 4.0),
    packed("sandwich", "Sandwich", 5, 14.0),
    packed("bread_loaf", "Bread", 3, 12.0),
    packed("apple", "Apple", 1, 6.0),
    packed("tin_beans", "Tin of beans", 2, 10.0),
    WATER,
    goods("groceries", "Groceries for the fridge", 24, Gives::Groceries(6)),
];
const CORNER: &[Goods] = &[
    packed("snack_bar", "Snack bar", 2, 4.0),
    packed("crisps", "Crisps", 2, 3.0),
    food("hot_dog", "Hot dog", 4, 12.0),
    packed("sandwich", "Sandwich", 5, 14.0),
    packed("tin_beans", "Tin of beans", 2, 10.0),
    WATER,
    packed("bandage", "Bandage", 4, 15.0),
];
const PHARMACY: &[Goods] = &[
    packed("bandage", "Bandage", 4, 15.0),
    packed("painkillers", "Painkillers", 9, 10.0),
    packed("antiseptic", "Antiseptic", 6, 8.0),
    packed("first_aid", "First aid kit", 24, 45.0),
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
    packed("pastry", "Pastry", 3, 8.0),
    food("salad", "Salad", 7, 16.0),
];
const PIZZA: &[Goods] = &[food("pizza_slice", "Pizza slice", 4, 14.0), food("pizza_pie", "Whole pizza", 14, 45.0)];
const KIOSK: &[Goods] =
    &[food("lemonade", "Lemonade", 3, 6.0), WATER, food("ice_cream", "Ice cream", 4, 10.0), packed("crisps", "Crisps", 2, 3.0)];
const GRILL: &[Goods] = &[
    food("skewer", "Grilled skewer", 6, 18.0),
    food("fish_roll", "Fish roll", 7, 20.0),
    food("corn_cob", "Corn cob", 3, 9.0),
    food("lemonade", "Lemonade", 3, 6.0),
];
const BAKERY: &[Goods] =
    &[packed("bread_loaf", "Bread", 3, 12.0), packed("pastry", "Warm pastry", 3, 8.0), food("coffee", "Coffee", 2, 5.0)];
const GREENS: &[Goods] =
    &[packed("apple", "Apple", 1, 6.0), packed("berries", "Punnet of berries", 4, 11.0), packed("bread_loaf", "Bread", 3, 12.0)];
const BAR: &[Goods] =
    &[food("ginger_beer", "Ginger beer", 4, 7.0), food("fruit_punch", "Fruit punch", 6, 10.0), food("nuts", "Bowl of nuts", 3, 6.0)];
const GUNS: &[Goods] = &[
    goods("pistol", "Kestrel Service", 95, Gives::Weapon("pistol", 45)),
    goods("shotgun", "Brant Pump", 260, Gives::Weapon("shotgun", 18)),
    goods("smg", "Harrier SMG", 320, Gives::Weapon("smg", 90)),
    goods("rifle", "Corvid AR", 420, Gives::Weapon("rifle", 90)),
    goods("revolver", "Vesper Six", 140, Gives::Weapon("revolver", 24)),
    goods("sawnoff", "Cutdown Twin", 190, Gives::Weapon("sawnoff", 12)),
    goods("taser", "Jolt Stunner", 120, Gives::Weapon("taser", 8)),
    goods("flaregun", "Beacon Flare Gun", 110, Gives::Weapon("flaregun", 5)),
    goods("marksman", "Heron Longsight", 1_150, Gives::Weapon("marksman", 20)),
    goods("launcher", "Moth Launcher", 4_800, Gives::Weapon("launcher", 2)),
    goods("grenade", "Pip Grenade", 75, Gives::Thrown("grenade", 1)),
    goods("smoke", "Smoke Can", 40, Gives::Thrown("smoke", 1)),
    goods("flare", "Road Flares", 24, Gives::Thrown("flare", 2)),
    goods("silencer", "Silencer", 240, Gives::Silencer),
    goods("magazine", "Larger magazine", 160, Gives::Magazine),
    goods("sight", "Red dot sight", 130, Gives::Sight),
    goods("lamp", "Gun lamp", 40, Gives::Lamp),
    goods("pistol-rounds", "15 pistol rounds", 15, Gives::Rounds("pistol", 15)),
    goods("shotgun-rounds", "6 shells", 18, Gives::Rounds("shotgun", 6)),
    goods("smg-rounds", "30 SMG rounds", 22, Gives::Rounds("smg", 30)),
    goods("rifle-rounds", "30 rifle rounds", 30, Gives::Rounds("rifle", 30)),
    goods("revolver-rounds", "12 revolver rounds", 20, Gives::Rounds("revolver", 12)),
    goods("sawnoff-rounds", "6 shells", 18, Gives::Rounds("sawnoff", 6)),
    goods("taser-rounds", "4 dart pairs", 16, Gives::Rounds("taser", 4)),
    goods("flaregun-rounds", "3 signal flares", 24, Gives::Rounds("flaregun", 3)),
    goods("marksman-rounds", "10 long rounds", 60, Gives::Rounds("marksman", 10)),
    goods("launcher-rounds", "Launcher shell", 350, Gives::Rounds("launcher", 1)),
    goods("vest", "Ballistic vest", 60, Gives::Vest),
    goods("plates", "Plate carrier", 220, Gives::Plates),
];
const PAWN: &[Goods] = &[
    goods("bat", "Ash Bat", 25, Gives::Weapon("bat", 0)),
    goods("knife", "Shear Field Knife", 60, Gives::Weapon("knife", 0)),
    goods("hammer", "Claw Hammer", 15, Gives::Weapon("hammer", 0)),
    goods("crowbar", "Wrecking Bar", 20, Gives::Weapon("crowbar", 0)),
    goods("golf", "Nine Iron", 35, Gives::Weapon("golf", 0)),
    goods("firebottle", "Fire Bottle", 20, Gives::Thrown("firebottle", 1)),
];
/// The one row of the clothes shop and the barber that opens the wardrobe's page: clothes and hair are chosen before a mirror.
pub const FITTING: &str = "fitting";
pub fn fitting(kind: Kind) -> Option<Row> {
    let (label, note) = match kind {
        Kind::Clothes => ("Try on clothes", "Everything here, in all its colours"),
        Kind::Barber => ("Hair, beard and tattoos", "A chair before the mirror"),
        _ => return None,
    };
    Some(Row::new(FITTING, label, 0).note(note).easy())
}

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
        Kind::Kiosk => KIOSK,
        Kind::Grill => GRILL,
        Kind::Bakery => BAKERY,
        Kind::Greens => GREENS,
        Kind::Bar => BAR,
        Kind::Clothes | Kind::Barber | Kind::Bank | Kind::Electronics | Kind::Jeweller | Kind::Dealer | Kind::TowLot | Kind::Broker => &[],
    }
}

/// Something that goes into a pocket, wherever it is sold.
pub fn packed_by(id: &str) -> Option<&'static Goods> {
    let all = [MARKET, CORNER, PHARMACY, DINER, KIOSK, BAKERY, GREENS];
    all.into_iter().flatten().find(|g| g.id == id && matches!(g.gives, Gives::Packed(_)))
}
/// For wounds, and not to eat.
pub fn is_medicine(id: &str) -> bool {
    ["bandage", "painkillers", "antiseptic", "first_aid"].contains(&id)
}

/// What the guns a customer carries have room for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fits {
    /// The gun that the next one would go on.
    pub silencer: Option<&'static str>,
    pub magazine: Option<&'static str>,
    pub sight: Option<&'static str>,
    pub lamp: Option<&'static str>,
    /// Every weapon he carries, by id, and how many more of it or rounds for it he can carry.
    pub room: [Option<(&'static str, u32)>; 24],
}

/// What the boot of his cars has room for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Room {
    pub weapons: usize,
    pub vests: usize,
    /// Rounds by weapon, and how many more of what is thrown go to those that lie there.
    pub rounds: Vec<(&'static str, u32)>,
    pub thrown: Vec<(&'static str, u32)>,
}
impl Room {
    /// Why this cannot go into the boot.
    pub fn refusal(&self, gives: Gives) -> Option<&'static str> {
        let fits = |list: &[(&'static str, u32)], id: &str, n: u32| list.iter().any(|(i, room)| *i == id && *room >= n);
        let full = Some("The boot is full");
        match gives {
            Gives::Weapon(..) if self.weapons == 0 => full,
            Gives::Thrown(id, n) if self.weapons == 0 && !fits(&self.thrown, id, n) => full,
            Gives::Rounds(id, n) if !fits(&self.rounds, id, n) => Some("No room for more of these in the boot"),
            Gives::Vest | Gives::Plates if self.vests == 0 => Some("No room for more vests in the boot"),
            Gives::Silencer | Gives::Magazine | Gives::Sight | Gives::Lamp => Some("This goes on the gun you carry"),
            _ => None,
        }
    }
}

/// The row of the gun shop that says where the goods go.
pub const TO_CAR: &str = "to-car";
/// The gun shop's list while things go into the boot: all rounds, as no gun need be in the hand for them.
pub fn rows_to_car(room: &Room, free: bool) -> Vec<Row> {
    let row = |g: &Goods| Row::new(g.id, g.name, if free { 0 } else { g.price }).note("Goes into the boot").refused(room.refusal(g.gives));
    std::iter::once(where_to(true)).chain(GUNS.iter().map(row)).collect()
}
pub fn where_to(car: bool) -> Row {
    let (label, note) = if car {
        ("Goes into: the car", "Your car stands near. Choose this to carry it yourself")
    } else {
        ("Goes to: you", "Your car stands near. Choose this to have it put in the boot")
    };
    Row::new(TO_CAR, label, 0).note(note).easy()
}

/// What matters about the customer.
#[derive(Clone, Debug, Default)]
pub struct Buyer {
    pub health: f32,
    pub full: f32,
    pub armour: f32,
    /// The weapon in his hands.
    pub holds: String,
    pub fits: Fits,
    /// How many meals the fridge at home has room for, if there is one.
    pub larder: Option<u32>,
    /// Nothing more goes into the pockets.
    pub laden: bool,
    /// Somebody eats with them.
    pub company: bool,
}

pub fn refusal(gives: Gives, buyer: &Buyer) -> Option<&'static str> {
    // The combat crate throws away what is more than there is room for: nobody pays for that.
    let lost = |id, n: u32| buyer.fits.room.iter().flatten().any(|(it, room)| *it == id && *room < n.max(1));
    match gives {
        Gives::Health(_) if buyer.health >= buyer.full - 0.5 && !buyer.company => Some("Health is full"),
        Gives::Packed(_) if buyer.laden => Some("Your pockets are full"),
        Gives::Groceries(_) if buyer.larder.is_none() => Some("You have no fridge at home"),
        Gives::Groceries(n) if buyer.larder.is_some_and(|room| room < n) => Some("Your fridge is full"),
        Gives::Vest if buyer.armour >= FULL_VEST - 0.5 => Some("Armour is full"),
        Gives::Plates if buyer.armour >= FULL_PLATES - 0.5 => Some("Armour is full"),
        Gives::Silencer if buyer.fits.silencer.is_none() => Some("You carry no gun that takes one"),
        Gives::Magazine if buyer.fits.magazine.is_none() => Some("You carry no gun that takes one"),
        Gives::Sight if buyer.fits.sight.is_none() => Some("You carry no gun that takes one"),
        Gives::Lamp if buyer.fits.lamp.is_none() => Some("You carry no gun that takes one"),
        Gives::Rounds(gun, _) if buyer.holds != gun => Some("Hold the gun it is for"),
        Gives::Weapon(id, 0) if lost(id, 0) => Some("You have one"),
        Gives::Thrown(id, n) | Gives::Weapon(id, n) | Gives::Rounds(id, n) if lost(id, n) => Some("You cannot carry that many"),
        _ => None,
    }
}

/// `free` when it is on the house.
pub fn rows(kind: Kind, buyer: &Buyer, free: bool) -> Vec<Row> {
    let note = |gives| match gives {
        Gives::Health(h) => format!("+{h} health"),
        Gives::Packed(h) => format!("+{h} health. Goes into your pocket"),
        Gives::Groceries(n) => format!("{n} meals at home, +{} health each", crate::house::MEAL),
        Gives::Vest => format!("Armour up to {FULL_VEST}"),
        Gives::Plates => format!("Armour up to {FULL_PLATES}"),
        Gives::Silencer => format!("Goes on the {}", buyer.fits.silencer.unwrap_or_default()),
        Gives::Magazine => format!("Goes in the {}", buyer.fits.magazine.unwrap_or_default()),
        Gives::Sight => format!("Steadier aim. Goes on the {}", buyer.fits.sight.unwrap_or_default()),
        Gives::Lamp => format!("Goes on the {}", buyer.fits.lamp.unwrap_or_default()),
        Gives::Weapon(_, n) if n > 0 => format!("With {n} rounds"),
        _ => String::new(),
    };
    let row = |g: &Goods| {
        let (price, house) = if free { (0, "On the house · ") } else { (g.price, "") };
        Row::new(g.id, g.name, price).note(format!("{house}{}", note(g.gives))).refused(refusal(g.gives, buyer))
    };
    // With a gun in hand the shelf shows its rounds, and not those of all the others.
    let ours = |g: &&Goods| matches!(g.gives, Gives::Rounds(gun, _) if gun == buyer.holds);
    let other = |g: &&Goods| matches!(g.gives, Gives::Rounds(..)) && !ours(g);
    let some = sold_at(kind).iter().any(|g| ours(&g));
    let shelf = sold_at(kind).iter().filter(|g| !(some && other(g))).map(row);
    fitting(kind).into_iter().chain(shelf).collect()
}
