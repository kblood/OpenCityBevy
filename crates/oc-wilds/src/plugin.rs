//! Joins the wilds to the game: who and what is there while the player is near, signs, talk, and the stairs of the lighthouse.

use crate::{
    flat,
    people::{BOATS, COUNTRY, LOCALS, Trade},
    places::{SIGNS, STAIRS},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// Owner of the people and boats out here.
pub const OWNER: &str = "wilds";
/// People and boats come when the player is nearer than this, out of sight behind the haze, and go beyond the second distance.
const COMES: f32 = 230.0;
const GOES: f32 = 330.0;
/// Nobody sees anything appear farther away than this.
const UNSEEN: f32 = 60.0;
/// Nobody moves so far from one look to the next: a game was loaded, or the player was set down somewhere else.
const LEAP: f32 = 120.0;
/// A boat this near to a berth lies in it.
const BERTH: f32 = 8.0;
/// Shops use 5, aircraft and boats over 20.
const RANK: u8 = 8;

pub struct WildsPlugin;
impl Plugin for WildsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wilds>().add_systems(Update, (keep, prompts).chain().in_set(Phase::Think).run_if(resource_exists::<Town>));
    }
}

#[derive(Resource, Default)]
pub struct Wilds {
    wait: f32,
    open: bool,
    /// Where the player was at the last look.
    last: Option<Vec2>,
    pub people: [Option<Entity>; LOCALS.len()],
    pub boats: [Option<Entity>; BOATS.len()],
    /// Which line each says next.
    said: [usize; LOCALS.len()],
    /// Which parts of the country the player has seen in this game.
    seen: [bool; COUNTRY.len()],
}

/// Once a second: sets down who is missing while the player is near, and clears away what is far behind.
fn keep(
    clock: Res<Clock>,
    mut wilds: ResMut<Wilds>,
    mut blips: ResMut<Blips>,
    me: Query<&Body, With<Player>>,
    boats: Query<(&Body, &Vehicle, &Owner)>,
    people: Query<&Body, With<Person>>,
    mut commands: Commands,
    mut person: MessageWriter<MakePerson>,
    mut boat: MessageWriter<MakeCar>,
    mut notice: MessageWriter<Notice>,
) {
    wilds.wait -= clock.dt;
    let Some(me) = me.iter().next().map(|b| flat(b.at)).filter(|_| wilds.wait <= 0.0) else { return };
    wilds.wait = 1.0;
    if !std::mem::replace(&mut wilds.open, true) {
        for (key, i) in [("wilds/bait", 0), ("wilds/bar", 1)] {
            blips.0.insert(key.into(), Blip { at: LOCALS[i].at, icon: BlipIcon::Shop, far: false });
        }
    }
    // Who has just arrived finds everybody at their place.
    let fresh = wilds.last.replace(me).is_none_or(|l| l.distance(me) > LEAP);
    let comes = |gap: f32| gap < COMES && (fresh || gap >= UNSEEN);
    for (i, l) in LOCALS.iter().enumerate() {
        let gap = flat(l.at).distance(me);
        match wilds.people[i].filter(|e| commands.get_entity(*e).is_ok()) {
            None if comes(gap) => {
                let entity = commands.spawn_empty().id();
                let role = if l.trade == Trade::Talk { Role::Civilian } else { Role::Shopkeeper };
                person.write(MakePerson { entity, owner: OWNER, role, seed: l.seed, at: l.at, yaw: l.yaw });
                wilds.people[i] = Some(entity);
            }
            Some(e) if gap > GOES && people.get(e).is_ok_and(|b| flat(b.at).distance(me) > COMES) => {
                commands.entity(e).try_despawn();
                wilds.people[i] = None;
            }
            now => wilds.people[i] = now,
        }
    }
    for (i, (model, at, yaw, paint)) in BOATS.into_iter().enumerate() {
        let gap = flat(at).distance(me);
        match wilds.boats[i].filter(|e| commands.get_entity(*e).is_ok()) {
            // One that was hired and saved lies there already, and belongs to the water.
            None if comes(gap) && boats.iter().all(|(b, ..)| flat(b.at).distance(flat(at)) > BERTH) => {
                let entity = commands.spawn_empty().id();
                let (model, keeper, motion) = (model.into(), Keeper::Civilian, Motion::Free);
                boat.write(MakeCar { entity, owner: OWNER, model, paint, keeper, at, yaw, motion });
                wilds.boats[i] = Some(entity);
            }
            // Wherever the player left it: once it is far behind, it lies at its place again.
            Some(e)
                if boats.get(e).is_ok_and(|(b, v, o)| {
                    flat(b.at).distance(me) > GOES && o.0 == OWNER && v.keeper != Keeper::Story && v.seats.iter().all(Option::is_none)
                }) =>
            {
                commands.entity(e).try_despawn();
                wilds.boats[i] = None;
            }
            now => wilds.boats[i] = now,
        }
    }
    for (i, (name, at, reach)) in COUNTRY.into_iter().enumerate() {
        if !wilds.seen[i] && Vec2::from_array(at).distance(me) < reach {
            wilds.seen[i] = true;
            notice.write(Notice { text: name.into(), big: false, answer: false });
        }
    }
}

