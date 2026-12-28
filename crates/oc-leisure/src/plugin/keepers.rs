//! The greenkeeper, the range master, the fish buyer, and those who play against the player. They come to work while the player is near.

use super::*;
use crate::{
    places::{HOST, KEEPERS, PUTTER, RIVAL, SHOOTER},
    yaw_of,
};

const COMES: f32 = 60.0;
const LEAVES: f32 = 90.0;
/// After a keeper's death nobody comes this long, and not before the player is away.
const MOURNING: f64 = 180.0;
const SCARED: f64 = 12.0;

#[derive(Default)]
pub(crate) struct Post {
    keeper: Option<Entity>,
    /// Core has made them, and they are well.
    works: bool,
    dead_since: Option<f64>,
    scared_until: f64,
    greeted: bool,
    /// How many there have been: each has looks of their own.
    count: u32,
}

impl Post {
    pub(super) fn who(&self) -> Option<Entity> {
        self.keeper.filter(|_| self.works)
    }
    pub(super) fn works_now(&self) -> bool {
        self.works
    }
}
impl Leisure {
    /// Which keeper stands where the player's friend has to walk now, and where they go instead.
    fn makes_room(&self) -> Option<(usize, Vec2)> {
        self.mate?;
        match self.session.as_ref()?.game {
            Game::Pool(_) | Game::Darts(_) => Some((RIVAL, places::POOL + Vec2::new(3.7, -1.0))),
            Game::Table(_) => Some((HOST, places::TABLES_AT + Vec2::new(1.3, -1.6))),
            _ => None,
        }
    }
    /// Whether whoever is needed there is at work.
    pub(super) fn staffed(&self, fun: Fun) -> bool {
        match fun {
            Fun::Golf => self.posts[0].works,
            Fun::Range | Fun::Lights => self.posts[1].works,
            Fun::Stall => self.posts[2].works,
            Fun::Pool | Fun::Darts => self.posts[RIVAL].works,
            Fun::Table(_) | Fun::Mugs => self.posts[HOST].works,
            Fun::HoopsDuel => self.posts[SHOOTER].works,
            Fun::GolfDuel => self.posts[PUTTER].works,
            Fun::Toss | Fun::Hoops | Fun::Arcade(_) | Fun::Pier(_) | Fun::Tennis(_) => true,
        }
    }
}

type Staff<'w, 's> =
    Query<'w, 's, (&'static Owner, &'static Body, &'static mut Act, &'static mut Walk, Has<Dead>), (With<Person>, Without<Player>)>;

pub(super) fn work(
    mut commands: Commands,
    mut l: ResMut<Leisure>,
    (clock, town): (Res<Clock>, Res<Town>),
    player: Query<&Body, With<Player>>,
    mut staff: Staff,
    mut alarms: MessageReader<Alarm>,
    mut make: MessageWriter<MakePerson>,
    mut say: MessageWriter<Say>,
) {
    let Ok(me) = player.single() else { return };
    let feet = flat(me.at);
    for a in alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)) {
        for (k, post) in KEEPERS.iter().zip(&mut l.posts) {
            if k.at.distance(flat(a.at)) < 25.0 {
                post.scared_until = clock.seconds + SCARED;
            }
        }
    }
    let rival = l.rival;
    let aside = l.makes_room();
    for (i, (k, post)) in KEEPERS.iter().zip(&mut l.posts).enumerate() {
        let far = k.at.distance(feet);
        let Some(entity) = post.keeper else {
            post.works = false;
            if let Some(since) = post.dead_since {
                if clock.seconds - since < MOURNING || far < COMES {
                    continue;
                }
                post.dead_since = None;
            }
            if far < COMES {
                let entity = commands.spawn_empty().id();
                let seed = k.seed.wrapping_add(post.count.wrapping_mul(104_729));
                let at = over(k.at, ground(&town, k.at));
                make.write(MakePerson { entity, owner: OWNER, role: Role::Shopkeeper, seed, at, yaw: k.yaw });
                *post = Post { keeper: Some(entity), count: post.count + 1, ..default() };
            }
            continue;
        };
        let Ok((owner, body, mut act, mut walk, dead)) = staff.get_mut(entity) else {
            // Just asked for, or gone without us.
            if commands.get_entity(entity).is_err() {
                (post.keeper, post.works, post.dead_since) = (None, false, Some(clock.seconds));
            }
            continue;
        };
        if dead && post.dead_since.is_none() {
            post.dead_since = Some(clock.seconds);
        }
        if far > LEAVES || owner.0 != OWNER {
            if owner.0 == OWNER {
                commands.entity(entity).despawn();
            }
            (post.keeper, post.works) = (None, false);
            continue;
        }
        let scared = post.scared_until > clock.seconds;
        post.works = !dead && !scared && !caught(&act);
        if dead {
            continue;
        }
        let near = far < 6.0;
        let pose = if scared { Act::Cower } else { Act::Move };
        if *act != pose && matches!(*act, Act::Cower | Act::Move) {
            *act = pose;
        }
        if let Some((_, (to, face))) = rival.filter(|r| i == r.0 && post.works) {
            let way = to - flat(body.at);
            let far = way.length();
            let speed = if far > 0.04 { (far * 5.0).min(if far > 3.0 { 3.6 } else { 1.7 }) } else { 0.0 };
            *walk = Walk { way: way.normalize_or_zero(), speed, face: Some(face), jump: false };
            continue;
        }
        // Back to the place after a push; or out of the way of two who play without them.
        let place = aside.filter(|a| a.0 == i).map_or(k.at, |a| a.1);
        let off = place - flat(body.at);
        let speed = if off.length() > 0.4 && !scared { 1.2 } else { 0.0 };
        let face = if near { yaw_of(feet - flat(body.at)) } else { k.yaw };
        *walk = Walk { way: off.normalize_or_zero(), speed, face: (speed == 0.0).then_some(face), jump: false };
        if near && !post.greeted && post.works {
            post.greeted = true;
            say.write(Say { who: k.name.into(), text: k.greets.into(), seconds: 3.5, kind: Spoken::Street });
        } else if far > 30.0 {
            post.greeted = false;
        }
    }
}
