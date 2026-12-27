//! Doors in a wreck, bottles that drift ashore, the echo sounder of the player's boat, and the noises of old iron.

use super::*;
use crate::{
    boat::{ahead, left},
    cleft::{self, DOORS, Echo, FREIGHTER, MESSAGES, SWINGS},
    deep::WRECKS,
};

/// How far open each door is, from 0 to 1. Whoever loads a game finds those they opened open.
#[derive(Resource, Default)]
pub(super) struct Doors(pub [f32; DOORS.len()]);

/// Over what lies beside a door.
const FIRST: u8 = RANK + 3;

pub(super) fn doors(
    (mut pressed, clock): (ResMut<Pressed>, Res<Clock>),
    me: Me,
    (mut dive, mut doors, mut prompt): (ResMut<Dive>, ResMut<Doors>, ResMut<Prompt>),
    mut sound: MessageWriter<PlaySound>,
) {
    for (k, open) in doors.0.iter_mut().enumerate() {
        let goal = if dive.opened(k) { 1.0 } else { 0.0 };
        // A new game shuts them at once.
        *open = if goal < *open { goal } else { (*open + clock.dt / SWINGS).min(goal) };
    }
    let Some(body) = me.single().ok().filter(|m| m.3.is_some_and(|s| s.way == Way::Under)).map(|m| m.1) else { return };
    let Some(k) = cleft::door_at(body.at).filter(|k| !dive.opened(*k)) else { return };
    let door = &DOORS[k];
    if !dive.unlocks(k, clock.day) {
        prompt.offer(FIRST, "LOCKED · THE KEY MUST BE ON BOARD");
        return;
    }
    let line = format!("E  {} THE {}", if door.key.is_some() { "UNLOCK" } else { "FORCE" }, door.name);
    prompt.offer(FIRST, line.as_str());
    if [line.as_str(), AIR_HINT].iter().any(|l| pressed.takes(Action::Interact, &prompt, l)) {
        dive.opens(k);
        sound.write(PlaySound { name: "hull_groan".into(), at: Some(door.middle()), volume: 1.0, pitch: 1.25 });
        sound.write(PlaySound { name: "metal_medium".into(), at: Some(door.middle()), volume: 0.6, pitch: 0.6 });
    }
}

/// Now and then a big wreck gives a groan, for whoever is near it below.
pub(super) fn groans(clock: Res<Clock>, me: Me, mut wait: Local<f32>, mut sound: MessageWriter<PlaySound>) {
    let below = me.single().ok().filter(|m| m.3.is_some_and(|s| s.way == Way::Under)).map(|m| m.1.at);
    let near = below.and_then(|at| [FREIGHTER, 5, 0].into_iter().find(|k| WRECKS[*k].at.distance(flat(at)) < WRECKS[*k].what.room() + 6.0));
    let Some(k) = near else { return };
    *wait -= clock.dt;
    if *wait <= 0.0 {
        let own = |n: u32| deep::any(IVec2::new(clock.seconds as i32, k as i32), n);
        *wait = 9.0 + 12.0 * own(96);
        let at = WRECKS[k].place(Vec3::new(0.0, 2.0, 16.0 * (own(97) - 0.5)));
        sound.write(PlaySound { name: "hull_groan".into(), at: Some(at), volume: 0.55, pitch: 0.75 + 0.3 * own(98) });
    }
}

/// Where today's bottle floats now, waves and all.
pub(super) fn afloat(dive: &Dive, sea: &Sea, day: u32) -> Option<Vec3> {
    let p = dive.bottle(day)?;
    Some(Vec3::new(p.x, sea.surface(p)?.height, p.y))
}

pub(super) fn bottles(
    (mut pressed, clock, sea): (ResMut<Pressed>, Res<Clock>, Res<Sea>),
    me: Query<(Entity, &Body, &Act, Option<&Swimmer>), (With<Player>, Without<Dead>, Without<Seated>)>,
    (mut dive, mut prompt, mut commands): (ResMut<Dive>, ResMut<Prompt>, Commands),
    (mut notice, mut sound): (MessageWriter<Notice>, MessageWriter<PlaySound>),
) {
    let Ok((who, body, act, swims)) = me.single() else { return };
    if pressed.focus != Focus::Game || !matches!(act, Act::Move) || swims.is_some_and(|s| s.way != Way::Surface) {
        return;
    }
    let Some(at) = afloat(&dive, &sea, clock.day).filter(|at| flat(*at - body.at).length() < 1.7 && (at.y - body.at.y).abs() < 2.2) else {
        return;
    };
    let line = "E  PICK UP THE BOTTLE";
    prompt.offer(FIRST, line);
    if pressed.takes(Action::Interact, &prompt, line) {
        let k = dive.uncorks(clock.day);
        notice.write(Notice { text: MESSAGES[k].into(), big: false, answer: true });
        notice.write(Notice { text: "A CROSS IS ON YOUR MAP · IT LIES ON THE BED".into(), big: false, answer: false });
        sound.write(PlaySound { name: "treasure".into(), at: Some(at), volume: 0.6, pitch: 1.1 });
        if swims.is_none() {
            commands.entity(who).try_insert(Pastime::Take);
        }
    }
}

/// What the sounder of the boat shows that the player steers, and how long until it is heard again.
#[derive(Resource, Default)]
pub(super) struct Sounds {
    pub echo: Option<Echo>,
    wait: f32,
}

pub(super) fn sound_out(
    clock: Res<Clock>,
    (yard, boats, me): (Res<Yard>, Query<(&Craft, &Vehicle)>, Me),
    (mut dive, mut sounds): (ResMut<Dive>, ResMut<Sounds>),
    (mut notice, mut sound): (MessageWriter<Notice>, MessageWriter<PlaySound>),
) {
    let at = me.single().ok().filter(|_| dive.has(Gear::Sounder)).and_then(|(who, _, seated, _)| {
        let (craft, vehicle) = boats.get(seated?.car).ok()?;
        // It needs current from an engine.
        let drive = yard.0[craft.kind].model.drive;
        (vehicle.seats[0] == Some(who) && !matches!(drive, Drive::Oars | Drive::Sail) && !craft.boat.sunk).then_some(craft.boat.at)
    });
    let Some(at) = at.filter(|at| still(flat(*at)) == Some(water::SEA)) else {
        sounds.echo = None;
        return;
    };
    let echo = cleft::echo(&dive, flat(at), clock.day);
    sounds.wait -= clock.dt;
    if sounds.wait <= 0.0 {
        sounds.wait = cleft::pause(echo.far.map(|f| f.0));
        let near = echo.far.is_some();
        sound.write(PlaySound {
            name: "sonar".into(),
            at: None,
            volume: if near { 0.5 } else { 0.25 },
            pitch: if near { 1.12 } else { 1.0 },
        });
    }
    if let Some(k) = echo.over.filter(|k| !dive.knows(*k)) {
        dive.learns(k);
        let w = &WRECKS[k];
        let text = format!("{} · {} M · ON YOUR MAP", w.name.split(',').next().unwrap_or(w.name).to_uppercase(), echo.deep as u16);
        notice.write(Notice { text, big: false, answer: true });
    }
    sounds.echo = Some(echo);
}

/// The way to something as the skipper would say it.
pub(super) fn bearing(yaw: f32, way: Vec2) -> &'static str {
    let (on, side) = (way.dot(ahead(yaw)), way.dot(left(yaw)));
    match () {
        _ if on.abs() > side.abs() && on > 0.0 => "AHEAD",
        _ if on.abs() > side.abs() => "BEHIND",
        _ if side > 0.0 => "LEFT",
        _ => "RIGHT",
    }
}
