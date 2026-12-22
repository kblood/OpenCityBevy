//! The city's background by place, hour and weather, and thunder. From the GameSystems soundscape kit, with wind and water added.

use crate::mix::SPEED_OF_SOUND;
use glam::Vec2;
use oc_city::collide::{LAKE, QUAY};
use serde::Deserialize;

/// How a district sounds, 0 to 1 each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character {
    pub traffic: f32,
    pub birds: f32,
    pub insects: f32,
}
impl Character {
    /// The towers hum loudest and have the fewest birds, the suburb the reverse. An unknown place sounds like downtown.
    pub fn of(district: &str) -> Character {
        let (traffic, birds, insects) = match district {
            "corridor" => (0.95, 0.3, 0.3),
            "midrise" => (0.75, 0.6, 0.55),
            "suburb" => (0.45, 1.0, 1.0),
            _ => (1.0, 0.35, 0.2),
        };
        Character { traffic, birds, insects }
    }
}

/// The districts of the export's `layout.json`.
#[derive(Debug, Default, Deserialize)]
pub struct Districts {
    districts: Vec<District>,
}
#[derive(Debug, Deserialize)]
struct District {
    profile: String,
    polygon: Vec<Vec2>,
}
impl Districts {
    pub fn read(layout: &[u8]) -> Result<Districts, serde_json::Error> {
        serde_json::from_slice(layout)
    }

    /// The district at a point, or the nearest one: the edge of town has no name of its own.
    pub fn at(&self, p: Vec2) -> &str {
        let distance = |d: &District| {
            let mut inside = false;
            let mut nearest = f32::INFINITY;
            for (i, a) in d.polygon.iter().enumerate() {
                let b = d.polygon[(i + 1) % d.polygon.len()];
                if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
                    inside = !inside;
                }
                let along = ((p - *a).dot(b - *a) / (b - *a).length_squared().max(1e-6)).clamp(0.0, 1.0);
                nearest = nearest.min(p.distance(a.lerp(b, along)));
            }
            if inside { 0.0 } else { nearest }
        };
        self.districts.iter().min_by(|a, b| distance(a).total_cmp(&distance(b))).map_or("downtown", |d| &d.profile)
    }
}

/// How much water is heard at a point: the bay east of the quay and the park lake.
pub fn water_near(p: Vec2) -> f32 {
    let lake = (((p - LAKE.0) / LAKE.1).length() - 1.0).max(0.0) * LAKE.1.y;
    let (bay, lake) = (1.0 - (QUAY - p.x).max(0.0) / 90.0, 0.6 * (1.0 - lake / 40.0));
    let wetland = if oc_city::outland::marsh(p) { 0.5 } else { 0.0 };
    bay.max(lake).max(wetland).clamp(0.0, 1.0)
}

/// The quay's face; the bay lies east of it.
pub const SHORE: f32 = 612.0;
pub const POND: f32 = -0.25;

/// The height of the still water at a point of the bay or the park lake, as in the water crate.
pub fn water_level(p: Vec2) -> Option<f32> {
    let bay = p.x > SHORE && (p.x > 659.0 || (-659.0..612.0).contains(&p.y)) || oc_city::outland::marsh(p);
    let lake = ((p - LAKE.0) / LAKE.1).length() < 1.0;
    if bay { Some(-2.0) } else { lake.then_some(POND) }
}

/// The traffic's share of its district's level, hour by hour.
const TRAFFIC: [f32; 25] = [
    0.42, 0.36, 0.32, 0.3, 0.32, 0.42, 0.62, 0.85, 1.0, 0.92, 0.82, 0.8, 0.82, 0.82, 0.8, 0.84, 0.92, 1.0, 0.95, 0.85, 0.72, 0.62, 0.54,
    0.48, 0.42,
];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 at night, 1 by day: up from five to seven, down from half past six to half past eight.
pub fn daylight(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    smooth((h - 5.0) / 2.0) * (1.0 - smooth((h - 18.5) / 2.0))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    pub hour: f32,
    pub rain: f32,
    /// Metres a second.
    pub wind: f32,
    pub water: f32,
    /// 0 out in the street, 1 in a closed car.
    pub shelter: f32,
}

/// The layers in the order of [`LAYERS`].
pub type Layers = [f32; 6];
pub const LAYERS: [&str; 6] = ["traffic", "birds", "insects", "rain", "wind", "water"];

