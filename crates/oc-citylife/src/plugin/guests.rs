//! The people of the places: they come, do what one does there, and go again.

use super::*;
use crate::{
    crowd::{LOOK, Progress, steer},
    games,
    hours::share,
    places::Spot,
    volley,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Coming,
    There,
    Going,
    Fleeing,
}

/// One of our people, and which spot is theirs.
#[derive(Component, Clone, Debug)]
pub(crate) struct Guest {
    pub venue: usize,
    pub spot: usize,
    pub seed: u32,
    pub state: State,
    /// Since when they do this.
    pub since: f64,
    made: f64,
    /// Out of the street's crowd, and goes back there.
    recruit: bool,
    /// On the way back, for those who go to and fro; past the gate, for those who leave.
    back: bool,
    /// They rest until then.
    rest: f64,
    /// When they leave, once it is over; 0 before.
    leaves: f64,
    danger: Vec2,
    way: Vec2,
    side: f32,
    looked: f64,
    /// When it was last asked whether anybody would see them vanish.
    glanced: f64,
    progress: Progress,
    /// So many of the places on the way in, [`Spot::by`], are behind them.
    legs: usize,
    /// It is we who hold them to their spot, and not the water or somebody else: only then may we let them go.
    pub(super) held: bool,
    /// On the way out of a cabin of the wheel, at the bottom.
    pub(super) climbs: bool,
}
/// So near to one of the places on their way they turn to the next.
const TURNS: f32 = 0.7;
impl Guest {
    pub fn new(venue: usize, spot: usize, seed: u32, state: State, now: f64, recruit: bool) -> Guest {
        Guest {
            venue,
            spot,
            seed,
            state,
            since: now,
            made: now,
            recruit,
            back: false,
            rest: 0.0,
            leaves: 0.0,
            danger: Vec2::ZERO,
            way: Vec2::ZERO,
            side: 0.0,
            looked: 0.0,
            glanced: 0.0,
            progress: Progress::default(),
            legs: 0,
            held: false,
            climbs: false,
        }
    }

    /// The next place on the way in, until all are passed.
    fn inward(&mut self, spot: &Spot, at: Vec2) -> Option<Vec2> {
        while let Some(p) = spot.by.get(self.legs).copied().flatten() {
            if at.distance(p) > TURNS {
                return Some(p);
            }
            (self.legs, self.looked) = (self.legs + 1, 0.0);
        }
        None
    }
    /// The next place on the way back out.
    fn outward(&mut self, spot: &Spot, at: Vec2) -> Option<Vec2> {
        while let Some(p) = self.legs.checked_sub(1).and_then(|i| spot.by[i]) {
            if at.distance(p) > TURNS {
                return Some(p);
            }
            (self.legs, self.looked) = (self.legs - 1, 0.0);
        }
        None
    }

    fn start(&mut self, state: State, now: f64) {
        (self.state, self.since, self.back, self.looked) = (state, now, false, 0.0);
        self.progress = Progress::default();
    }

    /// Runs from there, at `when`, which may be a moment from now.
    pub fn flee(&mut self, danger: Vec2, when: f64) {
        if self.state != State::Fleeing {
            self.start(State::Fleeing, when);
        }
        self.danger = danger;
    }

    /// Whether to look again who sees them: that goes through half the city, and now and then is enough.
    pub fn glances(&mut self, now: f64) -> bool {
        let again = !(0.0..0.4).contains(&(now - self.glanced));
        if again {
            self.glanced = now;
        }
        again
    }

    /// Sweeps now, or walks on to the next heap.
    pub fn sweeps(&self, now: f64) -> bool {
        ((now - self.since) / 5.0) as u64 % 2 == 1
    }
}

/// Where the four of the volleyball game are now, or nothing while they are not all there.
pub(super) fn game_on(places: &Places, guests: &Query<&Guest>) -> bool {
    let plays = |g: &&Guest| g.state == State::There && matches!(places.live[g.venue].venue.spots[g.spot].does, Does::Volley(_));
    guests.iter().filter(plays).count() == 4
}

