//! The people behind the counters, and what they do with a gun in their face.

use super::*;
use crate::robbery::{self, Event, GUN_REACH, Sees, State, Stickup};

const COMES: f32 = 60.0;
const LEAVES: f32 = 90.0;
/// Even a keeper on the phone goes beyond this.
const TOO_FAR: f32 = 260.0;
/// After a keeper's death the shop stays shut this long, and until the player is away.
const MOURNING: f64 = 180.0;
const SCARED: f64 = 12.0;
/// So far a keeper sees somebody well enough to say where they went.
const SEES: f32 = 25.0;

#[derive(Default)]
pub(super) struct Post {
    pub keeper: Option<Entity>,
    pub stickup: Stickup,
    pub scared_until: f64,
    pub dead_since: Option<f64>,
    /// Tells the police about a thief.
    pub phones_until: f64,
    /// Where the keeper saw the player last. That is what the police hear, wherever the player is by then.
    seen: Option<Vec3>,
    /// How many keepers and robberies there have been: each has a mind of its own.
    count: u32,
}
#[derive(Resource)]
pub struct Staff {
    pub(super) posts: Vec<Post>,
    /// The dealer's empty stands.
    pub(super) sold: [bool; 6],
}
impl Default for Staff {
    fn default() -> Self {
        Staff { posts: SHOPS.iter().map(|_| Post::default()).collect(), sold: [false; 6] }
    }
}

/// Whether the player came all at once: by a cab, a loaded game or a sleep. For a moment then people may simply be there.
#[derive(Default)]
pub(super) struct Arrival {
    at: Vec2,
    hour: f32,
    until: f64,
}
impl Arrival {
    fn sudden(&mut self, at: Vec2, clock: &Clock) -> bool {
        let slept = (0.3..23.9).contains(&(clock.hour - self.hour).rem_euclid(24.0));
        if slept || self.at.distance(at) > 20.0 {
            // The stalls are looked over only twice a second.
            self.until = clock.seconds + 2.0;
        }
        (self.at, self.hour) = (at, clock.hour);
        clock.seconds < self.until
    }
}

/// Whether that is well behind the camera.
pub(super) fn unseen(view: &View, at: Vec2) -> bool {
    let to = at - flat(view.eye);
    to.length() > 4.0 && to.normalize().dot(flat(view.forward).normalize_or_zero()) < 0.4
}

fn seed(shop: usize, count: u32) -> u32 {
    (shop as u32 + 1).wrapping_mul(7_919).wrapping_add(count.wrapping_mul(104_729))
}

