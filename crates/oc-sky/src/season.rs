//! The seasons: one pure rule from the game day (and the lock in the settings) to the season, and the daylight each season has.
//!
//! A year is 28 game days: four seasons of seven days each, spring first. A game day is still [`crate::look::DAY_SECONDS`] real
//! seconds: the seasons change the length of the light, not of the days. Without the seasons (`Seasons::on` off) the day is the old
//! fixed one, 6 to 18: see [`daylight`].

/// Game days in one season.
pub const SEASON_DAYS: u32 = 7;
/// Game days in one year.
pub const YEAR_DAYS: u32 = SEASON_DAYS * 4;

/// The four seasons, in the order of the year.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

/// The lock in the settings, by index into [`LOCKS`]: 0 is Automatic, which follows the calendar.
pub const LOCKS: [&str; 5] = ["Automatic", "Spring", "Summer", "Autumn", "Winter"];

/// The season of a game day, counted from 0 (the first day of spring).
pub fn season_of_day(day: u32) -> Season {
    match (day % YEAR_DAYS) / SEASON_DAYS {
        0 => Season::Spring,
        1 => Season::Summer,
        2 => Season::Autumn,
        _ => Season::Winter,
    }
}

/// The season now: the calendar's, unless the lock names one. `lock` is an index into [`LOCKS`]; anything past its end is Automatic.
pub fn season_now(day: u32, lock: usize) -> Season {
    match lock {
        1 => Season::Spring,
        2 => Season::Summer,
        3 => Season::Autumn,
        4 => Season::Winter,
        _ => season_of_day(day),
    }
}

/// Sunrise and sunset in hours of the day, for a season. `None` is the old fixed day: the sun up at 6 and down at 18.
pub fn daylight(season: Option<Season>) -> (f32, f32) {
    match season {
        None => (6.0, 18.0),
        Some(Season::Spring) => (6.0, 18.5),
        Some(Season::Summer) => (4.5, 19.5),
        Some(Season::Autumn) => (6.5, 17.5),
        Some(Season::Winter) => (7.5, 16.5),
    }
}

/// The sunrise and sunset for a moment. Off, the old day. Locked, the locked season's day. Automatic, the calendar's season, and on the
/// first day of a season the window moves smoothly from the last season's over that day (never a jump at midnight).
pub fn window(on: bool, day: u32, hour: f32, lock: usize) -> (f32, f32) {
    if !on {
        return daylight(None);
    }
    if lock != 0 || !day.is_multiple_of(SEASON_DAYS) {
        return daylight(Some(season_now(day, lock)));
    }
    let before = daylight(Some(season_of_day((day + YEAR_DAYS - 1) % YEAR_DAYS)));
    let after = daylight(Some(season_of_day(day)));
    let t = (hour / 24.0).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    (before.0 + (after.0 - before.0) * t, before.1 + (after.1 - before.1) * t)
}

/// How high the sea runs in a season, as a factor on the swell: calm in summer, high in autumn.
pub fn swell_factor(season: Season) -> f32 {
    match season {
        Season::Spring => 1.0,
        Season::Summer => 0.8,
        Season::Autumn => 1.4,
        Season::Winter => 1.2,
    }
}

/// The sea's swell factor for a moment, blended like [`window`]. Off, 1.
pub fn swell(on: bool, day: u32, hour: f32, lock: usize) -> f32 {
    if !on {
        return 1.0;
    }
    if lock != 0 || !day.is_multiple_of(SEASON_DAYS) {
        return swell_factor(season_now(day, lock));
    }
    let before = swell_factor(season_of_day((day + YEAR_DAYS - 1) % YEAR_DAYS));
    let after = swell_factor(season_of_day(day));
    let t = (hour / 24.0).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    before + (after - before) * t
}

