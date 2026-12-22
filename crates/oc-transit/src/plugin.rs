//! Joins the rules to the game through `oc-contract`.

// A system's queries are its types.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]

mod buses;
mod ferries;
mod riders;
#[cfg(test)]
mod tests;
mod trams;

use crate::{
    bus::{HALF, Other, Rig, Run},
    chance, ferry, flat,
    lines::{self, LINES, Place},
    roads::{Roads, Route, Rule},
    tram,
    wants::{Block, Blocks, Hangline, Lights},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::{
    Act, Alarm, Blip, BlipIcon, Blips, Body, Clock, Crime, Dead, Focus, GetIn, GetOut, GotIn, GotOut, MakeCar, MakePerson, Notice, Pay,
    Person, Phase, PlaySound, Player, Pressed, Prompt, Release, Say, Seated, Spoken, Teleport, Town, Vehicle, View,
};
use std::ops::Range;

/// The name in `Owner`.
pub const TRANSIT: &str = "transit";
/// Buses with a body at one time. The others only count their way.
const BODIES: usize = 4;
/// A bus gets its body in this range from the player, and loses it beyond the second.
const COMES: Range<f32> = 30.0..190.0;
const GOES: f32 = 235.0;

/// Add it once core has registered the contract's messages. Its order among the other systems' plugins does not matter.
pub struct TransitPlugin;

impl Plugin for TransitPlugin {
    fn build(&self, app: &mut App) {
        let think = (
            observe,
            buses::dispatch,
            riders::queue,
            riders::aboard,
            buses::tickets,
            trams::tickets,
            ferries::sail,
            ferries::tickets,
            leave,
        );
        app.init_resource::<Office>().init_resource::<Lights>().init_resource::<Hangline>().add_message::<Blocks>().add_systems(
            Update,
            (
                think.chain().in_set(Phase::Think),
                (buses::drive, trams::carry).in_set(Phase::Move),
                (riders::hear, ferries::hear).chain().in_set(Phase::React),
                blips.in_set(Phase::Show),
            )
                .run_if(resource_exists::<Town>),
        );
    }
}

/// The player this frame.
#[derive(Clone, Copy, Debug)]
struct Me {
    who: Entity,
    at: Vec3,
    seat: Option<(Entity, u8)>,
    /// They can answer a prompt.
    free: bool,
}
impl Me {
    fn walks(&self) -> bool {
        self.free && self.seat.is_none()
    }
}

/// Somebody who rides in a bus and is not the player.
#[derive(Clone, Copy, Debug)]
struct Rider {
    who: Entity,
    seat: u8,
    /// The stop where they get off.
    to: usize,
}

/// A bus with a body.
#[derive(Debug)]
struct Real {
    car: Entity,
    driver: Entity,
    rig: Rig,
    y: f32,
    since: f64,
    riders: Vec<Rider>,
    /// How long nothing has moved that should have.
    stuck: f32,
    /// How long it has lain still after a knock.
    calm: f32,
    /// How long it has waited at this stop for people on their way to its door.
    held: f32,
    hold: bool,
    /// The driver's hands are up until then.
    robbed: f64,
}

struct Coach {
    run: Run,
    seed: u32,
    real: Option<Real>,
    /// Nothing runs in its place until then: it was stolen or wrecked.
    away: f64,
    /// Its fare box is empty.
    empty: bool,
    /// Somebody waits for it: it may appear in view.
    called: bool,
}

/// Somebody at a stop.
struct Waiter {
    who: Entity,
    /// The bus they go to, and their seat.
    boards: Option<(usize, u8)>,
    since: f64,
}
#[derive(Default)]
struct Queue {
    place: Option<Place>,
    folk: Vec<Waiter>,
    next: f64,
}

/// The ferry, near or far.
#[derive(Default)]
struct Ferry {
    trip: ferry::Trip,
    boat: Option<Boat>,
    away: f64,
    called: bool,
    /// The player has paid for this ride.
    paid: bool,
}
#[derive(Clone, Copy)]
struct Boat {
    car: Entity,
    skipper: Entity,
    since: f64,
    crewed: bool,
}

#[derive(Resource, Default)]
struct Office {
    loaded: bool,
    routes: Vec<Route>,
    fleet: Vec<Coach>,
    others: Vec<(Entity, Other)>,
    me: Option<Me>,
    queue: Queue,
    /// The player's car of the Hangline.
    hangs: Option<usize>,
    ferry: Ferry,
    /// Who has to get out of something that is not ours any more, and until when we ask.
    leaving: Vec<(Entity, f64)>,
    count: u32,
    /// The player has been told about the first stop.
    told: bool,
}
impl Office {
    fn seed(&mut self) -> u32 {
        self.count += 1;
        (chance(0xb05, self.count) * 1e9) as u32
    }
    /// Takes the lines into service.
    fn open(&mut self, mut routes: Vec<Route>, lights: &mut Lights) {
        for g in routes.iter_mut().flat_map(|r| &mut r.gates).filter(|g| g.rule == Rule::Signal) {
            g.lights = lights.junctions.iter().position(|j| *j == g.junction).unwrap_or_else(|| {
                lights.junctions.push(g.junction.clone());
                lights.junctions.len() - 1
            });
        }
        self.fleet.clear();
        for (line, (l, route)) in LINES.iter().zip(&routes).enumerate() {
            for n in 0..l.buses {
                let seed = self.seed();
                self.fleet.push(Coach { run: Run::new(line, n, l.buses, route), seed, real: None, away: 0.0, empty: false, called: false });
            }
        }
        self.routes = routes;
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    make_person: MessageWriter<'w, MakePerson>,
    make_car: MessageWriter<'w, MakeCar>,
    release: MessageWriter<'w, Release>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    teleport: MessageWriter<'w, Teleport>,
    pay: MessageWriter<'w, Pay>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    notice: MessageWriter<'w, Notice>,
    got_in: MessageWriter<'w, GotIn>,
    crime: MessageWriter<'w, Crime>,
    alarm: MessageWriter<'w, Alarm>,
}
impl Out<'_> {
    fn say(&mut self, who: &str, text: impl Into<String>) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 3.0, kind: Spoken::Street });
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false });
    }
    fn sound(&mut self, name: &str, at: Option<Vec3>, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at, volume, pitch });
    }
    fn fare(&mut self, amount: i64, why: &str) {
        self.pay.write(Pay { amount: -amount, why: why.into() });
        self.sound("cash", None, 0.5, 1.2);
    }
}

