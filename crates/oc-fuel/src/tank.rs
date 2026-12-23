//! What a tank holds, what a model uses, and what an engine does with the last drops.

/// The tank of a model, and what it uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drink {
    pub litres: f32,
    /// Of the vehicle, for what it uses.
    pub tonnes: f32,
}

/// The models by the names of `oc-vehicles`; whoever is not here is an ordinary car.
const MODELS: [(&str, f32, f32); 29] = [
    ("mote_hatch", 40.0, 1.1),
    ("vireo_coupe", 50.0, 1.5),
    ("halden_suv", 65.0, 1.8),
    ("linden_saloon", 65.0, 2.2),
    ("skarv_gt", 60.0, 1.4),
    ("tolvan_box", 110.0, 6.0),
    ("police_saloon", 65.0, 1.8),
    ("city_taxi", 62.0, 1.6),
    ("ambulance_van", 85.0, 3.9),
    ("fire_engine", 200.0, 11.8),
    ("dray_box", 95.0, 4.6),
    ("bobbin_city", 32.0, 0.8),
    ("harrow_pickup", 65.0, 1.8),
    ("marlow_cabrio", 45.0, 1.2),
    ("brannock_muscle", 65.0, 1.7),
    ("merrow_sedan", 60.0, 2.1),
    ("tarn_offroad", 70.0, 1.9),
    ("carter_van", 75.0, 2.2),
    ("sirel_sport", 55.0, 1.3),
    ("city_bus", 220.0, 11.0),
    ("tow_truck", 110.0, 6.0),
    ("burdock_tractor", 90.0, 4.0),
    ("basalt_roadster", 15.0, 0.22),
    ("pip_commuter", 10.0, 0.15),
    ("wisp_scooter", 8.0, 0.12),
    ("drover_chopper", 16.0, 0.3),
    ("army_truck", 180.0, 9.0),
    ("army_scout", 90.0, 3.0),
    ("army_tracked", 400.0, 20.0),
];
const ORDINARY: Drink = Drink { litres: 60.0, tonnes: 1.6 };

/// What the model has. Whether it has an engine at all is up to who asks.
pub fn of(model: &str) -> Drink {
    MODELS.iter().find(|m| m.0 == model).map_or(ORDINARY, |m| Drink { litres: m.1, tonnes: m.2 })
}

impl Drink {
    /// Litres for a kilometre at half throttle.
    pub fn per_km(&self) -> f32 {
        0.1 + 0.3 * self.tonnes
    }
    /// An engine that turns and does nothing else, litres a second.
    fn idles(&self) -> f32 {
        0.0003 + 0.0002 * self.tonnes
    }
    /// What `dt` seconds use at so many metres a second. `drive` is the pedal, either way.
    pub fn burns(&self, speed: f32, drive: f32, dt: f32) -> f32 {
        let throttle = 0.7 + 0.6 * drive.abs().min(1.0);
        (self.idles() + speed.abs() / 1000.0 * self.per_km() * throttle) * dt.max(0.0)
    }
}

/// From here on the gauge is red, and the player is told once.
pub const LOW: f32 = 0.15;
/// The last of it does not come evenly.
const CHOKES: f32 = 0.012;

/// Whether the engine pulls at this moment, with `share` of the tank left, 0 to 1.
pub fn pulls(share: f32, now: f64) -> bool {
    share > 0.0 && (share >= CHOKES || (now * 1.3).fract() > 0.4)
}

/// What the pedal still does when the engine does not pull: it brakes. `speed` is ahead.
pub fn pedal(drive: f32, speed: f32) -> f32 {
    if drive * speed < 0.0 && speed.abs() > 0.3 { drive } else { 0.0 }
}

/// What the gauge says of a tank: full, not much, or nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    #[default]
    Good,
    Low,
    Empty,
}
pub fn level(share: f32) -> Level {
    if share <= 0.0 {
        Level::Empty
    } else if share < LOW {
        Level::Low
    } else {
        Level::Good
    }
}