/// Whether the Christmas strings are up: in the last days of winter (days 25 to 27 of each year, counted from 0). Only the calendar makes
/// them come: a locked winter has them only on those days. Off, never.
pub fn christmas_hung(on: bool, day: u32, lock: usize) -> bool {
    on && season_now(day, lock) == Season::Winter && day % YEAR_DAYS >= 25
}

/// Whether the Christmas bulbs are lit: strung ([`christmas_hung`]) and in the dark, from sunset to sunrise.
pub fn christmas(on: bool, day: u32, hour: f32, lock: usize) -> bool {
    if !christmas_hung(on, day, lock) {
        return false;
    }
    let (rise, set) = window(on, day, hour, lock);
    hour < rise || hour >= set
}

/// The share of the usual people on the beach in a season: summer is the usual crowd, winter only a few. Off, 1.
pub fn beach_share(on: bool, day: u32, lock: usize) -> f32 {
    if !on {
        return 1.0;
    }
    match season_now(day, lock) {
        Season::Spring => 0.5,
        Season::Summer => 1.0,
        Season::Autumn => 0.25,
        Season::Winter => 0.1,
    }
}

/// The share of the usual walkers on the beach in a season: a cold beach still has some life. Off, 1.
pub fn walkers_share(on: bool, day: u32, lock: usize) -> f32 {
    if !on {
        return 1.0;
    }
    match season_now(day, lock) {
        Season::Spring | Season::Autumn => 0.6,
        Season::Summer => 1.0,
        Season::Winter => 0.35,
    }
}

/// Whether the beach walkers wear their own clothes, not the light ones: in autumn and winter. Off, no.
pub fn plain_walkers(on: bool, day: u32, lock: usize) -> bool {
    on && matches!(season_now(day, lock), Season::Autumn | Season::Winter)
}

/// How a season dresses the trees and the grass, as the shader has it: a tint to multiply the colour by, and how much of it
/// applies in the fourth number (0 is none, and the picture is today's). Leaves are the crowns of trees; palms are never tinted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    pub leaves: [f32; 4],
    pub grass: [f32; 4],
    /// Which crown is drawn, 0 to 1: 0 is the leaf crown, 1 the bare one (winter). The shader discards a leaf texel where its
    /// dither threshold (0 to 0.97) is below this, and a wood texel where it is at or above, so only exactly 0 and 1 are clean.
    pub bare: f32,
    /// The share of the meadow's flowers that are out, 0 to 1: every flower is 1 (summer, and off), none is 0 (winter).
    pub bloom: f32,
    /// How much of the grass and ground turns to grey before the tint, 0 to 1: winter's earth and grass both come out straw.
    pub desat: f32,
    /// How much blossom shows on some crowns and in the meadow, 0 to 1: spring is 1, and the rest is none.
    pub blossom: f32,
}

impl Dress {
    /// The dress `t` of the way from `a` to `b` (0 is `a`, 1 is `b`). At 1 it is `b` exactly, so a settled fade is never 0.9999.
    pub fn lerp(a: Dress, b: Dress, t: f32) -> Dress {
        let mix = |x: [f32; 4], y: [f32; 4]| std::array::from_fn(|i| if t >= 1.0 { y[i] } else { x[i] + (y[i] - x[i]) * t });
        let one = |x: f32, y: f32| if t >= 1.0 { y } else { x + (y - x) * t };
        Dress {
            leaves: mix(a.leaves, b.leaves),
            grass: mix(a.grass, b.grass),
            bare: one(a.bare, b.bare),
            bloom: one(a.bloom, b.bloom),
            desat: one(a.desat, b.desat),
            blossom: one(a.blossom, b.blossom),
        }
    }
}

/// Nothing changes: the picture of a season that is off, and of summer, which is the green the city was made in.
pub const PLAIN: Dress =
    Dress { leaves: [1.0, 1.0, 1.0, 0.0], grass: [1.0, 1.0, 1.0, 0.0], bare: 0.0, bloom: 1.0, desat: 0.0, blossom: 0.0 };

