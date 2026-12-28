//! Wren Flat Motors: used cars on a lot, bought at the booth and sold in the bay.

use crate::{dialog::Row, places::Bay};
use glam::Vec2;

const SELL_SHARE: f32 = 0.6;
const STOLEN_SHARE: f32 = 0.5;
/// Each further car without papers on one day is worth less to him, and after these he takes no more.
const GLUT: [f32; 4] = [1.0, 0.75, 0.5, 0.25];
const WORST: f32 = 0.15;
const LEAST: i64 = 10;
const UNKNOWN: i64 = 400;

pub const SELL_BAY: Bay = Bay::new(228.0, 271.5, 2.4, 3.6, 0.0);
/// Beside the bay, where the driver steps out after a sale.
pub const AFTER_SALE: Vec2 = Vec2::new(224.4, 271.5);
/// The booth's middle; its window looks east.
pub const BOOTH: Vec2 = Vec2::new(199.2, 268.5);
const STAND_Z: f32 = 286.4;
/// Where a vehicle from the catalogue is put down, in white lines, nose to the street.
pub const DELIVERY: Bay = Bay::new(214.0, 272.0, 1.7, 3.4, std::f32::consts::PI);
/// What must be empty for that: room for the longest van behind another, or for one that stands across.
const YARD: Bay = Bay::new(214.0, 272.0, 4.0, 6.2, std::f32::consts::PI);

/// Model, name, list price and paint of the car on each stand, cheapest first.
pub const STANDS: [(&str, &str, i64, u32); 6] = [
    ("mote_hatch", "Mote Hatch", 240, 0x8a3b32),
    ("vireo_coupe", "Vireo Coupé", 560, 0xc9bfa6),
    ("linden_saloon", "Linden Saloon", 640, 0x2f4c6b),
    ("halden_suv", "Halden SUV", 720, 0x5b6b3a),
    ("skarv_gt", "Skarv GT", 980, 0x6b6f74),
    ("tolvan_box", "Tolvan Box Truck", 1150, 0x3e5a5e),
];
/// Model, name and list price of the bikes: from his catalogue, too.
pub const BIKES: [(&str, &str, i64); 4] = [
    ("basalt_roadster", "Basalt 650", 820),
    ("pip_commuter", "Pip 125", 310),
    ("wisp_scooter", "Wisp 110", 180),
    ("drover_chopper", "Grelmoor 1100", 940),
];
/// Cars he buys, but does not keep on a stand: they are ordered from the catalogue on his lot.
pub const CATALOGUE: [(&str, &str, i64); 8] = [
    ("bobbin_city", "Bobbin", 190),
    ("harrow_pickup", "Harrow Pickup", 610),
    ("marlow_cabrio", "Marlow Tideway", 690),
    ("carter_van", "Carter Parcel Van", 760),
    ("tarn_offroad", "Tarn Fellrunner", 790),
    ("brannock_muscle", "Brannock 400", 840),
    ("merrow_sedan", "Merrow Grand", 880),
    ("sirel_sport", "Sirel S2", 1090),
];
/// Bicycles: he deals in nothing that has no engine.
pub const BICYCLES: [(&str, &str, i64); 2] = [("tallow_city", "Tallow Bicycle", 45), ("tallow_sprint", "Tallow Racer", 160)];
/// Vehicles of the army: he takes them, but never has one to sell.
const ARMY: [(&str, &str, i64); 3] =
    [("army_truck", "Bastion Hauler", 1900), ("army_scout", "Bastion Outrider", 2600), ("army_tracked", "Bastion Crawler", 6000)];
/// The paint that a vehicle from the catalogue comes in.
const PAINTS: [u32; 5] = [0x7a2f2b, 0x2f4c6b, 0xb9ad93, 0x46584a, 0x2b2e33];

/// What a used car has been through, as he writes it on the card in its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Used {
    /// 1 new, 0 wrecked.
    pub shape: f32,
    /// What its bent frame adds to the steering: above 0 it pulls to the left. A workshop straightens it.
    pub bent: f32,
    /// Of the list price.
    share: f32,
    pub card: &'static str,
}
/// They change with every car that comes in. In any two that stand side by side one is cheaper and has a reason for it.
const PASTS: [Used; 6] = [
    Used { shape: 1.0, bent: 0.0, share: 1.0, card: "One owner · drives straight" },
    Used { shape: 0.74, bent: 0.11, share: 0.68, card: "Dents · bent frame, pulls to the left" },
    Used { shape: 1.0, bent: 0.0, share: 1.0, card: "New tyres · drives straight" },
    Used { shape: 0.6, bent: 0.0, share: 0.7, card: "Dents, a dead lamp · tired engine" },
    Used { shape: 0.86, bent: 0.0, share: 0.88, card: "Scratches · drives straight" },
    Used { shape: 0.8, bent: -0.13, share: 0.7, card: "Dents · bent frame, pulls to the right" },
];
/// The one on this stand, after so many others were sold from there.
pub fn past(stand: usize, sold: u32) -> Used {
    PASTS[(stand + sold as usize) % PASTS.len()]
}
/// What he asks for it, in steps of ten dollars.
pub fn asks(stand: usize, sold: u32) -> i64 {
    (STANDS[stand].2 as f32 * past(stand, sold).share / 10.0).round() as i64 * 10
}
/// What a trial costs whose car comes back with new dents.
pub fn scratched(stand: usize, before: f32, after: f32) -> i64 {
    let lost = (before - after).clamp(0.0, 1.0);
    if lost < 0.03 { 0 } else { ((STANDS[stand].2 as f32 * lost * 0.6 / 5.0).ceil() as i64 * 5).max(LEAST) }
}
/// So long a trial may take, and so far from the lot it may go.
pub const TRIAL_SECONDS: f32 = 180.0;
pub const TRIAL_FAR: f32 = 330.0;
/// Whether a car is back on his lot.
pub fn on_lot(at: Vec2) -> bool {
    (at.x - 214.0).abs() < 24.0 && (262.0..292.0).contains(&at.y)
}

