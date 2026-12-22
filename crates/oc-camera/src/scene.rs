//! What is in a picture, what it is worth, and whether it may be shown to the city.

use crate::luck::Luck;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

/// What a picture is about, the most striking first: the first one gives the picture its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sight {
    Animal,
    Chase,
    Lightning,
    Fire,
    Police,
    Flyer,
    Wreck,
    High,
    Sunrise,
    Sunset,
    Crowd,
    Boat,
    Own,
    Portrait,
    Car,
    Fog,
    Rain,
    Night,
    Street,
}

impl Sight {
    pub const ALL: [Sight; 19] = [
        Sight::Animal,
        Sight::Chase,
        Sight::Lightning,
        Sight::Fire,
        Sight::Police,
        Sight::Flyer,
        Sight::Wreck,
        Sight::High,
        Sight::Sunrise,
        Sight::Sunset,
        Sight::Crowd,
        Sight::Boat,
        Sight::Own,
        Sight::Portrait,
        Sight::Car,
        Sight::Fog,
        Sight::Rain,
        Sight::Night,
        Sight::Street,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Sight::Animal => "An animal",
            Sight::Chase => "The chase",
            Sight::Lightning => "Lightning",
            Sight::Fire => "Fire",
            Sight::Police => "Blue lights",
            Sight::Flyer => "Something in the air",
            Sight::Wreck => "A wreck",
            Sight::High => "From high up",
            Sight::Sunrise => "Morning light",
            Sight::Sunset => "Evening light",
            Sight::Crowd => "A crowd",
            Sight::Boat => "A boat",
            Sight::Own => "Me",
            Sight::Portrait => "A stranger",
            Sight::Car => "A car",
            Sight::Fog => "Fog",
            Sight::Rain => "Rain",
            Sight::Night => "The city at night",
            Sight::Street => "A street",
        }
    }

    fn worth(self) -> f32 {
        match self {
            Sight::Animal => 150.0,
            Sight::Chase => 130.0,
            Sight::Lightning => 120.0,
            Sight::Fire => 90.0,
            Sight::Police => 60.0,
            Sight::Flyer | Sight::High => 55.0,
            Sight::Wreck => 50.0,
            Sight::Sunrise | Sight::Sunset => 45.0,
            Sight::Crowd | Sight::Own => 30.0,
            Sight::Boat => 25.0,
            Sight::Fog | Sight::Portrait => 20.0,
            Sight::Night => 15.0,
            Sight::Car | Sight::Rain => 12.0,
            Sight::Street => 6.0,
        }
    }
}

/// Things a picture can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Person,
    /// Somebody who is hurt or worse: such a picture stays on the phone.
    Down,
    Car,
    /// A police car or officer at work.
    Police,
    Burning,
    Wreck,
    Boat,
    Flyer,
    Animal,
}

impl Thing {
    /// About how large it is, in metres, and the least part of the picture's height it has to fill.
    fn size(self) -> (f32, f32) {
        match self {
            Thing::Person | Thing::Down => (1.7, 0.09),
            Thing::Car | Thing::Police | Thing::Burning | Thing::Wreck => (1.8, 0.06),
            Thing::Boat => (2.5, 0.04),
            Thing::Flyer => (3.5, 0.03),
            Thing::Animal => (1.0, 0.03),
        }
    }
}

/// Where the camera is and what the hour and the sky are like.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub eye: Vec3,
    pub forward: Vec3,
    /// From the top to the bottom of the picture, in radians.
    pub fov: f32,
    /// Width by height.
    pub wide: f32,
    pub hour: f32,
    pub rain: f32,
    pub fog: f32,
    pub cloud: f32,
    pub stars: u8,
    /// Over the ground.
    pub height: f32,
    pub own: bool,
    pub lightning: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Judged {
    /// The most striking first; never empty after [`judge`].
    pub sights: Vec<Sight>,
    pub worth: f32,
    /// Somebody hurt is in it.
    pub shut: bool,
}

impl Shot {
    /// How much of the picture's height a thing fills; 0 when it is outside of the picture.
    pub fn fills(&self, at: Vec3, tall: f32) -> f32 {
        let to = at - self.eye;
        let ahead = to.dot(self.forward);
        if ahead < 0.4 {
            return 0.0;
        }
        let right = Vec3::Y.cross(self.forward).normalize_or(Vec3::X);
        let up = self.forward.cross(right);
        let half = (self.fov * 0.5).tan() * ahead;
        let off = Vec2::new(to.dot(right) / (half * self.wide), to.dot(up) / half);
        if off.x.abs() > 0.96 || off.y.abs() > 0.96 { 0.0 } else { tall / (2.0 * half) }
    }
}