/// The dress of a season. Spring is light new green, autumn yellow and orange, winter thin brown crowns and dry tan grass.
pub fn dress_of(season: Season) -> Dress {
    match season {
        Season::Spring => {
            Dress { leaves: [1.18, 1.30, 0.84, 0.85], grass: [1.05, 1.14, 0.85, 0.8], bare: 0.0, bloom: 1.0, desat: 0.0, blossom: 1.0 }
        }
        Season::Summer => PLAIN,
        Season::Autumn => {
            Dress { leaves: [2.45, 1.02, 0.28, 1.0], grass: [1.16, 1.00, 1.20, 1.0], bare: 0.0, bloom: 0.2, desat: 0.0, blossom: 0.0 }
        }
        Season::Winter => {
            Dress { leaves: [1.25, 0.80, 1.19, 1.0], grass: [1.05, 1.00, 1.00, 1.0], bare: 1.0, bloom: 0.0, desat: 0.6, blossom: 0.0 }
        }
    }
}

/// The dress for a moment, blended like [`window`]: off, [`PLAIN`]; locked, the season's; automatic, blended over the first day.
pub fn dress(on: bool, day: u32, hour: f32, lock: usize) -> Dress {
    if !on {
        return PLAIN;
    }
    if lock != 0 || !day.is_multiple_of(SEASON_DAYS) {
        return dress_of(season_now(day, lock));
    }
    let before = dress_of(season_of_day((day + YEAR_DAYS - 1) % YEAR_DAYS));
    let after = dress_of(season_of_day(day));
    let t = (hour / 24.0).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    let mix = |a: [f32; 4], b: [f32; 4]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    Dress {
        leaves: mix(before.leaves, after.leaves),
        grass: mix(before.grass, after.grass),
        bloom: before.bloom + (after.bloom - before.bloom) * t,
        desat: before.desat + (after.desat - before.desat) * t,
        bare: before.bare + (after.bare - before.bare) * t,
        blossom: before.blossom + (after.blossom - before.blossom) * t,
    }
}

/// How long a change of season, or of the lock, takes to show, in game seconds: the picture moves from what was shown to the new one.
pub const FADE_SECONDS: f32 = 8.0;

/// What the sky shows of the season at one moment: the dress of the trees and grass, the sun's hours and the sea's swell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub dress: Dress,
    pub window: (f32, f32),
    pub swell: f32,
}

impl Shown {
    /// The picture `t` of the way from `a` to `b`.
    pub fn lerp(a: Shown, b: Shown, t: f32) -> Shown {
        Shown {
            dress: Dress::lerp(a.dress, b.dress, t),
            window: (a.window.0 + (b.window.0 - a.window.0) * t, a.window.1 + (b.window.1 - a.window.1) * t),
            swell: a.swell + (b.swell - a.swell) * t,
        }
    }
}

/// The season as it is shown. When the seasons switch on, or the lock changes, the picture fades from what was shown to the new one
/// over [`FADE_SECONDS`]; a change that the calendar makes by itself is already blended over the day, and is left alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ease {
    key: Option<(bool, usize)>,
    from: Shown,
    shown: Shown,
    since: f32,
}

impl Default for Ease {
    fn default() -> Self {
        let plain = Shown { dress: PLAIN, window: daylight(None), swell: 1.0 };
        Ease { key: None, from: plain, shown: plain, since: FADE_SECONDS }
    }
}

impl Ease {
    /// What is shown now.
    pub fn shown(&self) -> Shown {
        self.shown
    }

