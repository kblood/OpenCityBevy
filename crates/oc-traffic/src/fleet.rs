//! Which cars drive where, and how each model is driven.

use crate::follow::Driving;
use glam::Vec2;

#[derive(Clone, Copy, Debug)]
pub struct Model {
    pub id: &'static str,
    /// Half width and half length.
    pub half: (f32, f32),
    pub wheelbase: f32,
    pub politeness: f32,
    pub pace: f32,
    pub driving: Driving,
    /// Its share of the cars, and its share downtown and in the suburbs.
    share: [f32; 3],
}

const NORMAL: Driving = Driving { headway: 1.05, gap: 1.8, accel: 2.2, brake: 3.2 };

/// How those pedal who ride a bicycle.
const PEDALLING: Driving = Driving { headway: 0.9, gap: 1.2, accel: 1.1, brake: 2.6 };

pub const MODELS: [Model; 19] = [
    Model { id: "mote_hatch", half: (1.0, 2.03), wheelbase: 2.55, politeness: 0.28, pace: 1.0, driving: NORMAL, share: [46.0, 38.0, 52.0] },
    Model {
        id: "vireo_coupe",
        half: (1.03, 2.31),
        wheelbase: 2.7,
        politeness: 0.28,
        pace: 1.0,
        driving: NORMAL,
        share: [27.0, 26.0, 20.0],
    },
    Model {
        id: "halden_suv",
        half: (1.16, 2.38),
        wheelbase: 2.85,
        politeness: 0.28,
        pace: 1.0,
        driving: NORMAL,
        share: [16.0, 18.0, 24.0],
    },
    Model {
        id: "tolvan_box",
        half: (1.24, 3.81),
        wheelbase: 4.2,
        politeness: 0.6,
        pace: 0.9,
        driving: Driving { headway: 1.6, gap: 2.6, accel: 1.05, brake: 2.4 },
        share: [6.0, 6.0, 4.0],
    },
    Model {
        id: "linden_saloon",
        half: (1.08, 2.72),
        wheelbase: 3.2,
        politeness: 0.5,
        pace: 0.96,
        driving: Driving { headway: 1.35, gap: 2.2, accel: 1.5, brake: 2.7 },
        share: [5.0, 12.0, 4.0],
    },
    Model {
        id: "skarv_gt",
        half: (1.04, 2.22),
        wheelbase: 2.68,
        politeness: 0.18,
        pace: 1.1,
        driving: Driving { headway: 0.95, gap: 1.7, accel: 2.9, brake: 3.8 },
        share: [3.0, 6.0, 2.0],
    },
    Model {
        id: "bobbin_city",
        half: (0.8, 1.5),
        wheelbase: 1.97,
        politeness: 0.34,
        pace: 0.94,
        driving: Driving { headway: 1.1, gap: 1.6, accel: 1.9, brake: 3.0 },
        share: [9.0, 14.0, 8.0],
    },
    Model {
        id: "harrow_pickup",
        half: (0.99, 2.65),
        wheelbase: 3.32,
        politeness: 0.3,
        pace: 0.98,
        driving: Driving { headway: 1.15, gap: 2.0, accel: 1.9, brake: 2.9 },
        share: [9.0, 3.0, 10.0],
    },
    Model { id: "marlow_cabrio", half: (0.92, 2.14), wheelbase: 2.6, politeness: 0.3, pace: 1.0, driving: NORMAL, share: [4.0, 4.0, 4.0] },
    Model {
        id: "brannock_muscle",
        half: (0.98, 2.42),
        wheelbase: 2.86,
        politeness: 0.16,
        pace: 1.08,
        driving: Driving { headway: 0.95, gap: 1.8, accel: 2.8, brake: 3.2 },
        share: [4.0, 3.0, 4.0],
    },
    Model {
        id: "merrow_sedan",
        half: (1.03, 2.8),
        wheelbase: 3.28,
        politeness: 0.55,
        pace: 0.95,
        driving: Driving { headway: 1.4, gap: 2.2, accel: 1.7, brake: 2.8 },
        share: [4.0, 7.0, 5.0],
    },
    Model {
        id: "tarn_offroad",
        half: (1.01, 2.15),
        wheelbase: 2.6,
        politeness: 0.3,
        pace: 0.96,
        driving: Driving { headway: 1.2, gap: 1.9, accel: 1.8, brake: 2.9 },
        share: [4.0, 2.0, 7.0],
    },
    Model {
        id: "carter_van",
        half: (1.06, 2.8),
        wheelbase: 3.42,
        politeness: 0.45,
        pace: 0.94,
        driving: Driving { headway: 1.4, gap: 2.2, accel: 1.4, brake: 2.6 },
        share: [6.0, 9.0, 4.0],
    },
    Model {
        id: "sirel_sport",
        half: (0.98, 2.15),
        wheelbase: 2.56,
        politeness: 0.14,
        pace: 1.12,
        driving: Driving { headway: 0.9, gap: 1.7, accel: 3.2, brake: 4.0 },
        share: [1.0, 3.0, 1.0],
    },
    // Bikes keep to the lane like everybody else; the wheels of the model are the front and the rear one.
    Model {
        id: "wisp_scooter",
        half: (0.36, 0.96),
        wheelbase: 1.24,
        politeness: 0.3,
        pace: 0.86,
        driving: Driving { headway: 1.15, gap: 1.8, accel: 1.8, brake: 3.0 },
        share: [3.0, 5.0, 3.0],
    },
    Model {
        id: "drover_chopper",
        half: (0.43, 1.26),
        wheelbase: 1.78,
        politeness: 0.25,
        pace: 1.0,
        driving: Driving { headway: 1.1, gap: 2.0, accel: 2.4, brake: 3.2 },
        share: [2.0, 1.0, 2.0],
    },
    Model {
        id: TAXI,
        half: (0.95, 2.43),
        wheelbase: 2.84,
        politeness: 0.24,
        pace: 1.04,
        driving: Driving { headway: 1.0, gap: 1.8, accel: 2.2, brake: 3.2 },
        share: [6.0, 24.0, 1.5],
    },
    // The bicycles come last, and by their own number: see [`cycle`].
    Model { id: "tallow_city", half: (0.31, 0.9), wheelbase: 1.08, politeness: 1.0, pace: 1.0, driving: PEDALLING, share: [0.0; 3] },
    Model { id: "tallow_sprint", half: (0.26, 0.85), wheelbase: 1.0, politeness: 1.0, pace: 1.0, driving: PEDALLING, share: [0.0; 3] },
];
/// The first bicycle, and how fast each of them goes at most, m/s.
const CYCLES: usize = 17;
const CYCLE_PACE: [f32; 2] = [4.8, 7.2];
pub const TAXI: &str = "city_taxi";
/// Where people wait for a taxi: the city's end of the road to the airfield, and the two motels.
pub const RANKS: [Vec2; 3] = [Vec2::new(-624.0, 0.0), Vec2::new(-360.8, -187.2), Vec2::new(-88.8, -187.2)];
/// In streets this near to one of them, half as many taxis again drive as downtown.
pub const RANK_REACH: f32 = 100.0;
const RANK_SHARE: f32 = 36.0;
/// Car colours, 0xRRGGBB.
pub const PAINTS: [u32; 10] = [0xc8402f, 0x3d6fb0, 0xe0ddd0, 0x3a3f46, 0xd9a02c, 0x4c7a58, 0x8fa3b0, 0x7a2f4a, 0x2f8f8a, 0xb8b2a4];