/// Keepers come to work while the player is near and the shop is open.
pub(super) fn staff(
    mut commands: Commands,
    mut staff: ResMut<Staff>,
    (clock, town, view, end, stalls): (Res<Clock>, Res<Town>, Res<View>, Res<wants::StoryEnd>, Res<wants::Stalls>),
    player: Query<&Body, With<Player>>,
    owners: Query<(&Owner, Has<Dead>)>,
    mut make: MessageWriter<MakePerson>,
    mut loaded: MessageReader<Restored>,
    mut arrival: Local<Arrival>,
) {
    let Ok(me) = player.single() else { return };
    let sudden = arrival.sudden(flat(me.at), &clock);
    if loaded.read().count() > 0 {
        // What was done to them after that save was not done.
        for post in &mut staff.posts {
            if let Some(keeper) = post.keeper.filter(|k| owners.get(*k).is_ok_and(|(o, dead)| dead && o.0 == OWNER)) {
                commands.entity(keeper).despawn();
                post.keeper = None;
            }
            *post = Post { keeper: post.keeper, count: post.count + 1, ..default() };
        }
    }
    for (i, (shop, post)) in SHOPS.iter().zip(&mut staff.posts).enumerate() {
        let d = shop.counter.distance(flat(me.at));
        let stall = shop.kind.is_stall();
        let open = shop.open(clock.hour) && end.0.shuts(shop.kind).is_none() && (!stall || stalls.0.contains(&shop.id));
        // Nobody appears at a stall in front of the player: one sees it from far away.
        let (near, comes, leaves) = if stall { (18.0, 130.0, 160.0) } else { (0.0, COMES, LEAVES) };
        // Nor vanishes there when it closes.
        let shuts = if stall { 60.0 } else { 25.0 };
        if let Some(keeper) = post.keeper {
            match owners.get(keeper) {
                // Just asked for, core has not made them yet; or gone without us.
                Err(_) => {
                    if commands.get_entity(keeper).is_err() {
                        (post.keeper, post.dead_since) = (None, post.dead_since.or(Some(clock.seconds)));
                    }
                }
                Ok((owner, dead)) => {
                    if dead && post.dead_since.is_none() {
                        post.dead_since = Some(clock.seconds);
                    }
                    let ours = owner.0 == OWNER;
                    let busy = post.stickup.unfinished() && !dead;
                    if d > leaves && !busy || d > TOO_FAR || (!open && d > shuts && !busy && !dead) {
                        if ours {
                            commands.entity(keeper).despawn();
                        }
                        post.keeper = None;
                    }
                }
            }
            continue;
        }
        post.stickup.wait(clock.dt, shop.kind.till());
        if let Some(since) = post.dead_since {
            if clock.seconds - since < MOURNING || d < comes {
                continue;
            }
            *post = Post { count: post.count + 1, stickup: post.stickup.again(), ..default() };
        }
        if open && d < comes && (d >= near || sudden || d > 3.0 && unseen(&view, shop.keeper)) {
            let entity = commands.spawn_empty().id();
            let (at, yaw) = (grounded(&town, shop.keeper), shop.keeper_yaw());
            make.write(MakePerson { entity, owner: OWNER, role: Role::Shopkeeper, seed: seed(i, post.count), at, yaw });
            post.keeper = Some(entity);
        }
    }
}

