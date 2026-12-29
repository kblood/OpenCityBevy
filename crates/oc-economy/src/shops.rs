//! The shops of the city: where the counter is, who stands behind it and when.

use crate::places::facing;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Market,
    Corner,
    Fuel,
    Liquor,
    Pharmacy,
    Burgers,
    Diner,
    Pizza,
    Guns,
    Pawn,
    Clothes,
    Barber,
    Bank,
    Electronics,
    Jeweller,
    Dealer,
    TowLot,
    /// Boats and aircraft.
    Broker,
    // Stalls under the open sky. They serve only while `wants::Stalls` has them.
    /// Drinks and ices.
    Kiosk,
    /// Hot food in the hand.
    Grill,
    Bakery,
    Greens,
    /// A bar without walls.
    Bar,
}

/// What a robber finds.
#[derive(Clone, Copy, Debug)]
pub struct Till {
    /// Seconds until the bag is full.
    pub fill: f32,
    pub payout: (f32, f32),
    /// Seconds until the keeper has got over it.
    pub cooldown: f32,
    /// Seconds until the till is as full again as it was; it fills evenly.
    pub refill: f32,
}

impl Kind {
    /// From and to, in hours. 24 is midnight; from later than to runs over midnight; the same twice is always open.
    pub fn hours(self) -> (f32, f32) {
        match self {
            Kind::Corner | Kind::Fuel | Kind::TowLot => (0.0, 24.0),
            Kind::Market => (7.0, 23.0),
            Kind::Liquor => (10.0, 23.0),
            Kind::Pharmacy => (8.0, 21.0),
            Kind::Burgers => (6.0, 24.0),
            Kind::Diner => (6.0, 23.0),
            Kind::Pizza => (11.0, 24.0),
            Kind::Guns => (9.0, 21.0),
            Kind::Pawn | Kind::Barber | Kind::Dealer | Kind::Jeweller => (9.0, 19.0),
            Kind::Clothes | Kind::Electronics => (10.0, 20.0),
            Kind::Bank => (9.0, 17.0),
            Kind::Broker => (8.0, 20.0),
            Kind::Kiosk | Kind::Grill => (10.0, 23.0),
            Kind::Bakery => (5.0, 15.0),
            Kind::Greens => (8.0, 15.0),
            Kind::Bar => (20.0, 4.0),
        }
    }
    /// Under the open sky: weather and weekday decide with the hour, and one sees from afar who stands there.
    pub fn is_stall(self) -> bool {
        matches!(self, Kind::Kiosk | Kind::Grill | Kind::Bakery | Kind::Greens | Kind::Bar)
    }
    pub fn till(self) -> Till {
        let (fill, payout, cooldown, refill) = match self {
            Kind::Bank => (8.0, (180.0, 700.0), 140.0, 3000.0),
            Kind::Guns => (5.0, (220.0, 600.0), 180.0, 2400.0),
            // The till is the least of it: the goods are in the case and in the safe.
            Kind::Jeweller => (5.0, (60.0, 120.0), 180.0, 3000.0),
            Kind::Burgers | Kind::Diner | Kind::Pizza => (5.0, (90.0, 320.0), 65.0, 1500.0),
            _ if self.is_stall() => (4.0, (15.0, 70.0), 65.0, 1500.0),
            _ => (5.0, (55.0, 190.0), 65.0, 1500.0),
        };
        Till { fill, payout, cooldown, refill }
    }
}

pub fn is_open(hour: f32, (from, to): (f32, f32)) -> bool {
    if from == to {
        return true;
    }
    if from < to { hour >= from && hour < to } else { hour >= from || hour < to }
}