type Row = (
    Entity,
    &'static mut Guest,
    &'static mut Body,
    &'static mut Walk,
    &'static mut Act,
    &'static mut Motion,
    (Option<&'static Pastime>, Has<Load>, Has<Dead>, Has<Seated>),
);

#[derive(SystemParam)]
pub(super) struct Out<'w, 's> {
    commands: Commands<'w, 's>,
    release: MessageWriter<'w, Release>,
    back: MessageWriter<'w, Return>,
}

pub(super) fn minds(
    mut out: Out,
    (town, clock, view, wheel): (Res<Town>, Res<Clock>, Res<View>, Res<ride::Wheel>),
    (places, joined): (Res<Places>, Res<Joined>),
    me: Me,
    mut guests: Query<Row, Without<Player>>,
    mut players: Local<usize>,
) {
    let now = clock.seconds;
    let player = me.single().map_or(Vec3::ZERO, |m| m.1.at);
    let eye = Eye { at: view.eye, forward: view.forward };
    // All four are there: counted while going through them, so it is known in the next frame.
    let playing = std::mem::take(&mut *players) == 4;

    for (e, mut g, mut body, mut walk, mut act, mut motion, (pastime, loaded, dead, seated)) in &mut guests {
        if seated {
            continue;
        }
        if dead {
            // The dead stay where they are; core looks after them.
            if g.held {
                motion.set_if_neq(Motion::Free);
            }
            out.release.write(Release { entity: e, to: "core" });
            out.commands.entity(e).try_remove::<(Guest, Posture, Load)>();
            continue;
        }
        let l = &places.live[g.venue];
        let spot = &l.venue.spots[g.spot];
        let (at, moment) = (flat(body.at), now + g.seed as f64 % 100.0);
        if g.state == State::There {
            g.legs = spot.legs();
        }

        // Left far behind: nobody sees them go, and they are missed where the player is now.
        if !l.near && !g.recruit && body.at.distance(player) > 140.0 {
            out.commands.entity(e).try_despawn();
            continue;
        }

        // Hours have passed in a moment, or the player was carried here: whoever was about to leave has long gone.
        // Nobody leaves the player in the middle of a match.
        let joined = joined.0.filter(|m| m.id == g.venue);
        // Their spot is one of those the season lets be used, and one of the first `grant` of them.
        let seat = l.slots.iter().position(|&s| s == g.spot);
        let wanted = joined.is_some() || l.open && seat.is_some_and(|k| k < l.grant);
        let stays = wanted && matches!(g.state, State::Coming | State::There);
        if places.leapt == now && !stays {
            if !g.recruit {
                out.commands.entity(e).try_despawn();
                continue;
            }
            g.start(State::Going, now);
        }

        // Knocked down, or something else has got hold of them.
        if !matches!(*act, Act::Move | Act::Talk | Act::Sit | Act::Cower) {
            if g.state != State::Fleeing {
                g.flee(flat(player), now);
            }
            if std::mem::take(&mut g.held) {
                motion.set_if_neq(Motion::Free);
            }
            *walk = Walk::default();
            continue;
        }

        if matches!(g.state, State::Coming | State::There) {
            if wanted {
                g.leaves = 0.0;
            } else if g.leaves == 0.0 {
                // Rain hurries them; otherwise they leave one after another.
                let within = if places.wet && !l.venue.roof { 5.0 } else { 20.0 };
                g.leaves = now + (share(&[g.seed as u64, 5]) * within) as f64;
            }
            if g.leaves > 0.0 && now >= g.leaves {
                g.start(State::Going, now);
            }
        }

        // Out of a cabin only at the bottom.
        if let Does::Cabin(c) = spot.does
            && *motion == Motion::Guided
        {
            if g.climbs || g.state != State::There && wheel::at_gate(c as usize, wheel.angle) {
                // They step down to the platform, and nobody is there at once.
                g.climbs = true;
                let to = ride::gate(places.foot) - body.at;
                let step = to.clamp_length_max(1.7 * clock.dt);
                (body.at, body.velocity) = (body.at + step, step / clock.dt.max(1e-3));
                if to.length() < 0.05 {
                    body.velocity = Vec3::ZERO;
                    *motion = Motion::Free;
                    (g.held, g.climbs) = (false, false);
                }
            } else if g.state != State::There && body.at.distance(player) > 100.0 && g.glances(now) && eye.misses(&town.solids, body.at) {
                out.commands.entity(e).try_despawn();
            }
            continue;
        }

        // Not those from the beach, and not whoever works.
        let umbrella = places.wet && spot.wear == Wear::Own && !g.seed.is_multiple_of(4) && !places::roofed(at);

        let mut wish = Walk::default();
        let mut does = Act::Move;
        let mut goal = None;
        match g.state {
            State::Coming => {
                let near = if spot.does.fixed() { 1.0 } else { 0.7 };
                let place = l.spot(g.spot, wheel.angle, places.foot);
                let lost = g.progress.stuck >= 3 && eye.misses(&town.solids, body.at) && eye.misses(&town.solids, place);
                if lost {
                    body.at = place;
                }
                let next = g.inward(spot, at);
                if lost || next.is_none() && at.distance(spot.at) < near {
                    g.start(State::There, now);
                } else if g.progress.stuck > 8 {
                    g.start(State::Going, now);
                }
                goal = Some((next.unwrap_or(spot.at), 1.35));
            }
            State::There => match spot.does {
                d if d.fixed() => {
                    motion.set_if_neq(Motion::Guided);
                    g.held = true;
                    let to = l.spot(g.spot, wheel.angle, places.foot);
                    if let Does::Cabin(_) = d {
                        continue;
                    }
                    let off = to - body.at;
                    if off.length_squared() > 1e-4 {
                        body.at += off * (6.0 * clock.dt).min(1.0);
                    }
                    let turn = (spot.yaw - body.yaw + PI).rem_euclid(TAU) - PI;
                    if turn.abs() > 0.01 {
                        body.yaw += turn * (6.0 * clock.dt).min(1.0);
                    }
                    if body.velocity != Vec3::ZERO {
                        body.velocity = Vec3::ZERO;
                    }
                    if matches!(d, Does::Bench | Does::Eat) {
                        does = Act::Sit;
                    }
                }
                Does::Volley(who) => {
                    *players += 1;
                    let place = if playing { volley::place(who as usize, now) } else { volley::HOMES[who as usize] };
                    let to = places::COURT + place - at;
                    let ball = places::COURT + flat(volley::ball(now)) - at;
                    let look = if playing { ball.x.atan2(ball.y) } else { spot.yaw };
                    let speed = (to.length() * 3.0).min(3.6);
                    wish =
                        Walk { way: to.normalize_or_zero(), speed: if speed < 0.5 { 0.0 } else { speed }, face: Some(look), jump: false };
                }
                Does::Play { who, on } => {
                    let (to, look, pace) = match joined {
                        // Whoever makes room for the player looks on from beside the net.
                        Some(m) if m.both || m.side == who => {
                            let aside = on.place(Vec2::new(7.1, if who == 0 { -2.2 } else { 2.2 }));
                            let to = on.at - at;
                            (aside, to.x.atan2(to.y), 2.2)
                        }
                        Some(m) => (m.goal, spot.yaw, m.pace),
                        None if l.playing => (on.stand(who, now), on.looks(who, now), games::PACE),
                        None => (spot.at, spot.yaw, games::PACE),
                    };
                    let to = to - at;
                    let speed = (to.length() * 3.0).min(pace);
                    wish =
                        Walk { way: to.normalize_or_zero(), speed: if speed < 0.5 { 0.0 } else { speed }, face: Some(look), jump: false };
                }
                Does::Swim => {
                    // Another point round the spot every few seconds.
                    let a = (moment / 9.0).floor() as f32 * 2.1;
                    goal = Some((spot.at + Vec2::from_angle(a) * 5.0, 1.0));
                }
                d if let Some(to) = d.to() => {
                    let end = if g.back { spot.at } else { to };
                    if at.distance(end) < 0.9 {
                        g.back = !g.back;
                        g.looked = 0.0;
                        g.rest = now + if let Does::Carry { .. } = d { 1.4 } else { 0.0 };
                    }
                    let speed = match d {
                        Does::Jog { .. } => 2.8,
                        Does::Skate { .. } => 4.2,
                        Does::Wade { .. } => 0.7,
                        _ => 1.2,
                    };
                    let stands = now < g.rest || matches!(d, Does::Sweep { .. }) && g.sweeps(now);
                    if !stands {
                        goal = Some((if g.back { spot.at } else { to }, speed));
                    }
                    if let Does::Skate { .. } = d {
                        // Every few seconds some of them jump.
                        let turn = (moment / 3.0) as u64;
                        wish.jump = moment % 3.0 < 0.1 && share(&[g.seed as u64, turn]) < 0.4;
                    }
                    if let Does::Carry { .. } = d {
                        let holds = !g.back && now >= g.rest;
                        if holds && !loaded {
                            let load =
                                Load { size: Vec3::new(0.5, 0.36, 0.38), colour: [0xb58a4f, 0xc9a878, 0x7f8f6a][g.seed as usize % 3] };
                            out.commands.entity(e).try_insert(load);
                        } else if !holds && loaded {
                            out.commands.entity(e).try_remove::<Load>();
                        }
                    }
                }
                d => {
                    if at.distance(spot.at) > 1.3 {
                        goal = Some((spot.at, 1.2));
                    } else {
                        wish.face = Some(spot.yaw);
                    }
                    if d == Does::Talk && ((moment / 3.5) as u64).is_multiple_of(2) {
                        does = Act::Talk;
                    }
                }
            },
            State::Going | State::Fleeing => {
                if std::mem::take(&mut g.held) {
                    motion.set_if_neq(Motion::Free);
                }
                if loaded {
                    out.commands.entity(e).try_remove::<Load>();
                }
                let fled = g.state == State::Fleeing;
                // From a court everybody goes out by the door first, and then with the crowd.
                let caged = l.venue.court().is_some();
                if caged && !fled {
                    g.outward(spot, at);
                }
                let joins = if caged { !fled && g.legs == 0 } else { g.recruit };
                if joins {
                    // Back into the crowd, which knows by itself where to go and how to run.
                    out.release.write(Release { entity: e, to: PEOPLE });
                    if !fled {
                        out.back.write(Return { who: e });
                    }
                    act.set_if_neq(Act::Move);
                    out.commands.entity(e).try_remove::<(Guest, Posture, Load)>();
                    if pastime.is_some() {
                        out.commands.entity(e).try_remove::<Pastime>();
                    }
                    continue;
                }
                let waited = now - g.since > if fled { 8.0 } else { 2.0 };
                if waited && body.at.distance(player) > 12.0 && g.glances(now) && eye.misses(&town.solids, body.at) {
                    out.commands.entity(e).try_despawn();
                    continue;
                }
                if fled {
                    let away = (at - g.danger).normalize_or(Vec2::NEG_X);
                    // Out of the water and not into it: on the last metres of sand they run along it.
                    let along = away.y + if away.y < 0.0 { -0.5 } else { 0.5 };
                    let away = match at.x {
                        x if x > 645.0 => Vec2::new(-1.0, along).normalize(),
                        x if x > 638.0 => Vec2::new(away.x.min(0.0), along).normalize(),
                        _ => away,
                    };
                    if now < g.since {
                        // They have not understood yet.
                    } else if g.seed.is_multiple_of(5) && now - g.since < 4.0 {
                        does = Act::Cower;
                    } else {
                        // Whoever is in the club or behind a counter first runs out of there, but not into the danger.
                        let danger = g.danger;
                        let out = g.outward(spot, at).filter(|p| p.distance(danger) > 4.0);
                        goal = Some((out.unwrap_or(at + away * 20.0), 4.6 + 0.8 * share(&[g.seed as u64, 6])));
                    }
                    if now - g.since > 25.0 {
                        if at.distance(spot.at) > 20.0 {
                            g.legs = 0;
                        }
                        g.start(State::Going, now);
                    }
                } else {
                    let gate = l.venue.gate;
                    let on = gate + (gate - l.venue.middle).normalize_or(Vec2::NEG_X) * 40.0;
                    let next = g.outward(spot, at);
                    if next.is_none() && at.distance(gate) < 1.5 {
                        g.back = true;
                    }
                    goal = Some((next.unwrap_or(if g.back { on } else { gate }), if places.wet && !umbrella { 2.6 } else { 1.4 }));
                }
            }
        }

        if let Some((to, speed)) = goal {
            g.progress.update(at, now);
            if now - g.looked > 0.2 || now < g.looked {
                g.looked = now;
                let far = at.distance(to);
                let want = (to - at).normalize_or_zero();
                let look = LOOK.min(far);
                let clear = |way: Vec2| crowd::clear(&town.solids, body.at, way, look);
                let mut side = g.side;
                let way = steer(want, &mut side, clear);
                g.side = side;
                // Shut in on all sides: they push on.
                g.way = if way == Vec2::ZERO { want } else { way };
            }
            wish = Walk { way: g.way, speed, face: None, jump: wish.jump };
        }
        *walk = wish;
        act.set_if_neq(does);

        let doing = (g.state == State::There && now - g.made > 0.5).then_some(spot.does);
        let shows = umbrella && g.state != State::Fleeing && !(g.state == State::There && spot.does.fixed());
        let passes = match doing {
            _ if shows => Some(Pastime::Umbrella { colour: (g.seed >> 4) as u8 % 4 }),
            Some(Does::Jog { .. }) => Some(Pastime::Jog),
            Some(Does::Film) => Some(Pastime::Film { both: g.seed.is_multiple_of(2) }),
            Some(Does::Guitar) => Some(Pastime::Guitar),
            Some(Does::Eat) => Some(Pastime::Meal { table: false }),
            _ => None,
        };
        // In the first moment the clothes are chosen by it.
        if now - g.made > 0.5 && pastime != passes.as_ref() {
            let mut e = out.commands.entity(e);
            if let Some(p) = passes {
                e.try_insert(p);
            } else {
                e.try_remove::<Pastime>();
            }
        }
    }
}

/// Along the sea, for the cabins of the wheel.
pub(super) const EAST: f32 = FRAC_PI_2;
