//! The guards of the bank and the jeweller: each walks up and down between the door and the counter, looks round, and has a mind of their own when there is a
//! robbery. Most put their hands up; some go for their gun.

use super::{
    customers::OnTheFloor,
    rob::{clear, floor},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use oc_economy::{
    backroom::{self, Back},
    places::{facing, flat},
    wants as economy,
};
use oc_figures::wants::Colours;
use oc_theft::Dice;

pub const OWNER: &str = "guards";
/// Comes to work while the player is this far from the shop, and goes home beyond the last.
const COMES: [f32; 2] = [24.0, 70.0];
const LEAVES: f32 = 95.0;
/// Nobody new comes for so long after one was killed.
const MOURNING: f64 = 240.0;
/// How far they see, and how far they hear a shot.
const SEES: f32 = 18.0;
/// Of a hundred, so many give up.
const GIVES_UP: f32 = 0.7;
/// Seconds until the call is made once nobody points a gun, and after a word about the staff's door.
const CALLS: f32 = 4.0;
const PATIENT: f32 = 6.0;
const SHOT_EVERY: f32 = 1.2;
/// Where a guard walks, across and in from the front wall, and where they stand behind something.
struct Post {
    shop: &'static str,
    beat: [Vec2; 2],
    cover: Vec2,
}
const POSTS: [Post; 2] = [
    Post { shop: "bank-1", beat: [Vec2::new(-2.7, 2.4), Vec2::new(-2.7, 9.6)], cover: Vec2::new(-4.6, 11.6) },
    Post { shop: "jeweller", beat: [Vec2::new(-1.9, 1.6), Vec2::new(2.0, 5.4)], cover: Vec2::new(-1.0, 7.6) },
];
impl Post {
    fn back(&self) -> &'static Back {
        backroom::of(self.shop).expect("it has one")
    }
}
const RESTS: f32 = 6.0;
const UNIFORM: Colours = Colours { top: 0x2f3b4a, legs: 0x23272e, hat: Some(0x2f3b4a) };

pub struct GuardJoin;
impl Plugin for GuardJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Watches>().add_systems(Update, (comes, minds).chain().in_set(Phase::Think).run_if(resource_exists::<Town>));
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mood {
    #[default]
    Calm,
    HandsUp,
    Fights,
    /// The police know. Stays low.
    Shaken,
}
#[derive(Resource, Debug, Default)]
struct Watches([Watch; POSTS.len()]);
#[derive(Debug, Default)]
struct Watch {
    guard: Option<Entity>,
    count: u32,
    dead: Option<f64>,
    mood: Mood,
    leg: usize,
    rest: f32,
    /// Seconds without a gun on them since they gave up, or since somebody was at the staff's door.
    since: f32,
    warned: f32,
    shot: f32,
    called: bool,
}