/// Middle and yaw of a stand.
pub fn stand(i: usize) -> (Vec2, f32) {
    (Vec2::new(204.0 + 6.0 * i as f32, STAND_Z), std::f32::consts::PI)
}

/// A model's name for people.
pub fn name_of(model: &str) -> String {
    if let Some(s) = STANDS.iter().find(|s| s.0 == model) {
        return s.1.into();
    }
    if let Some(b) = BIKES.iter().chain(&CATALOGUE).chain(&ARMY).chain(&BICYCLES).find(|b| b.0 == model) {
        return b.1.into();
    }
    let words = model.split(['_', '-']).filter(|w| !w.is_empty());
    words.map(|w| w[..1].to_uppercase() + &w[1..]).collect::<Vec<_>>().join(" ")
}
pub fn list_price(model: &str) -> i64 {
    let other = BIKES.iter().chain(&CATALOGUE).chain(&ARMY).chain(&BICYCLES).find(|b| b.0 == model).map(|b| b.2);
    other.or(STANDS.iter().find(|s| s.0 == model).map(|s| s.2)).unwrap_or(UNKNOWN)
}

#[derive(Clone, Debug)]
pub struct Offer<'a> {
    pub model: &'a str,
    /// 1 new, 0 wrecked.
    pub shape: f32,
    /// He has papers for it.
    pub owned: bool,
    pub police: bool,
    pub wanted: bool,
    /// Cars without papers he has taken today already.
    pub today: u32,
}

/// What the dealer pays, in steps of five dollars.
pub fn worth(offer: &Offer) -> i64 {
    let papers = if offer.owned { 1.0 } else { STOLEN_SHARE * GLUT[(offer.today as usize).min(GLUT.len() - 1)] };
    let share = SELL_SHARE * offer.shape.clamp(WORST, 1.0) * papers;
    ((list_price(offer.model) as f32 * share / 5.0 + 1e-3).floor() as i64 * 5).max(LEAST)
}

pub fn sale(offer: &Offer) -> Row {
    let refusal = if offer.police {
        Some("Not touching a police car")
    } else if BICYCLES.iter().any(|b| b.0 == offer.model) {
        Some("No bicycles, only what has an engine")
    } else if offer.shape <= 0.0 {
        Some("Scrap, not a sale")
    } else if offer.wanted {
        Some("Not while the police want you")
    } else {
        (!offer.owned && offer.today as usize >= GLUT.len()).then_some("No more without papers today")
    };
    let papers = match (offer.owned, offer.today) {
        (true, _) => "Your car",
        (_, 0) => "No papers · half price",
        _ => "No papers again · less each time today",
    };
    let note = format!("{papers} · condition {:.0}%", offer.shape.clamp(WORST, 1.0) * 100.0);
    Row { payout: true, ..Row::new("sell", format!("Sell the {}", name_of(offer.model)), worth(offer)) }.note(note).refused(refusal)
}

/// The cars for sale. `sold` says which stands are empty, `gone` how many each has had before.
pub fn stock(sold: &[bool; 6], gone: &[u32; 6], wanted: bool) -> Vec<Row> {
    let row = |(i, s): (usize, &(&str, &str, i64, u32))| {
        let refusal = if sold[i] { Some("Sold · more stock soon") } else { wanted.then_some("Not while the police want you") };
        let note = format!("Stand {} · {}", i + 1, past(i, gone[i]).card);
        Row::new(s.0, format!("Used {}", s.1), asks(i, gone[i])).note(note).refused(refusal)
    };
    STANDS.iter().enumerate().map(row).collect()
}

/// What he orders in: cars and bikes that stand on no stand of his. `free` says that nothing stands on [`DELIVERY`].
pub fn catalogue(free: bool, wanted: bool) -> Vec<Row> {
    let why = if wanted { Some("Not while the police want you") } else { (!free).then_some("Drive the last one off the yard first") };
    let row = |&(model, name, price): &(&str, &str, i64)| {
        Row::new(format!("{ORDER}{model}"), format!("Order {name}"), price).note("From the catalogue · stands in the yard").refused(why)
    };
    CATALOGUE.iter().chain(&BIKES).map(row).collect()
}
const ORDER: &str = "order/";
/// The model that a row of the catalogue sells, and its paint.
pub fn ordered(row: &str) -> Option<(&str, u32)> {
    let model = row.strip_prefix(ORDER)?;
    let i = CATALOGUE.iter().chain(&BIKES).position(|c| c.0 == model)?;
    Some((model, PAINTS[i % PAINTS.len()]))
}
/// Whether a vehicle can be put down in the yard, with these standing about.
pub fn yard_free(cars: &[Vec2]) -> bool {
    !cars.iter().any(|p| YARD.holds(*p))
}
/// All that he sells, the cars on the stands first.
pub fn list(sold: &[bool; 6], gone: &[u32; 6], cars: &[Vec2], wanted: bool) -> Vec<Row> {
    let mut rows = stock(sold, gone, wanted);
    rows.extend(catalogue(yard_free(cars), wanted));
    rows
}
