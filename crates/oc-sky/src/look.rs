//! The look of a moment: one plain struct from a pure function of the hour and the air.
//!
//! The three hours the game had (day, dusk, night) are keys here, so noon, sunset and midnight look as they did. Light is worked
//! out in display (gamma) space, like the shader does.

use glam::{Vec2, Vec3, Vec4};

/// A day and a night, in real seconds: 48 minutes.
pub const DAY_SECONDS: f32 = 2880.0;
/// A new game starts here.
pub const FIRST_HOUR: f32 = 10.0;

/// Moves the clock on. `hour` stays in 0..24.
pub fn tick(day: &mut u32, hour: &mut f32, dt: f32) {
    *hour += dt * 24.0 / DAY_SECONDS;
    while *hour >= 24.0 {
        *hour -= 24.0;
        *day += 1;
    }
}

/// The air. Everything 0 to 1, wind in metres a second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub cloud: f32,
    pub rain: f32,
    pub fog: f32,
    pub storm: f32,
    pub wet: f32,
    pub puddles: f32,
    /// A lightning flash right now.
    pub flash: f32,
    pub wind: Vec2,
    /// How hard it snows, how much of it lies on everything, and how cold it is.
    pub snow: f32,
    pub cover: f32,
    pub cold: f32,
}

/// Everything the shaders need to know about a moment. Colours are display values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The way to the light. Always the direction of the baked shadows, never that of the drawn sun.
    pub light_way: Vec3,
    pub light: Vec3,
    /// How dark the baked shadows are, 0 to 1: weak under clouds and by moonlight.
    pub shadow: f32,
    pub ambient_up: Vec3,
    pub ambient_down: Vec3,
    pub fog: Vec3,
    pub fog_start: f32,
    pub fog_end: f32,
    pub zenith: Vec3,
    /// 0 by day, 1 in the dark.
    pub night: f32,
    /// Street lamps, signs and car lamps. Each lamp has its own moment in this level, see [`lamp`].
    pub lamps: f32,
    /// The share of windows with a light on.
    pub windows: f32,
    pub stars: f32,
    pub flash: f32,
    /// The way to the sun as it is drawn, and how clearly it shows.
    pub sun: Vec3,
    pub sun_shows: f32,
    pub moon: Vec3,
    pub moon_shows: f32,
    /// The warm sky round a low sun, and how much of it.
    pub glow: Vec3,
    pub glow_amount: f32,
    pub cloud: f32,
    pub cloud_top: Vec3,
    pub cloud_low: Vec3,
    pub wet: f32,
    pub puddles: f32,
    pub rain: f32,
    pub snow: f32,
    pub cover: f32,
    /// How open the shops of each opening-hours group are; see [`HOURS`].
    pub shops: [f32; 4],
}

/// How many vectors [`Look::rows`] gives.
pub const ROWS: usize = 18;

impl Look {
    /// The first rows of the shaders' block, see `wants::Light::block`. What the drawing system knows is left 0: rows 2 w (seconds),
    /// 3 w (dither), 6 (grid), 7 and 8 (the beam) and 16 (the drift of the clouds).
    pub fn rows(&self) -> [Vec4; ROWS] {
        [
            self.light_way.extend(1.0),
            self.light.extend(self.night),
            self.ambient_up.extend(0.0),
            self.ambient_down.extend(0.0),
            self.fog.extend(self.fog_end),
            self.zenith.extend(self.fog_start),
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::ZERO,
            self.sun.extend(self.sun_shows),
            self.moon.extend(self.moon_shows),
            self.glow.extend(self.glow_amount),
            self.cloud_top.extend(self.cloud),
            self.cloud_low.extend(self.shadow),
            Vec4::new(self.lamps, self.windows, self.stars, self.flash),
            Vec4::new(self.wet, self.puddles, self.rain, 0.0),
            Vec4::ZERO,
            Vec4::from_array(self.shops),
        ]
    }

    /// Where the haze begins and ends for this eye. It lies on the ground, so from above one sees farther, and so one does out on the
    /// bay, where the town across it is to be seen from halfway; in thick fog hardly.
    pub fn haze(&self, eye: Vec3) -> (f32, f32) {
        let clear = ((self.fog_end - 110.0) / 310.0).clamp(0.0, 1.0);
        let far = 1.0 + ((eye.y - 14.0) / 45.0).clamp(0.0, 4.3).max(1.4 * oc_city::outland::offing(eye.x)) * (0.2 + 0.8 * clear);
        (self.fog_start * far, self.fog_end * far)
    }
}

pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The baked shadows' light. It equals the drawn sun at about ten in the morning.
pub fn baked_light() -> Vec3 {
    Vec3::new(0.52, 0.80, 0.42).normalize()
}

/// The way to the sun: up over the sea (+x) at 6, high at 12, down over the land at 18. The moon is opposite.
pub fn sun(hour: f32) -> Vec3 {
    let (sin, cos) = ((hour - 6.0) / 24.0 * std::f32::consts::TAU).sin_cos();
    Vec3::new(cos, sin, 0.39).normalize()
}