    /// One frame: `key` is (the seasons are on, the lock), `target` is what the calendar says now, `dt` the game seconds passed.
    /// Returns what is shown after the frame.
    pub fn step(&mut self, key: (bool, usize), dt: f32, target: Shown) -> Shown {
        match self.key {
            None => {
                self.key = Some(key);
                self.from = target;
                self.since = FADE_SECONDS;
            }
            Some(old) if old != key => {
                self.key = Some(key);
                self.from = self.shown;
                self.since = 0.0;
            }
            Some(_) => {}
        }
        self.since = (self.since + dt.max(0.0)).min(FADE_SECONDS);
        let t = self.since / FADE_SECONDS;
        self.shown = Shown::lerp(self.from, target, t * t * (3.0 - 2.0 * t));
        self.shown
    }
}

/// The hour as the sun sees it: sunrise is 6 and sunset 18, however long the day is. The day is stretched or squeezed in
/// its two parts, so the sun moves at a steady pace in each; the night is stretched the other way. Continuous at both ends.
pub fn sun_hour(hour: f32, (rise, set): (f32, f32)) -> f32 {
    let day_len = set - rise;
    let night_len = 24.0 - day_len;
    let since = (hour - rise).rem_euclid(24.0);
    if since < day_len { 6.0 + since * 12.0 / day_len } else { 18.0 + (since - day_len) * 12.0 / night_len }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::sun;

    /// The same place of the sun: hours are a day apart at most, so 24 and 0 are the same moment.
    fn same_sun(a: f32, b: f32) -> bool {
        sun(a).distance(sun(b)) < 1e-3
    }

    #[test]
    fn a_year_is_four_seasons_of_seven_days() {
        let seasons: Vec<Season> = (0..YEAR_DAYS).map(season_of_day).collect();
        assert_eq!(seasons[0], Season::Spring);
        assert_eq!(seasons[6], Season::Spring);
        assert_eq!(seasons[7], Season::Summer);
        assert_eq!(seasons[14], Season::Autumn);
        assert_eq!(seasons[21], Season::Winter);
        assert_eq!(season_of_day(YEAR_DAYS), Season::Spring, "the year starts again");
        assert_eq!(season_of_day(YEAR_DAYS * 9 + 15), Season::Autumn);
    }

    #[test]
    fn the_lock_wins_and_automatic_follows_the_calendar() {
        assert_eq!(season_now(8, 0), Season::Summer);
        assert_eq!(season_now(8, 4), Season::Winter, "locked on Winter in summer");
        assert_eq!(season_now(22, 1), Season::Spring);
        assert_eq!(season_now(0, 99), Season::Spring, "past the end is Automatic");
        assert_eq!(LOCKS.len(), 5);
    }

    #[test]
    fn the_old_day_is_untouched() {
        // Automatic without the feature: 6 and 18 as before, so the sun is exactly the old one.
        assert_eq!(daylight(None), (6.0, 18.0));
        for step in 0..240 {
            let hour = step as f32 / 10.0;
            assert!(same_sun(sun_hour(hour, (6.0, 18.0)), hour), "hour {hour}");
        }
    }

    #[test]
    fn the_sun_rises_at_six_and_sets_at_eighteen_in_every_season() {
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            let window = daylight(Some(season));
            assert!(same_sun(sun_hour(window.0, window), 6.0), "{season:?} rise");
            assert!(same_sun(sun_hour(window.1, window), 18.0), "{season:?} set");
            assert!(same_sun(sun_hour(window.0 + 24.0, window), 6.0), "{season:?} wraps");
        }
    }

    #[test]
    fn the_old_window_gives_the_old_look_and_winter_mornings_are_darker() {
        use crate::look::{Air, look, look_in};
        let air = Air::default();
        for step in 0..48 {
            let hour = step as f32 / 2.0;
            assert_eq!(look_in(hour, &air, (6.0, 18.0)), look(hour, &air), "hour {hour}");
        }
        // At seven in winter the sun is still low (sunrise is at half past seven); in spring it is already up.
        let winter = look_in(7.0, &air, daylight(Some(Season::Winter)));
        let spring = look_in(7.0, &air, daylight(Some(Season::Spring)));
        assert!(winter.night > spring.night, "winter {} spring {}", winter.night, spring.night);
    }

    #[test]
    fn the_window_is_the_old_day_until_the_seasons_are_on() {
        for day in 0..YEAR_DAYS * 2 {
            for lock in 0..LOCKS.len() {
                assert_eq!(window(false, day, 12.0, lock), (6.0, 18.0), "day {day} lock {lock}");
            }
        }
        assert_eq!(window(true, 8, 12.0, 0), daylight(Some(Season::Summer)));
        assert_eq!(window(true, 8, 12.0, 4), daylight(Some(Season::Winter)), "the lock counts once they are on");
        assert_eq!(window(true, 10, 3.0, 4), daylight(Some(Season::Winter)), "a lock has no blend");
    }

    #[test]
    fn the_window_changes_over_a_day_and_never_jumps() {
        // Walk through a whole year in steps of a tenth of an hour: each step moves the window by a little, midnight included.
        let mut last = window(true, 0, 0.0, 0);
        let mut worst: f32 = 0.0;
        for step in 1..(YEAR_DAYS as usize * 240) {
            let (day, hour) = ((step / 240) as u32, (step % 240) as f32 / 10.0);
            let now = window(true, day, hour, 0);
            worst = worst.max((now.0 - last.0).abs()).max((now.1 - last.1).abs());
            last = now;
        }
        assert!(worst < 0.1, "biggest change in a tenth of an hour: {worst}");
        // The first day of summer starts as spring ended and finishes as summer.
        assert_eq!(window(true, 7, 0.0, 0), daylight(Some(Season::Spring)));
        assert_eq!(window(true, 7, 24.0, 0), daylight(Some(Season::Summer)));
    }

    #[test]
    fn the_swell_follows_the_season_and_is_one_when_off() {
        assert_eq!(swell(false, 14, 12.0, 0), 1.0);
        assert_eq!(swell(true, 8, 12.0, 0), 0.8, "summer is calm");
        assert_eq!(swell(true, 17, 12.0, 0), 1.4, "autumn runs high");
        assert_eq!(swell(true, 24, 12.0, 0), 1.2, "winter");
        assert_eq!(swell(true, 9, 12.0, 4), 1.2, "locked on Winter in summer");
        // The first day of autumn starts from the summer's factor and ends at the autumn's, with no jump at midnight.
        assert!((swell(true, 14, 0.0, 0) - 0.8).abs() < 1e-6 && (swell(true, 14, 24.0, 0) - 1.4).abs() < 1e-6);
    }

    #[test]
    fn summer_days_are_longer_and_winter_days_shorter() {
        let (rise, set) = daylight(Some(Season::Summer));
        let (wrise, wset) = daylight(Some(Season::Winter));
        assert!(set - rise > 12.0 && wset - wrise < 12.0);
    }

    #[test]
    fn the_sun_hour_is_continuous_across_sunrise_and_sunset() {
        let window = daylight(Some(Season::Autumn));
        let mut last = sun_hour(0.0, window);
        for step in 1..=2400 {
            let hour = step as f32 / 100.0;
            let now = sun_hour(hour, window);
            let jump = (now - last).abs().min(24.0 - (now - last).abs());
            assert!(jump < 0.05, "jump {jump} at {hour}");
            last = now;
        }
    }

    /// Off, and in summer, the trees and the grass are as they were: no tint at all.
    #[test]
    fn the_dress_is_plain_off_and_in_summer() {
        assert_eq!(dress(false, 3, 12.0, 0), PLAIN);
        assert_eq!(dress(true, 8, 12.0, 0), PLAIN);
        assert_eq!(dress_of(Season::Summer), PLAIN);
        assert_eq!(dress(true, 8, 12.0, 2), PLAIN, "a summer lock");
        // A locked autumn is autumn at every hour, and the leaves are yellow and orange.
        assert_eq!(dress(true, 0, 3.0, 3), dress_of(Season::Autumn));
        assert!(dress_of(Season::Autumn).leaves[0] > 1.5 && dress_of(Season::Autumn).leaves[2] < 0.5);
    }

    /// On the first day of a season the dress moves from the last season's over the day, and never jumps at a step of the hour.
    #[test]
    fn the_dress_blends_over_the_first_day_and_never_jumps() {
        assert_eq!(dress(true, 7, 0.0, 0), dress_of(Season::Spring), "summer's first day starts as spring");
        assert_eq!(dress(true, 7, 24.0, 0), dress_of(Season::Summer));
        let mut last = dress(true, 7, 0.0, 0);
        for step in 1..=240 {
            let now = dress(true, 7, step as f32 / 10.0, 0);
            for i in 0..4 {
                assert!((now.leaves[i] - last.leaves[i]).abs() < 0.05, "leaves jump at {}", step as f32 / 10.0);
                assert!((now.grass[i] - last.grass[i]).abs() < 0.05, "grass jump at {}", step as f32 / 10.0);
            }
            last = now;
        }
    }

    /// Palms are no crowns, so the dress has nothing for them, and winter's crowns stay a little tinted (bare, but not grey stone).
    #[test]
    fn winter_is_a_thin_brown_crown() {
        let winter = dress_of(Season::Winter);
        assert!(winter.leaves[3] > 0.0, "some tint");
        assert!(winter.leaves[0] / winter.leaves[1] < 1.8, "grey-brown, not salmon: red over green by less than 1.8");
        assert!(winter.bare > 0.0, "some of the crown falls away");
        // Pale straw, not orange: blue is up with red, and red stays near green (today's 1.9 / 1.05 / 0.6 fails both).
        assert!(winter.desat > 0.0, "winter grass and earth turn grey before the tint: {:?}", winter);
        assert!(winter.grass[0] / winter.grass[1] < 1.3, "winter grass: red near green, {:?}", winter.grass);
    }

    /// The shader's grass step, in Rust, to test the ground colour: a tint over the colour, part of it turned to grey first.
    /// This is before the grade (the pictures measure after it), so the bands are wide; they guard that the winter ground is
    /// straw and not pink. Earth is the worn colour of the meadow.
    #[cfg(test)]
    fn tinted(c: [f32; 3], t: [f32; 4], desat: f32) -> [f32; 3] {
        let lum = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
        std::array::from_fn(|i| c[i] * t[i] + (lum * t[i] - c[i] * t[i]) * desat)
    }

    /// Winter's ground before the grade: red a little over green, blue below green, and less red than without the grey.
    #[test]
    fn the_winter_ground_is_straw_before_the_grade() {
        let earth = [0.52, 0.47, 0.35];
        let winter = dress_of(Season::Winter);
        let out = tinted(earth, winter.grass, winter.desat);
        let plain = tinted(earth, winter.grass, 0.0);
        assert!(out[0] / out[1] > 1.0 && out[0] / out[1] < 1.3, "red a little over green: {out:?}");
        assert!(out[2] / out[1] < 0.9, "blue below green: {out:?}");
        assert!(out[0] / out[1] < plain[0] / plain[1], "the grey pulls red down: {out:?} against {plain:?}");
    }

    /// Every flower in spring and summer, few in autumn, none in winter; the off picture is every flower.
    #[test]
    fn the_flowers_come_out_by_season() {
        assert_eq!(PLAIN.bloom, 1.0, "off: every flower, as before");
        assert_eq!(dress_of(Season::Spring).bloom, 1.0);
        assert_eq!(dress_of(Season::Summer).bloom, 1.0);
        let autumn = dress_of(Season::Autumn).bloom;
        assert!(autumn > 0.0 && autumn < 0.5, "few in autumn: {autumn}");
        assert_eq!(dress_of(Season::Winter).bloom, 0.0, "none in winter");
    }

    /// Autumn grass is a tired gold-green, not neon yellow: blue is at least level with green (today's 0.55 fails).
    #[test]
    fn autumn_grass_is_tired_not_neon() {
        let autumn = dress_of(Season::Autumn);
        assert!(autumn.grass[2] >= autumn.grass[1] * 0.9, "autumn grass keeps blue: {:?}", autumn.grass);
        assert!(autumn.grass[0] / autumn.grass[1] < 1.25, "autumn grass: red near green: {:?}", autumn.grass);
    }

    /// Off, and in summer, the beach is the usual crowd; spring and autumn thin it, winter leaves only a few.
    #[test]
    fn the_beach_is_the_usual_crowd_in_summer_and_thin_in_winter() {
        let (spring, summer, autumn, winter) = (0, SEASON_DAYS, 2 * SEASON_DAYS, 3 * SEASON_DAYS);
        assert_eq!(beach_share(false, winter, 0), 1.0, "off is the usual");
        assert_eq!(beach_share(true, summer, 0), 1.0, "summer is the usual");
        assert_eq!(beach_share(true, spring, 2), 1.0, "a summer lock is the usual, whatever the day");
        assert!(beach_share(true, spring, 0) < 1.0 && beach_share(true, spring, 0) > beach_share(true, autumn, 0));
        assert!(beach_share(true, autumn, 0) > beach_share(true, winter, 0), "fewer in winter than autumn");
        assert!(beach_share(true, winter, 0) > 0.0, "a few in winter, not none");
    }

    /// The walkers keep the beach alive in a cold season: 0.6 in spring and autumn, 0.35 in winter, all in summer and off.
    #[test]
    fn the_walkers_stay_on_a_cold_beach_in_their_own_clothes() {
        let (spring, summer, autumn, winter) = (0, SEASON_DAYS, 2 * SEASON_DAYS, 3 * SEASON_DAYS);
        assert_eq!(walkers_share(false, winter, 0), 1.0);
        assert_eq!(walkers_share(true, summer, 0), 1.0);
        assert_eq!(walkers_share(true, spring, 0), 0.6);
        assert_eq!(walkers_share(true, autumn, 0), 0.6);
        assert_eq!(walkers_share(true, winter, 0), 0.35);
        assert!(!plain_walkers(false, autumn, 0) && !plain_walkers(true, spring, 0) && !plain_walkers(true, summer, 0));
        assert!(plain_walkers(true, autumn, 0) && plain_walkers(true, winter, 0), "own clothes in autumn and winter");
    }

    #[test]
    fn the_christmas_lights_are_only_in_the_last_winter_days_and_in_the_dark() {
        let (last, earlier) = (25 + 28 * 3, 21 + 28 * 3);
        assert!(christmas(true, last, 22.0, 0), "late winter, at night");
        assert!(christmas(true, last + 2, 3.0, 0), "and in the small hours");
        assert!(!christmas(true, last, 12.0, 0), "not by day");
        assert!(!christmas(true, earlier, 22.0, 0), "not in the first winter days");
        assert!(!christmas(true, last, 22.0, 2), "a locked summer has none");
        assert!(!christmas(true, 10, 22.0, 4), "a locked winter has them only on the calendar days");
        assert!(christmas(true, last, 22.0, 4), "and on those days a locked winter has them");
        assert!(!christmas(false, last, 22.0, 0), "off, never");
        assert!(christmas_hung(true, last, 0) && !christmas_hung(true, earlier, 0), "strung only in the last days");
        assert!(christmas_hung(true, last, 0) && !christmas(true, last, 12.0, 0), "strung all day, lit only in the dark");
    }
}

