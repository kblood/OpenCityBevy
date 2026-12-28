//! The scenes. Each is a small machine: a [`Beat`](crate::show::Beat) says where it is, and every frame it says what everybody
//! does, what the player may choose, and when it is over.

mod again;
mod old;
mod rides;
mod road;
mod street;
mod trade;
mod van;

pub(crate) use road::ROLL;
#[cfg(test)]
pub(crate) use van::{BAG, SAFE};
#[cfg(test)]
pub(crate) use {road::stake, trade::FOUND};

use crate::{
    show::{Beat, Does, Drives, Scene, Seat, Show, Sign},
    tale::Tale,
    ways::{Ways, length},
};
use glam::Vec2;

pub fn play(w: &mut Show, s: &Scene) {
    match w.tale {
        Tale::Purse => street::purse(w, s),
        Tale::Shoplifter => street::shoplifter(w, s),
        Tale::Shakedown => street::shakedown(w, s),
        Tale::Cashpoint => street::cashpoint(w, s),
        Tale::Photo => street::photo(w, s),
        Tale::Stranded => road::stranded(w, s),
        Tale::Thief => road::thief(w, s),
        Tale::Quarrel => road::quarrel(w, s),
        Tale::Racer | Tale::Rematch => road::racer(w, s),
        Tale::Again => again::again(w, s),
        Tale::Ferry => rides::ferry(w, s),
        Tale::Bag => trade::bag(w, s),
        Tale::Adrift => road::adrift(w, s),
        Tale::Hitcher => rides::hitcher(w, s),
        Tale::Late => rides::late(w, s),
        Tale::Drunk => rides::drunk(w, s),
        Tale::Parcel => trade::parcel(w, s),
        Tale::Wallet => trade::wallet(w, s),
        Tale::Busker => trade::busker(w, s),
        Tale::Cups => trade::cups(w, s),
        Tale::Van => van::van(w, s),
        Tale::Thanks => old::thanks(w, s),
        Tale::Grudge => old::grudge(w, s),
    }
}

/// How a trip with a guest goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trip {
    On,
    There,
    /// The player went away, or never let them in.
    Left,
    /// The guest has had enough of the driving.
    Shaken,
}

/// So many hard knocks a guest bears.
const KNOCKS: u32 = 5;

/// The player's car is there with a free seat: one press and they come along.
fn boards(w: &mut Show, s: &Scene, who: usize, text: &'static str) -> bool {
    let room = s.hero.drives() && s.hero.ride.is_some_and(|r| r.free.is_some());
    if room && s.off(who) < 8.5 && s.hero.speed < 2.5 && w.tap(s, text) {
        w.to(s, Beat::Ride);
        w.count = s.hero.knocks;
        return true;
    }
    false
}

/// One of the scene rides along to [`Show::goal`].
fn trip(w: &mut Show, s: &Scene, who: usize) -> Trip {
    let Some(goal) = w.goal else { return Trip::Left };
    w.does[who] = Does::Ride;
    w.point(goal, Sign::Goal);
    if s.person(who).seat != Seat::Guest {
        w.clock += s.dt;
        return if w.clock > 14.0 { Trip::Left } else { Trip::On };
    }
    let driving = s.hero.ride.is_some_and(|r| r.wheels);
    w.clock = if driving { 0.0 } else { w.clock + s.dt };
    if w.clock > 20.0 {
        Trip::Left
    } else if s.hero.knocks >= w.count + KNOCKS {
        Trip::Shaken
    } else if driving && s.hero.speed < 1.0 && s.hero.at.distance(goal) < 17.0 {
        Trip::There
    } else {
        Trip::On
    }
}

/// These fight the player as long as they stand. True when none does any more.
fn brawl(w: &mut Show, s: &Scene, foes: &[usize], skill: f32) -> bool {
    let mut standing = 0;
    for &i in foes {
        if !s.out(i) {
            standing += 1;
            w.does[i] = Does::Fight { skill };
            if standing == 1 {
                w.point(s.person(i).at, Sign::Foe);
            }
        }
    }
    standing == 0
}

/// The player has hurt them, brought them down, or holds a gun on them.
fn beaten(s: &Scene, who: usize) -> bool {
    s.person(who).hits > 0 || s.out(who) || held_up(s, who)
}
fn held_up(s: &Scene, who: usize) -> bool {
    s.hero.aims == Some(who) && s.off(who) < 15.0
}

/// The first car takes the road to this place.
fn drive_to(w: &mut Show, s: &Scene, to: Vec2, pace: f32) -> bool {
    let car = s.car(0);
    let Some(line) = route(s.ways, (car.at, car.yaw), to) else { return false };
    w.road(line);
    w.drives[0] = Drives::Line { pace, stop: true };
    true
}

/// The shortest way there for a car.
fn route(ways: &Ways, (at, yaw): (Vec2, f32), to: Vec2) -> Option<Vec<Vec2>> {
    let from = ways.lane(at, Some(yaw))?;
    // Either side of the street will do: the one that is reached first.
    let sides = std::iter::once(None).chain((0..4).map(|quarter| Some(quarter as f32 * std::f32::consts::FRAC_PI_2)));
    let ends = sides.filter_map(|yaw| ways.lane(to, yaw).filter(|on| on.at.distance(to) < 45.0));
    ends.filter_map(|on| ways.road(from, on)).min_by(|a, b| length(a).total_cmp(&length(b)))
}

/// Whether a car gets to the player before they give up waiting, and without a detour through streets so far away that nothing moves.
pub fn comes(ways: &Ways, car: (Vec2, f32), to: Vec2) -> bool {
    route(ways, car, to).is_some_and(|line| length(&line) < 300.0 && line.iter().all(|p| p.distance(to) < 135.0))
}

/// The first car drives off into the town, whoever sits in it.
fn drive_off(w: &mut Show, s: &Scene, off: (f32, f32), pace: f32, stop: bool) -> bool {
    let car = s.car(0);
    let Some(line) = s.ways.away(car.at, car.yaw, off, &mut w.dice) else { return false };
    w.road(line);
    w.drives[0] = Drives::Line { pace, stop };
    true
}