/// Looks at the things nearby. `clear` says whether nothing solid is between the camera and a point; it is asked only for things
/// that are large enough in the picture, twelve at most.
pub fn judge(shot: &Shot, things: &[(Thing, Vec3)], mut clear: impl FnMut(Vec3) -> bool) -> Judged {
    let mut sights = Vec::new();
    let mut add = |s: Sight| {
        if !sights.contains(&s) {
            sights.push(s);
        }
    };
    let (mut people, mut shut, mut asked) = (0, false, 0);
    for (thing, at) in things {
        let (tall, least) = thing.size();
        if shot.fills(*at, tall) < least || asked == 12 {
            continue;
        }
        asked += 1;
        if !clear(*at) {
            continue;
        }
        match thing {
            Thing::Person => people += 1,
            Thing::Down => shut = true,
            Thing::Car => add(Sight::Car),
            Thing::Police => add(if shot.stars >= 2 { Sight::Chase } else { Sight::Police }),
            Thing::Burning => add(Sight::Fire),
            Thing::Wreck => add(Sight::Wreck),
            Thing::Boat => add(Sight::Boat),
            Thing::Flyer => add(Sight::Flyer),
            Thing::Animal => add(Sight::Animal),
        }
    }
    match people {
        0 => {}
        1..5 => add(Sight::Portrait),
        _ => add(Sight::Crowd),
    }
    if shot.own {
        add(Sight::Own);
    }
    // The sky counts only in a picture that shows some of it.
    let sky = shot.forward.y > -0.25;
    if sky && shot.lightning {
        add(Sight::Lightning);
    }
    if shot.height > 28.0 {
        add(Sight::High);
    }
    if sky && shot.cloud < 0.6 && shot.fog < 0.4 {
        if (5.5..7.8).contains(&shot.hour) {
            add(Sight::Sunrise);
        }
        if (18.0..20.3).contains(&shot.hour) {
            add(Sight::Sunset);
        }
    }
    if shot.fog > 0.45 {
        add(Sight::Fog);
    }
    if shot.rain > 0.25 {
        add(Sight::Rain);
    }
    if !(5.0..21.0).contains(&shot.hour) {
        add(Sight::Night);
    }
    if sights.is_empty() {
        sights.push(Sight::Street);
    }
    sights.sort();
    let worth = sights.iter().map(|s| s.worth()).sum();
    Judged { sights, worth, shut }
}

/// The hearts a posted picture gets in the end. What the city has just seen it likes less: `repeats` is how many of the last
/// posts of the player were about the same.
pub fn hearts(worth: f32, repeats: usize, seed: u64) -> u32 {
    let taste = Luck::of(&[seed, 0x4EA7]).between(0.7, 1.4);
    ((worth.min(420.0) * taste / (1.0 + repeats as f32)).round() as u32).max(1)
}

/// How many of them came in after so many seconds: most in the first minutes.
pub fn so_far(all: u32, seconds: f64) -> u32 {
    let part = 1.0 - (-seconds.max(0.0) / 150.0).exp();
    if part > 0.985 { all } else { (f64::from(all) * part) as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot() -> Shot {
        Shot {
            eye: Vec3::new(0.0, 1.6, 0.0),
            forward: Vec3::Z,
            fov: 1.0,
            wide: 16.0 / 9.0,
            hour: 12.0,
            rain: 0.0,
            fog: 0.0,
            cloud: 0.0,
            stars: 0,
            height: 1.6,
            own: false,
            lightning: false,
        }
    }

    #[test]
    fn only_what_is_in_the_picture_near_enough_and_not_hidden_counts() {
        let man = |x: f32, z: f32| (Thing::Person, Vec3::new(x, 1.0, z));
        assert_eq!(judge(&shot(), &[man(0.0, 6.0)], |_| true).sights, [Sight::Portrait]);
        // Behind the camera, at the side, too far away, behind a wall.
        for (things, clear) in [([man(0.0, -6.0)], true), ([man(9.0, 6.0)], true), ([man(0.0, 40.0)], true), ([man(0.0, 6.0)], false)] {
            assert_eq!(judge(&shot(), &things, |_| clear).sights, [Sight::Street], "{things:?}");
        }
        // A tele lens brings the far one near.
        let near = Shot { fov: 0.25, ..shot() };
        assert_eq!(judge(&near, &[man(0.0, 40.0)], |_| true).sights, [Sight::Portrait]);
    }

    #[test]
    fn a_chase_is_worth_more_than_a_street_and_the_hurt_are_not_shown() {
        let cop = [(Thing::Police, Vec3::new(1.0, 1.0, 12.0)), (Thing::Car, Vec3::new(-1.0, 1.0, 12.0))];
        let chase = judge(&Shot { stars: 3, ..shot() }, &cop, |_| true);
        assert_eq!(chase.sights, [Sight::Chase, Sight::Car]);
        assert!(chase.worth > 10.0 * judge(&shot(), &[], |_| true).worth && !chase.shut);
        assert_eq!(judge(&shot(), &cop, |_| true).sights[0], Sight::Police);
        assert!(judge(&shot(), &[(Thing::Down, Vec3::new(0.0, 0.3, 4.0))], |_| true).shut);
    }

    #[test]
    fn hearts_come_in_slowly_and_repeats_bore() {
        let all = hearts(150.0, 0, 7);
        assert!((105..=210).contains(&all) && all == hearts(150.0, 0, 7));
        assert!(hearts(150.0, 3, 7) <= all / 3);
        assert_eq!((so_far(all, 0.0), so_far(all, 3000.0)), (0, all));
        assert!((1..40).all(|n| so_far(all, f64::from(n) * 30.0) >= so_far(all, f64::from(n - 1) * 30.0)));
    }
}