/// 0 before `from`, 1 from `full` to `until`, 0 again at `gone`; the hours may pass midnight.
pub fn late(hour: f32, from: f32, full: f32, until: f32, gone: f32) -> f32 {
    let after = |h: f32| (h - from).rem_euclid(24.0);
    let (h, a, b, c) = (after(hour), after(full), after(until), after(gone));
    if h < b { smooth(0.0, a, h) } else { 1.0 - smooth(b, c, h) }
}

/// The opening hours that occur in the city; a sign's group is its place here plus one, and group 0 is always open.
pub const HOURS: [[f32; 2]; 4] = [[9.0, 21.0], [6.0, 1.0], [9.0, 17.0], [11.0, 24.0]];

/// How lit a lamp is whose own place in the switching is `phase` (0 first, 1 last).
pub fn lamp(level: f32, phase: f32) -> f32 {
    ((level - 0.75 * phase) / 0.25).clamp(0.0, 1.0)
}

/// One hour's colours, at a height of the sun.
#[derive(Clone, Copy)]
struct Key {
    height: f32,
    light: Vec3,
    up: Vec3,
    down: Vec3,
    fog: Vec3,
    zenith: Vec3,
    start: f32,
    end: f32,
    night: f32,
}
const fn c(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}
const NIGHT: Key = Key {
    height: -0.26,
    light: c(0.10, 0.13, 0.22),
    up: c(0.17, 0.20, 0.34),
    down: c(0.12, 0.13, 0.22),
    fog: c(0.075, 0.09, 0.17),
    zenith: c(0.02, 0.03, 0.09),
    start: 50.0,
    end: 430.0,
    night: 1.0,
};
const BLUE: Key = Key {
    height: -0.10,
    light: c(0.13, 0.13, 0.20),
    up: c(0.26, 0.27, 0.45),
    down: c(0.19, 0.18, 0.28),
    fog: c(0.34, 0.26, 0.38),
    zenith: c(0.08, 0.09, 0.25),
    start: 56.0,
    end: 450.0,
    night: 0.86,
};
const DUSK: Key = Key {
    height: 0.02,
    light: c(0.62, 0.32, 0.20),
    up: c(0.35, 0.36, 0.55),
    down: c(0.25, 0.23, 0.33),
    fog: c(0.86, 0.52, 0.40),
    zenith: c(0.23, 0.20, 0.44),
    start: 70.0,
    end: 480.0,
    night: 0.55,
};
/// The same moment in the morning: paler and pinker.
const DAWN: Key = Key {
    light: c(0.58, 0.38, 0.30),
    up: c(0.39, 0.42, 0.57),
    down: c(0.28, 0.28, 0.36),
    fog: c(0.86, 0.64, 0.58),
    zenith: c(0.27, 0.32, 0.55),
    ..DUSK
};
const GOLD: Key = Key {
    height: 0.24,
    light: c(0.80, 0.57, 0.34),
    up: c(0.50, 0.49, 0.56),
    down: c(0.38, 0.34, 0.34),
    fog: c(0.86, 0.74, 0.62),
    zenith: c(0.27, 0.38, 0.62),
    start: 80.0,
    end: 500.0,
    night: 0.10,
};
const DAY: Key = Key {
    height: 0.55,
    light: c(0.66, 0.60, 0.48),
    up: c(0.54, 0.58, 0.66),
    down: c(0.40, 0.38, 0.38),
    fog: c(0.70, 0.78, 0.84),
    zenith: c(0.27, 0.47, 0.74),
    start: 90.0,
    end: 520.0,
    night: 0.0,
};

impl Key {
    fn mix(self, to: Key, t: f32) -> Key {
        Key {
            height: mix(self.height, to.height, t),
            light: self.light.lerp(to.light, t),
            up: self.up.lerp(to.up, t),
            down: self.down.lerp(to.down, t),
            fog: self.fog.lerp(to.fog, t),
            zenith: self.zenith.lerp(to.zenith, t),
            start: mix(self.start, to.start, t),
            end: mix(self.end, to.end, t),
            night: mix(self.night, to.night, t),
        }
    }
}

/// The look at an hour in some air. Continuous over the whole day, midnight included.
pub fn look(hour: f32, air: &Air) -> Look {
    look_in(hour, air, (6.0, 18.0))
}