/// The colour of a car; `n` is one of [`PAINTS`]. Taxis are all alike.
pub fn paint(model: usize, n: usize) -> u32 {
    if MODELS[model].id == TAXI { 0xe8b228 } else { PAINTS[n] }
}

/// A model for a car in this part of the city, `rank` where people wait for taxis; `roll` from 0 to 1.
pub fn pick(district: &str, rank: bool, roll: f32) -> usize {
    let column = match district {
        "downtown" => 1,
        "suburb" | "suburbs" => 2,
        _ => 0,
    };
    let share = |m: &Model| if rank && m.id == TAXI { RANK_SHARE } else { m.share[column] };
    let mut left = roll * MODELS.iter().map(share).sum::<f32>();
    for (i, m) in MODELS.iter().enumerate() {
        left -= share(m);
        if left < 0.0 {
            return i;
        }
    }
    0
}

/// Is this model a bicycle?
pub fn cycle(model: usize) -> bool {
    model >= CYCLES
}

/// A bicycle for a street; one in three is a racer.
pub fn pick_cycle(roll: f32) -> usize {
    CYCLES + usize::from(roll > 0.66)
}

/// How fast this model may go where the street allows `limit`.
pub fn limit(model: usize, limit: f32) -> f32 {
    if cycle(model) { limit.min(CYCLE_PACE[model - CYCLES]) } else { limit }
}

/// The model with this id; an unknown one drives like the first.
pub fn find(id: &str) -> usize {
    MODELS.iter().position(|m| m.id == id).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taxis_are_common_downtown_and_at_the_ranks_and_rare_in_the_suburbs() {
        // Of a thousand cars.
        let taxis = |district: &str, rank: bool| (0..1000).filter(|i| MODELS[pick(district, rank, *i as f32 / 1000.0)].id == TAXI).count();
        let (town, suburb, road) = (taxis("downtown", false), taxis("suburb", false), taxis("arterial", false));
        assert!((100..180).contains(&town) && (5..20).contains(&suburb) && (25..60).contains(&road), "{town} {suburb} {road}");
        assert!(taxis("corridor", true) > town && taxis("suburb", true) > town);
        let taxi = find(TAXI);
        assert!(MODELS[taxi].id == TAXI && paint(taxi, 0) == paint(taxi, 5) && paint(0, 0) == PAINTS[0]);
    }

    #[test]
    fn bicycles_are_never_among_the_cars() {
        assert!((0..1000).all(|i| !cycle(pick("downtown", false, i as f32 / 1000.0))));
        let ids = [0.0, 0.5, 0.7, 0.99].map(|roll| MODELS[pick_cycle(roll)].id);
        assert_eq!(ids, ["tallow_city", "tallow_city", "tallow_sprint", "tallow_sprint"]);
        assert!(MODELS.iter().enumerate().all(|(i, m)| cycle(i) == m.id.starts_with("tallow_")));
        assert_eq!((limit(0, 17.9), limit(17, 17.9), limit(17, 3.0)), (17.9, 4.8, 3.0));
    }

    #[test]
    fn the_taxi_is_as_big_as_its_model() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/vehicles/city_taxi.json");
        let car: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let of = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
        let m = &MODELS[find(TAXI)];
        let sizes = [(m.half.0 * 2.0, &car["size"][0]), (m.half.1 * 2.0, &car["size"][2]), (m.wheelbase, &car["tuning"]["wheelbaseM"])];
        assert!(sizes.iter().all(|(ours, its)| (ours - of(its)).abs() < 0.01), "{sizes:?}");
    }
}