#[derive(SystemParam)]
struct Tell<'w> {
    say: MessageWriter<'w, Say>,
    notice: MessageWriter<'w, Notice>,
    pay: MessageWriter<'w, Pay>,
    sound: MessageWriter<'w, PlaySound>,
    teleport: MessageWriter<'w, Teleport>,
}
impl Tell<'_> {
    fn play(&mut self, name: &str, at: Vec3) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume: 0.8, pitch: 1.0 });
    }
}

fn prompts(
    (mut pressed, wallet): (ResMut<Pressed>, Res<Wallet>),
    mut wilds: ResMut<Wilds>,
    mut prompt: ResMut<Prompt>,
    mut me: Query<(Entity, &Body, &mut Health), (With<Player>, Without<Seated>, Without<Dead>)>,
    people: Query<&Body, (With<Person>, Without<Dead>, Without<Player>)>,
    mut boats: Query<(&Body, &mut Vehicle), (Without<Person>, Without<Player>)>,
    mut tell: Tell,
) {
    let Ok((who, body, mut health)) = me.single_mut() else { return };
    // In the city this is all it costs.
    let at = body.at;
    if pressed.focus != Focus::Game || at.x < 750.0 && at.z > -600.0 {
        return;
    }
    let near = LOCALS.iter().enumerate().find(|(i, _)| {
        let them = wilds.people[*i].and_then(|e| people.get(e).ok());
        them.is_some_and(|b| b.at.distance(at) < 2.9)
    });
    if let Some((i, l)) = near {
        let text = match l.trade {
            Trade::Talk => format!("E  TALK TO {}", l.name.to_uppercase()),
            Trade::Food(name, price, _) => format!("E  {name}, ${price}"),
            Trade::Boat(price) => format!("E  HIRE THE AIRBOAT, ${price}"),
        };
        prompt.offer(RANK, text.as_str());
        if !pressed.takes(Action::Interact, &prompt, &text) {
            return;
        }
        let line = l.lines[wilds.said[i] % l.lines.len()];
        wilds.said[i] += 1;
        let mut text = line;
        match l.trade {
            Trade::Talk => {}
            Trade::Food(_, price, _) | Trade::Boat(price) if wallet.funds() < price => {
                text = "Come back with money. Money keeps better than fish."
            }
            Trade::Food(name, price, gives) => {
                health.now = (health.now + gives).min(health.full);
                tell.pay.write(Pay { amount: -price, why: name.to_lowercase() });
                tell.play("cash", at);
            }
            Trade::Boat(price) => {
                let (_, berth, ..) = BOATS[0];
                let yours = boats.iter().any(|(b, v)| v.keeper == Keeper::Player && b.at.distance(berth) < BERTH);
                match wilds.boats[0].and_then(|e| boats.get_mut(e).ok()) {
                    Some((_, v)) if v.keeper == Keeper::Player => text = "She's yours already. Try the loud end.",
                    None if yours => text = "She's yours already. Try the loud end.",
                    Some((b, mut v)) if b.at.distance(berth) < 20.0 => {
                        v.keeper = Keeper::Player;
                        tell.pay.write(Pay { amount: -price, why: "airboat".into() });
                        tell.play("cash", at);
                    }
                    _ => text = "She's out. She comes back when she's hungry.",
                }
            }
        }
        tell.say.write(Say { who: l.name.into(), text: text.into(), seconds: 4.5, kind: Spoken::Street });
        return;
    }
    if let Some(s) = SIGNS.iter().find(|s| s.at.distance(flat(at)) < 2.4) {
        prompt.offer(RANK, "E  READ THE SIGN");
        if pressed.takes(Action::Interact, &prompt, "E  READ THE SIGN") {
            tell.notice.write(Notice { text: s.text.into(), big: false, answer: true });
        }
        return;
    }
    let ways = [(STAIRS.foot, STAIRS.head, "E  UP TO THE LIGHT"), (STAIRS.head, STAIRS.foot, "E  DOWN THE STAIRS")];
    if let Some((_, to, text)) = ways.into_iter().find(|w| w.0.distance(at) < 1.6) {
        prompt.offer(RANK, text);
        if pressed.takes(Action::Interact, &prompt, text) {
            tell.teleport.write(Teleport { who, at: to, yaw: STAIRS.yaw });
            tell.play("door", to);
        }
    }
}