fn comes(
    mut commands: Commands,
    (mut watches, town, clock): (ResMut<Watches>, Res<Town>, Res<Clock>),
    player: Query<&Body, With<Player>>,
    people: Query<(&Owner, Has<Dead>)>,
    mut make: MessageWriter<MakePerson>,
    mut restored: MessageReader<Restored>,
) {
    let Ok(me) = player.single() else { return };
    let loaded = restored.read().count() > 0;
    for (n, (post, w)) in POSTS.iter().zip(&mut watches.0).enumerate() {
        let back = post.back();
        let d = back.shop().counter.distance(flat(me.at));
        let mut go = loaded;
        if go {
            w.dead = None;
        }
        if let Some(guard) = w.guard {
            match people.get(guard) {
                Err(_) if commands.get_entity(guard).is_err() => (w.guard, w.dead) = (None, Some(clock.seconds)),
                Err(_) => continue,
                Ok((owner, dead)) => {
                    if dead && w.dead.is_none() {
                        w.dead = Some(clock.seconds);
                    }
                    let shuts = !back.shop().open(clock.hour) && d > 30.0 && !dead;
                    go |= d > LEAVES || shuts && w.mood == Mood::Calm;
                    if go {
                        if owner.0 == OWNER {
                            commands.entity(guard).despawn();
                        }
                        w.guard = None;
                    }
                }
            }
            continue;
        }
        if !(COMES[0]..COMES[1]).contains(&d) || !back.shop().open(clock.hour) || w.dead.is_some_and(|t| clock.seconds - t < MOURNING) {
            continue;
        }
        let (from, to) = (back.at(post.beat[0]), back.at(post.beat[1]));
        let entity = commands.spawn_empty().id();
        let at = Vec3::new(from.x, floor(&town, back), from.y);
        let seed = 91_009 + w.count * 7 + n as u32 * 1_301;
        make.write(MakePerson { entity, owner: OWNER, role: Role::Civilian, seed, at, yaw: facing(from, to) });
        commands.entity(entity).try_insert(UNIFORM);
        *w = Watch { guard: Some(entity), count: w.count + 1, ..default() };
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    say: MessageWriter<'w, Say>,
    call: MessageWriter<'w, economy::Witnessed>,
    give: MessageWriter<'w, GiveWeapon>,
    attack: MessageWriter<'w, Attack>,
}
impl Out<'_> {
    fn says(&mut self, text: &str) {
        self.say.write(Say { who: "Guard".into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
    }
}

type Hero = (Entity, &'static Body, &'static Act, Has<Dead>);

fn minds(
    (mut watches, town, clock, lie): (ResMut<Watches>, Res<Town>, Res<Clock>, Res<OnTheFloor>),
    player: Query<Hero, With<Player>>,
    mut guards: Query<(&Body, &mut Act, &mut Walk, Has<Dead>), Without<Player>>,
    (mut crimes, mut alarms): (MessageReader<Crime>, MessageReader<Alarm>),
    mut out: Out,
) {
    let crimes: Vec<Crime> = crimes.read().copied().collect();
    let alarms: Vec<Alarm> = alarms.read().copied().collect();
    let Ok((me, my, does, down)) = player.single() else { return };
    for (post, w) in POSTS.iter().zip(&mut watches.0) {
        let Some(guard) = w.guard else { continue };
        let Ok((body, mut act, mut walk, dead)) = guards.get_mut(guard) else { continue };
        if dead {
            continue;
        }
        let back = post.back();
        let (eye, chest) = (body.at + Vec3::Y * 1.6, my.at + Vec3::Y * 1.3);
        let far = eye.distance(chest);
        let to = flat(my.at - body.at).normalize_or_zero();
        let ahead = Vec2::new(body.yaw.sin(), body.yaw.cos());
        let sees = far < SEES && to.dot(ahead) > 0.1 && clear(&town, eye, chest);
        let aimed = matches!(does, Act::Aim(_) | Act::Fire(_)) && far < SEES && {
            let looks = Vec2::new(my.yaw.sin(), my.yaw.cos());
            looks.dot(-to) > 0.9 && clear(&town, chest, eye)
        };
        let here = |at: Vec3| back.shop().counter.distance(flat(at)) < 18.0;
        let loud = alarms.iter().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast) && here(a.at)).count() > 0;
        let grave = |k: CrimeKind| {
            !matches!(k, CrimeKind::CarTheft | CrimeKind::HitAndRun | CrimeKind::Shoplifting | CrimeKind::Damage | CrimeKind::Burglary)
        };
        let robs =
            crimes.iter().filter(|c| c.by == me && here(c.at) && grave(c.kind) && (sees || c.kind == CrimeKind::Robbery)).count() > 0;

        // The glass of a case: nothing to be shot for, but the police hear of it.
        let near = here(my.at) && far < SEES;
        if w.mood == Mood::Calm && !w.called && crimes.iter().any(|c| c.by == me && c.kind == CrimeKind::Burglary) && near && !loud {
            w.warned = w.warned.max(PATIENT);
        }
        if w.mood == Mood::Calm && (loud || robs || aimed) {
            w.since = 0.0;
            if Dice(w.count.wrapping_mul(0x9e37_79b9)).share() < GIVES_UP {
                w.mood = Mood::HandsUp;
                out.says("All right! All right! I only stand here!");
            } else {
                (w.mood, w.shot) = (Mood::Fights, 1.6);
                out.give.write(GiveWeapon { who: guard, weapon: "pistol".into(), rounds: 30 });
                out.says("Drop it! Drop it now!");
            }
        }
        let mut tell = |w: &mut Watch, kind: CrimeKind, seconds: f32| {
            if !std::mem::replace(&mut w.called, true) {
                let crime = Crime { kind, by: me, victim: None, at: my.at };
                out.call.write(economy::Witnessed { who: guard, crime, calls_in_seconds: seconds });
                return true;
            }
            false
        };
        let (mut pose, mut goal, mut face) = (Act::Move, None, None);
        match w.mood {
            Mood::Calm => {
                let door = back.door_at().distance(flat(my.at)) < 1.0;
                let phones = w.warned >= PATIENT && near;
                if sees && (door || back.holds(flat(my.at))) || w.warned > 0.0 && back.holds(flat(my.at)) || phones {
                    let first = w.warned == 0.0;
                    w.warned += clock.dt;
                    if w.warned > PATIENT && tell(w, CrimeKind::Burglary, CALLS) {
                        out.says("I need somebody down here. Quick.");
                    }
                    if first {
                        out.says("Staff only, please.");
                    }
                    face = Some(facing(flat(body.at), flat(my.at)));
                    pose = if w.called { Act::CallPhone } else { Act::Move };
                } else {
                    w.warned = 0.0;
                    w.called &= far < 45.0;
                    let there = back.at(post.beat[w.leg]);
                    if there.distance(flat(body.at)) < 0.4 {
                        w.rest += clock.dt;
                        // Looks round while they rest: into the room, then along the wall.
                        let out = if (w.rest as u32).is_multiple_of(4) { back.door_at() } else { back.shop().counter };
                        face = Some(facing(flat(body.at), out));
                        if w.rest > RESTS {
                            (w.rest, w.leg) = (0.0, 1 - w.leg);
                        }
                    } else {
                        goal = Some((there, 1.1));
                    }
                }
            }
            Mood::HandsUp => {
                // On the floor with all the others, when the player says so.
                let lies = near && lie.holds(body.at, clock.seconds);
                pose = if lies { Act::Lie } else { Act::HandsUp };
                face = Some(if lies { body.yaw } else { facing(flat(body.at), flat(my.at)) });
                w.since = if aimed || lies { 0.0 } else { w.since + clock.dt };
                // The moment nobody looks they reach for the phone.
                if w.since > 5.0 || far > SEES {
                    pose = Act::CallPhone;
                    if tell(w, CrimeKind::Robbery, CALLS) {
                        w.since = 0.0;
                    }
                    if w.called && w.since > CALLS + 1.0 {
                        w.mood = Mood::Shaken;
                    }
                }
            }
            Mood::Fights => {
                _ = tell(w, CrimeKind::Robbery, CALLS);
                let cover = back.at(post.cover);
                let free = clear(&town, eye, chest);
                face = Some(facing(flat(body.at), flat(my.at)));
                if cover.distance(flat(body.at)) > 0.5 && w.since < 5.0 {
                    w.since += clock.dt;
                    goal = Some((cover, 3.2));
                } else {
                    pose = Act::Aim(((chest.y - eye.y + 0.2) / far.max(0.5)).asin());
                }
                w.shot -= clock.dt;
                if w.shot <= 0.0 && free && !down && far < 22.0 {
                    w.shot = SHOT_EVERY;
                    out.attack.write(Attack { who: guard, target: chest, skill: 0.5 });
                }
                if down || far > 40.0 {
                    w.mood = Mood::Shaken;
                }
            }
            Mood::Shaken => {
                pose = if far < SEES { Act::Cower } else { Act::Move };
                if far > 45.0 {
                    (w.mood, w.called, w.warned, w.since) = (Mood::Calm, false, 0.0, 0.0);
                }
            }
        }
        if *act != pose && !matches!(*act, Act::Flinch | Act::Limp | Act::Fire(_) | Act::Reload) {
            *act = pose;
        }
        *walk = match goal {
            Some((to, speed)) => {
                let way = (to - flat(body.at)).normalize_or_zero();
                Walk { way, speed, face: face.or(Some(way.x.atan2(way.y))), jump: false }
            }
            None => Walk { way: Vec2::ZERO, speed: 0.0, face, jump: false },
        };
    }
}