pub fn layers(place: Character, a: &Around) -> Layers {
    let rain = a.rain.clamp(0.0, 1.0);
    let hour = a.hour.rem_euclid(24.0);
    let i = (hour as usize).min(23);
    let busy = TRAFFIC[i] + (TRAFFIC[i + 1] - TRAFFIC[i]) * (hour - i as f32);
    // Birds sing most round half past six.
    let chorus = 1.0 + 0.6 * (-((hour - 6.5) / 1.25).powi(2)).exp();
    // Insects start half an hour after the light has gone.
    let dark = 1.0 - daylight(hour - 0.5);
    let hush = 1.0 - 0.9 * rain;
    let muffle = 1.0 - 0.55 * a.shelter;
    let gust = ((a.wind - 2.0) / 14.0).clamp(0.0, 1.0);
    [
        (place.traffic * busy * (1.0 + 0.15 * rain) * 0.85).min(1.0) * muffle,
        (place.birds * daylight(hour) * chorus * hush * 0.8).min(1.0) * muffle,
        place.insects * dark * hush * 0.6 * muffle,
        // The loop is a downpour: a drizzle is still well heard.
        rain.sqrt() * (1.0 - 0.25 * a.shelter),
        (0.12 + 0.88 * gust) * muffle,
        a.water.clamp(0.0, 1.0) * muffle,
    ]
}

/// The low-pass of the layers, hertz: a closed car takes the high notes, but the rain drums on the roof.
pub fn cutoff(layer: &str, shelter: f32) -> f32 {
    let (open, shut) = match layer {
        "traffic" => (2400.0, 700.0),
        "rain" => (14_000.0, 3500.0),
        _ => (14_000.0, 1200.0),
    };
    open + (shut - open) * shelter
}

/// Goes from `now` to `goal` with the time constant `time`.
pub fn approach(now: f32, goal: f32, dt: f32, time: f32) -> f32 {
    now + (goal - now) * (1.0 - (-dt / time).exp())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thunder {
    /// Seconds after the flash.
    pub delay: f32,
    pub gain: f32,
    pub cutoff: f32,
    pub pitch: f32,
}

/// Far thunder is late, soft, dull and a little slower.
pub fn thunder(distance: f32, strength: f32) -> Thunder {
    let d = distance.max(0.0);
    Thunder {
        delay: d / SPEED_OF_SOUND,
        gain: strength.clamp(0.1, 1.0) * (1.1 - d / 9000.0).clamp(0.12, 1.0),
        cutoff: (9000.0 * (-d / 2500.0).exp()).max(350.0),
        pitch: 1.0 - 0.12 * (d / 8000.0).min(1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_city_sounds_of_its_place_hour_and_weather() {
        let at = |district, hour, rain, shelter| layers(Character::of(district), &Around { hour, rain, shelter, ..Default::default() });
        let [traffic, birds, insects, rain, ..] = at("suburb", 6.5, 0.0, 0.0);
        assert!(birds > traffic && birds > insects && rain == 0.0);
        assert!(at("downtown", 8.0, 0.0, 0.0)[0] > 2.0 * at("downtown", 3.0, 0.0, 0.0)[0]);
        assert!(at("downtown", 8.0, 0.0, 0.0)[0] > at("suburb", 8.0, 0.0, 0.0)[0]);
        let night = at("suburb", 23.0, 0.0, 0.0);
        assert!(night[1] == 0.0 && night[2] > 0.5);
        assert!(at("suburb", 12.0, 1.0, 0.0)[1] < 0.15 * at("suburb", 12.0, 0.0, 0.0)[1]);
        assert!(at("suburb", 12.0, 0.0, 1.0)[1] < at("suburb", 12.0, 0.0, 0.0)[1]);
        assert!(water_near(Vec2::new(605.0, 0.0)) > 0.9 && water_near(Vec2::new(300.0, 0.0)) == 0.0 && water_near(LAKE.0) > 0.5);
    }

    #[test]
    fn districts_are_found_by_polygon_and_the_edge_belongs_to_the_nearest() {
        let text = br#"{"other": 1, "districts": [
            {"id": "a", "profile": "suburb", "street": "local", "polygon": [[0, 0], [10, 0], [10, 10], [0, 10]]},
            {"id": "b", "profile": "midrise", "polygon": [[20, 0], [30, 0], [30, 10], [20, 10]]}]}"#;
        let d = Districts::read(text).unwrap();
        assert_eq!(d.at(Vec2::new(5.0, 5.0)), "suburb");
        assert_eq!(d.at(Vec2::new(25.0, 5.0)), "midrise");
        assert_eq!(d.at(Vec2::new(40.0, 5.0)), "midrise");
        assert_eq!(Districts::default().at(Vec2::ZERO), "downtown");
    }

    #[test]
    fn far_thunder_is_late_soft_and_dull() {
        let (near, far) = (thunder(300.0, 1.0), thunder(6860.0, 1.0));
        assert!((far.delay - 20.0).abs() < 1e-3 && near.delay < 1.0);
        assert!(far.gain < 0.5 * near.gain && far.cutoff < 0.1 * near.cutoff && far.pitch < near.pitch);
    }
}