/// "07:00".
pub fn clock(hour: f32) -> String {
    let minutes = (hour.rem_euclid(24.0) * 60.0) as u32;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[derive(Clone, Copy, Debug)]
pub struct Shop {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    /// Where the customer stands.
    pub counter: Vec2,
    /// Where the keeper stands.
    pub keeper: Vec2,
}
impl Shop {
    /// The keeper looks at the customer.
    pub fn keeper_yaw(&self) -> f32 {
        facing(self.keeper, self.counter)
    }
    /// How high the top of its counter is over the floor.
    pub fn counter_height(&self) -> f32 {
        // The city built that of Latch & Lead low.
        if self.id == "armory" { 0.57 } else { 1.14 }
    }
    pub fn open(&self, hour: f32) -> bool {
        is_open(hour, self.kind.hours())
    }
}
const fn shop(id: &'static str, name: &'static str, kind: Kind, counter: [f32; 2], keeper: [f32; 2]) -> Shop {
    Shop { id, name, kind, counter: Vec2::from_array(counter), keeper: Vec2::from_array(keeper) }
}

/// How near the counter one must stand.
pub const REACH: f32 = 1.8;

/// Counters from the city export's anchors (seed 1704). The dealer's and the broker's booths and the tow hut are ours: see `buildings`.
#[rustfmt::skip]
pub const SHOPS: [Shop; 57] = [
    shop("market", "Wren Corner Market", Kind::Market, [72.97, 103.341], [72.97, 105.1]),
    shop("armory", "Latch & Lead", Kind::Guns, [102.97, 104.221], [102.97, 106.1]),
    shop("outfitter", "Thread & Tack", Kind::Clothes, [60.92, 104.341], [62.2, 105.6]),
    shop("barber", "Barber", Kind::Barber, [88.97, 103.891], [87.7, 103.4]),
    shop("bank-1", "Quay Credit Bank", Kind::Bank, [89.97, 153.616], [89.97, 155.45]),
    shop("burger-1", "Gullet Burger", Kind::Burgers, [111.97, 153.616], [111.97, 155.45]),
    shop("diner-1", "Marrow Diner", Kind::Diner, [100.97, 153.616], [100.97, 155.45]),
    shop("liquor-1", "Cask & Crown Liquor", Kind::Liquor, [78.97, 153.616], [78.97, 155.45]),
    shop("pawn-1", "Three Rings Pawn", Kind::Pawn, [67.97, 153.616], [67.97, 155.45]),
    shop("pizza-1", "Slice Cellar", Kind::Pizza, [45.97, 153.616], [45.97, 155.45]),
    shop("volt-1", "Volt & Wire", Kind::Electronics, [56.97, 153.616], [56.97, 155.45]),
    shop("corner-1", "Kettle Corner Shop", Kind::Corner, [-489.133, -555.705], [-489.133, -553.9]),
    shop("gas-1", "Brindle Fuel", Kind::Fuel, [-92.591, -113.283], [-92.591, -111.48]),
    shop("grocer-1", "Fennel Grocer", Kind::Market, [-339.661, -537.005], [-338.6, -535.2]),
    shop("pharmacy-1", "Lantern Pharmacy", Kind::Pharmacy, [-214.511, -543.505], [-214.511, -540.4]),
    shop("dealer", "Wren Flat Motors", Kind::Dealer, [201.7, 268.5], [199.0, 268.5]),
    shop("tow-lot", "City Tow Lot", Kind::TowLot, [258.5, 143.8], [258.5, 146.2]),
    shop("broker", "Fair Winds Brokerage", Kind::Broker, [586.9, 62.0], [584.2, 62.0]),
    // The stalls of `oc-citylife`, whose tests hold their places against these.
    shop("stall-beach", "Sandbar Kiosk", Kind::Kiosk, [617.9, -203.0], [616.0, -203.0]),
    shop("stall-grill", "Smoke & Salt", Kind::Grill, [608.1, 148.0], [610.0, 148.0]),
    shop("stall-ices", "Quay Ices", Kind::Kiosk, [608.1, 172.0], [610.0, 172.0]),
    shop("stall-bakery", "Early Crust", Kind::Bakery, [40.0, 71.9], [40.0, 70.0]),
    shop("stall-greens", "Saturday Greens", Kind::Greens, [80.0, 45.9], [80.0, 44.0]),
    shop("stall-market", "Market Griddle", Kind::Grill, [90.0, 45.9], [90.0, 44.0]),
    shop("stall-fair", "Sugar Reel", Kind::Kiosk, [566.0, -111.1], [566.0, -113.0]),
    shop("stall-club", "The Tin Gull", Kind::Bar, [566.1, -31.0], [568.0, -31.0]),
    // The same buildings on the other lots.
    shop("breakwater-fuel", "Breakwater Fuel Stop", Kind::Fuel, [-554.189, -485.527], [-554.189, -487.33]),
    shop("key-lime-stop", "Key Lime Fuel Stop", Kind::Fuel, [-89.341, -555.703], [-89.341, -553.9]),
    shop("sunfish-fuel", "Sunfish Fuel Stop", Kind::Fuel, [-90.139, -485.527], [-90.139, -487.33]),
    shop("heron-petrol", "Heron Petrol", Kind::Fuel, [-251.681, -404.383], [-251.681, -402.58]),
    shop("driftwood-petrol", "Driftwood Petrol", Kind::Fuel, [-249.979, -339.687], [-249.979, -341.49]),
    shop("ledger-petrol", "Ledger Petrol", Kind::Fuel, [-369.171, -258.543], [-369.171, -256.74]),
    shop("ibis-fuel", "Ibis Fuel Stop", Kind::Fuel, [-72.161, -258.543], [-72.161, -256.74]),
    shop("key-lime-go", "Key Lime Fuel & Go", Kind::Fuel, [-447.621, -113.283], [-447.621, -111.48]),
    shop("sunray-gas", "Sunray Gas", Kind::Fuel, [-540.119, -44.857], [-540.119, -46.66]),
    shop("brindle-petrol", "Brindle Petrol", Kind::Fuel, [-92.539, -44.857], [-92.539, -46.66]),
    shop("breakwater-hall", "Breakwater Food Hall", Kind::Market, [-509.4, -239.845], [-508.34, -238.04]),
    shop("ibis-grocers", "Ibis Grocers", Kind::Market, [-339.66, -94.585], [-338.6, -92.78]),
    shop("coral-gate", "Coral Gate Grocers", Kind::Market, [-261.91, -63.555], [-262.97, -65.36]),
    shop("sandpiper", "Sandpiper Plaza", Kind::Market, [-150.91, -544.005], [-149.85, -542.2]),
    shop("seagrape", "Seagrape Plaza", Kind::Market, [-154.16, -351.385], [-155.22, -353.19]),
    shop("marsh-hen", "Marsh Hen Plaza", Kind::Market, [-150.91, -246.845], [-149.85, -245.04]),
    shop("seagrape-pharmacy", "Seagrape Pharmacy", Kind::Pharmacy, [-90.559, -351.885], [-90.559, -354.99]),
    shop("marsh-hen-pharmacy", "Marsh Hen Pharmacy", Kind::Pharmacy, [-214.511, -246.345], [-214.511, -243.24]),
    // Three laundries that went another way.
    shop("spin-cycle", "Spin Cycle Arms", Kind::Guns, [-98.93, -351.885], [-98.93, -354.99]),
    shop("rinse-load", "Rinse & Load", Kind::Guns, [-206.14, -246.345], [-206.14, -243.24]),
    shop("jeweller", "Spun Gold", Kind::Jeweller, [-206.14, -543.505], [-206.14, -540.4]),
    // Larkhaven: Harrow Row, a grocer and two filling stations, all of them buildings of the first city.
    shop("pizza-2", "Tin Oven Pizza", Kind::Pizza, [2354.25, 29.525], [2354.25, 31.359]),
    shop("breech", "Breech & Bolt", Kind::Guns, [2365.25, 29.525], [2365.25, 31.359]),
    shop("pawn-2", "Second Tide Pawn", Kind::Pawn, [2376.25, 29.525], [2376.25, 31.359]),
    shop("liquor-2", "Dry Dock Liquor", Kind::Liquor, [2387.25, 29.525], [2387.25, 31.359]),
    shop("bank-2", "Harrow Savings Bank", Kind::Bank, [2398.25, 29.525], [2398.25, 31.359]),
    shop("diner-2", "Gannet Diner", Kind::Diner, [2409.25, 29.525], [2409.25, 31.359]),
    shop("burger-2", "Low Road Burger", Kind::Burgers, [2420.25, 29.525], [2420.25, 31.359]),
    shop("saltmarsh", "Saltmarsh Market", Kind::Market, [2260.844, -103.26], [2261.905, -101.455]),
    shop("egret-gas", "Egret Gas", Kind::Fuel, [2088.662, -121.958], [2088.662, -120.155]),
    shop("tidewater-fuel", "Tidewater Fuel Stop", Kind::Fuel, [2143.595, -44.852], [2143.595, -46.655]),
];