#[cfg(test)]
mod ease_tests {
    use super::*;

    fn summer() -> Shown {
        Shown { dress: dress_of(Season::Summer), window: daylight(Some(Season::Summer)), swell: 0.5 }
    }

    fn winter() -> Shown {
        Shown { dress: dress_of(Season::Winter), window: daylight(Some(Season::Winter)), swell: 1.5 }
    }

    fn plain() -> Shown {
        Shown { dress: PLAIN, window: daylight(None), swell: 1.0 }
    }

    #[test]
    fn the_first_frame_shows_the_target_at_once() {
        let mut ease = Ease::default();
        let shown = ease.step((true, 0), 0.016, summer());
        assert_eq!(shown, summer(), "no fade when the picture starts");
    }

    #[test]
    fn a_change_of_lock_fades_over_the_fade_time_without_a_jump() {
        let mut ease = Ease::default();
        ease.step((true, 0), 0.016, summer());
        let start = ease.shown();
        // The lock moves from Automatic to Winter: the picture starts from what was shown, and moves in small steps.
        let mut last = ease.step((true, 4), 0.1, winter());
        assert!((last.swell - start.swell).abs() < 0.2, "a small step, not a jump: {} to {}", start.swell, last.swell);
        for _ in 0..200 {
            let next = ease.step((true, 4), 0.1, winter());
            assert!((next.swell - last.swell).abs() < 0.2, "no jump during the fade");
            last = next;
        }
        assert_eq!(last, winter(), "the fade ends on the target");
    }