pub(super) fn stickups(
    mut staff: ResMut<Staff>,
    (clock, town, view, held, end): (Res<Clock>, Res<Town>, Res<View>, Res<Held>, Res<wants::StoryEnd>),
    (mut pressed, mut prompt, mut wallet): (ResMut<Pressed>, ResMut<Prompt>, ResMut<Wallet>),
    player: Query<Hero, With<Player>>,
    mut keepers: Query<(&Body, &mut Act, &mut Walk, Has<Dead>), Without<Player>>,
    mut alarms: MessageReader<Alarm>,
    (mut crimes, mut calls): (MessageWriter<Crime>, MessageWriter<wants::Witnessed>),
    (mut give, mut attack): (MessageWriter<GiveWeapon>, MessageWriter<Attack>),
    mut say: MessageWriter<Say>,
    mut out: Out,
) {
    let Ok((me, body, _, _, seated, down)) = player.single() else { return };
    let shots: Vec<(Vec3, f32)> =
        alarms.read().filter(|a| matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast)).map(|a| (a.at, a.reach.min(20.0))).collect();
    let threat = held.threatens() && seated.is_none() && !down && pressed.focus == Focus::Game;
    for (i, (shop, post)) in SHOPS.iter().zip(&mut staff.posts).enumerate() {
        let Some(keeper) = post.keeper else { continue };
        let Ok((keeper_body, mut act, mut walk, dead)) = keepers.get_mut(keeper) else { continue };
        let distance = shop.counter.distance(flat(body.at));
        if shots.iter().any(|s| s.0.distance(keeper_body.at) < s.1) {
            post.scared_until = clock.seconds + SCARED;
        }
        let chest = keeper_body.at + Vec3::Y * 1.35;
        let eyes = body.at + Vec3::Y * 1.5;
        let clear = |from: Vec3, to: Vec3| {
            let way = to - from;
            let far = way.length();
            far < 0.5 || town.solids.sweep(from, way / far, far, 0.02) > far - 0.3
        };
        if !dead && distance < SEES && clear(chest, eyes) {
            post.seen = Some(body.at);
        }
        // The gun points where the camera looks, so measure from there: at the chest or the head.
        let along = |target: Vec3| view.forward.dot((target - view.eye).normalize_or_zero()) > robbery::AIM;
        let aimed =
            threat && !dead && eyes.distance(chest) < GUN_REACH && (along(chest) || along(chest + Vec3::Y * 0.3)) && clear(eyes, chest);
        let till = shop.kind.till();
        let at_counter = distance < 3.5 && seated.is_none() && !down;
        let robbed = post.stickup.state == State::Robbed;
        let mut grab = false;
        if at_counter && post.stickup.money_left() && (robbed || dead) {
            let text =
                if dead { "E  EMPTY THE TILL".into() } else { format!("E  TAKE THE BAG · {:.0}%", post.stickup.progress(till) * 100.0) };
            prompt.offer(counter::RANK + 2, text.as_str());
            grab = pressed.takes(Action::Interact, &prompt, &text);
        }
        let mind = seed(i, post.count);
        let crime = Crime { kind: CrimeKind::Robbery, by: me, victim: Some(keeper), at: body.at };
        let mut line = |text: &str| {
            say.write(Say { who: shop.name.into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
        };
        for event in post.stickup.tick(Sees { aimed, distance, alive: !dead, grab, dt: clock.dt }, till, mind) {
            match event {
                Event::Started => {
                    crimes.write(crime);
                    post.count += 1;
                    if !dead {
                        line("Don't shoot! Take it, take it all!");
                    }
                }
                Event::Paid(cash) => {
                    wallet.cash = money::pay(wallet.cash, cash);
                    out.note(format!("+{} · {}", money::dollars(cash), shop.name), false);
                    out.play("till", keeper_body.at);
                }
                Event::Draws => {
                    give.write(GiveWeapon { who: keeper, weapon: "shotgun".into(), rounds: 6 });
                    line("Not today!");
                }
                Event::Shoots => {
                    if clear(chest, eyes) && !down {
                        attack.write(Attack { who: keeper, target: body.at + Vec3::Y * 1.2, skill: 0.55 });
                    }
                }
                Event::Call => {
                    let crime = Crime { at: post.seen.unwrap_or(keeper_body.at), ..crime };
                    calls.write(wants::Witnessed { who: keeper, crime, calls_in_seconds: 0.0 });
                }
            }
        }
        if dead {
            continue;
        }
        let to_player = crate::places::facing(flat(keeper_body.at), flat(body.at));
        let rise = ((eyes.y - 0.3 - chest.y) / eyes.distance(chest).max(0.5)).asin();
        let scared = post.scared_until > clock.seconds;
        let near = distance < 5.0 && !end.0.snubs(shop.kind);
        let pose = match post.stickup.state {
            State::Robbed => Act::HandsUp,
            State::Fights => Act::Aim(rise),
            State::Shaken if distance < 16.0 => Act::Cower,
            State::Shaken => Act::CallPhone,
            State::Calm if scared => Act::Cower,
            State::Calm if post.phones_until > clock.seconds => Act::CallPhone,
            State::Calm if near && pressed.focus == Focus::Menu => Act::Talk,
            State::Calm => Act::Move,
        };
        // Weapons play the shot itself; do not cut it short.
        if *act != pose && !matches!(*act, Act::Flinch | Act::Limp | Act::Fire(_) | Act::Reload) {
            *act = pose;
        }
        // Back behind the counter after a push, and an eye on the customer.
        let off = shop.keeper - flat(keeper_body.at);
        let stroll = if off.length() > 0.4 && pose == Act::Move { off.normalize() } else { Vec2::ZERO };
        let face = if near || post.stickup.state != State::Calm { to_player } else { shop.keeper_yaw() };
        *walk = Walk { way: stroll, speed: if stroll == Vec2::ZERO { 0.0 } else { 1.2 }, face: Some(face), jump: false };
    }
}