fn piece(s: &tram::Slab) -> Block {
    Block { centre: s.at, size: s.size, yaw: 0.0, colour: s.colour, solid: s.solid }
}

/// Reads the graph once, and takes a picture of everybody for this frame's systems.
fn observe(
    town: Res<Town>,
    mut office: ResMut<Office>,
    (mut lights, mut hang, pressed): (ResMut<Lights>, ResMut<Hangline>, Res<Pressed>),
    mut blocks: MessageWriter<Blocks>,
    people: Query<(Entity, &Body, Has<Dead>, Option<&Act>, Has<Player>, Option<&Seated>), With<Person>>,
    cars: Query<(Entity, &Body), With<Vehicle>>,
) {
    let p = &mut *office;
    if !p.loaded {
        p.loaded = true;
        let text = std::fs::read_to_string(town.folder.join("graph.json")).map_err(|e| e.to_string());
        match text.and_then(|t| lines::routes(&Roads::parse(&t)?)) {
            Ok(routes) => {
                p.open(routes, &mut lights);
                hang.open = true;
                for (key, list) in tram::blocks().into_iter().chain(ferry::blocks()) {
                    // The lamps are drawn apart, so that they glow.
                    blocks.write(Blocks { key, blocks: list.iter().filter(|s| !s.lit).map(piece).collect() });
                }
            }
            Err(e) => warn!("no public transport here: {e}"),
        }
    }
    p.me = None;
    p.others.clear();
    let mut nearby = |who: Entity, body: &Body, person: bool, me: Vec3| {
        // Only what is near some bus counts, and a bus with a body is near the player. What is overhead is in nobody's way.
        if body.at.distance_squared(me) < 300.0 * 300.0 && body.at.y < 2.6 {
            p.others.push((
                who,
                Other {
                    at: flat(body.at),
                    yaw: body.yaw,
                    half: Vec2::new(body.half.x, body.half.z),
                    velocity: flat(body.velocity),
                    person,
                },
            ));
        }
    };
    let Some((who, body, dead, act, _, seated)) = people.iter().find(|q| q.4) else { return };
    let held = act.is_some_and(|a| matches!(a, Act::HandsUp | Act::Cuffed));
    let me = Me { who, at: body.at, seat: seated.map(|s| (s.car, s.seat)), free: !dead && !held && pressed.focus == Focus::Game };
    for (who, body, ..) in people.iter().filter(|q| q.5.is_none()) {
        nearby(who, body, true, me.at);
    }
    for (who, body) in &cars {
        nearby(who, body, false, me.at);
    }
    p.me = Some(me);
}

/// People in a bus that is not ours any more ask to get out until they are, and then go their way.
fn leave(clock: Res<Clock>, mut office: ResMut<Office>, folk: Query<(Has<Seated>, Has<Dead>), With<Person>>, mut out: Out) {
    if office.leaving.is_empty() {
        return;
    }
    let every = (clock.seconds / 1.5) as i64 != ((clock.seconds - f64::from(clock.dt)) / 1.5) as i64;
    office.leaving.retain(|(who, until)| {
        let Ok((sits, dead)) = folk.get(*who) else { return false };
        if sits && !dead && clock.seconds < *until {
            if every {
                out.get_out.write(GetOut { who: *who, dive: false });
            }
            return true;
        }
        out.release.write(Release { entity: *who, to: if sits || dead { "core" } else { "people" } });
        false
    });
}

/// The nearest stop, station or landing is on the small map, and one can walk by it.
fn blips(office: Res<Office>, hang: Res<Hangline>, mut blips: ResMut<Blips>) {
    let near = office.me.filter(|m| hang.open && m.seat.is_none() && office.hangs.is_none()).and_then(|m| {
        let p = flat(m.at);
        let (stop, a) = Place::nearest(p);
        let ((station, b), (landing, c)) = (tram::Station::near(p), ferry::Landing::near(p));
        let best = a.min(b).min(c);
        let at = if best == a {
            stop.stop().shelter
        } else if best == b {
            Vec2::new(tram::STATIONS[station].foot, 0.0)
        } else {
            ferry::LANDINGS[landing].stage
        };
        (best < 220.0).then_some(Vec3::new(at.x, 0.0, at.y))
    });
    match near {
        Some(at) if blips.0.get("transit").is_none_or(|b| b.at != at) => {
            blips.0.insert("transit".into(), Blip { at, icon: BlipIcon::Car, far: false });
        }
        None if blips.0.contains_key("transit") => _ = blips.0.remove("transit"),
        _ => {}
    }
}

/// Nothing else is within a bus's length.
fn vacant(others: &[(Entity, Other)], at: Vec2) -> bool {
    others.iter().all(|(_, o)| o.at.distance(at) > if o.person { 4.0 } else { HALF.z + 4.5 })
}

/// The camera's place and way, for what may only appear unseen.
type Eye<'a> = Res<'a, View>;
type Offers<'a> = ResMut<'a, Prompt>;