/// The look with the sun up at `daylight.0` and down at `daylight.1` (see [`crate::season::daylight`]). With 6 and 18 it is [`look`].
pub fn look_in(hour: f32, air: &Air, daylight: (f32, f32)) -> Look {
    let sun = sun(crate::season::sun_hour(hour, daylight));
    let moon = Vec3::new(-sun.x, -sun.y, sun.z);
    let high = sun.y;
    let keys = [NIGHT, BLUE, DUSK.mix(DAWN, smooth(-0.3, 0.3, sun.x)), GOLD, DAY];
    let mut key = if high < NIGHT.height { NIGHT } else { DAY };
    for pair in keys.windows(2) {
        if (pair[0].height..=pair[1].height).contains(&high) {
            key = pair[0].mix(pair[1], smooth(pair[0].height, pair[1].height, high));
        }
    }

    // ---- the air greys and darkens it
    let cover = smooth(0.30, 0.92, air.cloud);
    let day = 1.0 - key.night;
    let dark = (0.12 * cover + 0.16 * air.rain + 0.22 * air.storm + 0.03 * air.snow) * (0.15 + 0.85 * day);
    let grey = |c: Vec3, much: f32| {
        let l = c.dot(Vec3::new(0.30, 0.55, 0.15));
        c.lerp(Vec3::new(0.95, 1.0, 1.06) * l, cover * much) * (1.0 - dark)
    };
    let shine = (1.0 - 0.8 * cover - 0.1 * air.rain - 0.5 * air.fog).max(0.10);
    let by_moon = mix(1.0, mix(0.4, 1.0, smooth(0.0, 0.4, moon.y)), smooth(-0.02, -0.26, high));
    let flash = Vec3::new(0.62, 0.68, 0.86) * air.flash;
    let mist = Vec3::splat(key.fog.dot(Vec3::new(0.30, 0.55, 0.15))) * Vec3::new(0.98, 1.0, 1.03);
    let fog = grey(key.fog, 0.9).lerp(mist, (air.fog * 0.85).max(air.snow * 0.7));

    let mut fog_end = mix(key.end, 320.0, air.rain);
    fog_end = mix(fog_end, 230.0, air.storm);
    fog_end = mix(fog_end, 200.0, air.snow);
    fog_end = mix(fog_end, 105.0, air.fog);
    let mut fog_start = mix(key.start, 34.0, air.rain.max(air.storm).max(air.snow));
    fog_start = mix(fog_start, 3.0, air.fog);

    // Lamps go on with the falling sun, and by day in rain, snow, thick fog and storms.
    let falls = smooth(0.08, 0.35, air.rain).max(smooth(0.15, 0.45, air.snow));
    let gloom = falls.max(smooth(0.35, 0.75, air.fog)).max(smooth(0.15, 0.45, air.storm));
    let clear = 1.0 - cover;
    let warm = smooth(-0.24, -0.02, high) * (1.0 - smooth(0.12, 0.5, high));
    let white = c(0.97, 0.95, 0.92).lerp(c(1.0, 0.66, 0.50), warm).lerp(c(0.11, 0.13, 0.22), key.night * (1.0 - warm * 0.7));
    let under = c(0.68, 0.72, 0.78).lerp(c(0.52, 0.36, 0.47), warm).lerp(c(0.05, 0.06, 0.12), key.night * (1.0 - warm * 0.7));
    // At night the town lights the clouds from below.
    let lit = cover * key.night * (1.0 - warm);
    let (white, under) = (white.lerp(c(0.21, 0.17, 0.20), lit), under.lerp(c(0.12, 0.10, 0.13), lit));
    let heavy = (0.35 * air.rain + 0.35 * air.storm) * (0.3 + 0.7 * day);
    // Fog hides the clouds.
    let seen = |cloud: Vec3| (cloud * (1.0 - heavy)).lerp(fog, 0.85 * air.fog);
    Look {
        light_way: baked_light(),
        light: key.light * shine * by_moon + flash * 0.5,
        shadow: 0.92 * (1.0 - 0.85 * cover) * (1.0 - 0.8 * air.fog) * mix(0.45, 1.0, smooth(-0.05, 0.22, high)),
        ambient_up: grey(key.up, 0.7) + flash * 0.55,
        // White ground throws more light back up.
        ambient_down: grey(key.down, 0.6) * (1.0 + 0.4 * air.cover) + flash * 0.3,
        fog: fog + flash * 0.35,
        fog_start,
        fog_end,
        zenith: grey(key.zenith, 0.85).lerp(fog, 0.35 * cover + 0.62 * air.fog) + flash * 0.4,
        night: key.night,
        lamps: (1.0 - smooth(0.02, 0.20, high)).max(gloom),
        windows: 0.46 - 0.36 * late(hour, 22.0, 1.5, 4.5, 6.5),
        stars: smooth(0.6, 1.0, key.night) * clear * (1.0 - air.fog),
        flash: air.flash,
        sun,
        sun_shows: smooth(-0.06, 0.02, high) * clear * (1.0 - air.fog),
        moon,
        moon_shows: smooth(-0.05, 0.10, moon.y) * (1.0 - 0.85 * cover) * (1.0 - air.fog),
        glow: c(1.0, 0.56, 0.28),
        glow_amount: warm * 0.6 * (1.0 - 0.8 * cover) * (1.0 - air.fog),
        cloud: air.cloud,
        cloud_top: seen(white) + flash * 0.5,
        cloud_low: seen(under) + flash * 0.25,
        wet: air.wet,
        puddles: air.puddles,
        rain: air.rain,
        snow: air.snow,
        cover: air.cover,
        shops: HOURS.map(|[open, close]| late(hour, open, open + 0.1, close, close + 0.1)),
    }
}