    #[test]
    fn a_calendar_change_under_the_same_key_is_not_faded_here() {
        let mut ease = Ease::default();
        ease.step((true, 0), 0.016, summer());
        // The calendar moved on: the blend over the day is already in the target, so the target is shown as it is.
        assert_eq!(ease.step((true, 0), 0.0, winter()), winter());
    }

    /// The crown switch is a dither: a settled season must be exactly 0 (leaves) or 1 (bare), never in between.
    #[test]
    fn every_seasons_settled_bare_is_exactly_zero_or_one() {
        for season in [Season::Spring, Season::Summer, Season::Autumn, Season::Winter] {
            let bare = dress_of(season).bare;
            assert!(bare == 0.0 || bare == 1.0, "{season:?}: {bare}");
        }
        assert_eq!(dress_of(Season::Winter).bare, 1.0);
        assert_eq!(PLAIN.bare, 0.0);
    }

    /// The fade from a leaf crown to a bare one and back lands on exactly 1.0 and 0.0, also after overshooting the fade time.
    #[test]
    fn the_crown_fade_lands_on_exactly_zero_and_one_with_the_lock() {
        let mut ease = Ease::default();
        ease.step((true, 0), 0.0, summer());
        ease.step((true, 4), 0.0, winter());
        for _ in 0..50 {
            ease.step((true, 4), 0.37, winter());
        }
        assert_eq!(ease.shown().dress.bare, 1.0, "winter lands on exactly 1");
        ease.step((true, 0), 0.0, summer());
        for _ in 0..50 {
            ease.step((true, 0), 0.37, summer());
        }
        assert_eq!(ease.shown().dress.bare, 0.0, "summer lands on exactly 0");
        // Turning the seasons off lands on plain (0), from winter as well.
        ease.step((true, 4), 0.0, winter());
        for _ in 0..50 {
            ease.step((true, 4), 0.37, winter());
        }
        ease.step((false, 4), 0.0, plain());
        for _ in 0..50 {
            ease.step((false, 4), 0.37, plain());
        }
        assert_eq!(ease.shown().dress.bare, 0.0, "off lands on exactly 0");
    }

    #[test]
    fn the_fade_takes_the_fade_time() {
        let mut ease = Ease::default();
        ease.step((false, 0), 0.0, summer());
        ease.step((true, 0), 0.0, summer());
        let half = ease.step((true, 0), FADE_SECONDS * 0.5, winter());
        assert!(half.swell > 0.5 && half.swell < 1.5, "halfway after half the time: {}", half.swell);
        let done = ease.step((true, 0), FADE_SECONDS, winter());
        assert_eq!(done, winter());
    }
}
