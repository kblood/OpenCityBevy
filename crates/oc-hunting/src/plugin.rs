//! Joins the rules to the game: who is near, what the animals' owners tell, the keys, the counter, and the picture.

use crate::{
    bag::hold,
    hunt::{Deed, Hunting, Kept, Kit, Records},
    kinds::GAME,
    law::Law,
    lodge::{self, Places},
    model::Batch,
    tasks::{First, Job, Tasks, Thief},
    trail,
    wants::{Arms, ArmsFull, Burden, Car, Dress, Hero, Hold, HuntingMesh, News, Reported, See, Sign, Told, Walls, Who},
};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    mesh::{Indices, MeshTag, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues, VertexFormat},
    prelude::*,
};
use oc_contract::{Bag as State, *};
use serde_json::{Value, json};

/// The owner of our people and of the counter's menu, and our part of the save.
const US: &str = "hunting";
/// Whom we release to it walks on in the crowd.
const CROWD: &str = "people";
/// Frames of play in a new city until everything in it stands, and ours can look for its place.
const BUILT: u32 = 6;
/// Vehicles farther from the player than this are not looked at.
const CARS_NEAR: f32 = 45.0;
/// Ours who are no longer wanted are gone at once when they are so far away; the others walk off.
const AWAY: f32 = 38.0;
const OUT_OF_SIGHT: f32 = 90.0;

// The vertex format of core's material, by the same ids.
const NORMAL_LAYER: MeshVertexAttribute = MeshVertexAttribute::new("NormalLayer", 7_304_188_201, VertexFormat::Snorm8x4);
const COLOUR_CODE: MeshVertexAttribute = MeshVertexAttribute::new("ColourCode", 7_304_188_202, VertexFormat::Unorm8x4);
/// Takes the baked shadow of the ground.
const TAG: u32 = 0x1000_0000 | 0xffffff;

pub struct HuntingPlugin;
impl Plugin for HuntingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lodge>().init_resource::<Arms>().init_resource::<ArmsFull>().init_resource::<Walls>().init_resource::<Sign>();
        app.init_resource::<Season>().init_resource::<Hunt>();
        app.add_message::<Quarry>().add_message::<DeadGame>().add_message::<Trod>().add_message::<TakeWeapon>().add_message::<Reported>();
        app.add_systems(Startup, make_meshes);
        let there = resource_exists::<Town>;
        // The title and the pause stop `Think`; another game is loaded there, too. What the animals are told is a frame old.
        app.add_systems(Update, (look_up, saves, tell_animals).chain().before(Phase::Think).run_if(there));
        app.add_systems(Update, (settle, think, say).chain().in_set(Phase::Think).run_if(there));
        app.add_systems(Update, (burden, surrender).after(Phase::Think).before(Phase::Move));
        app.add_systems(Update, (hear, press, follow, say).chain().in_set(Phase::React).run_if(there));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
    }
}

/// Somebody of ours, and where they wait.
#[derive(Clone, Copy)]
struct One {
    who: Who,
    entity: Entity,
    post: Vec3,
    yaw: f32,
}

/// The counter's menu, while it is open.
#[derive(Default)]
struct Desk {
    /// The key was pressed: it opens with the next frame.
    wanted: bool,
    open: bool,
    chosen: usize,
    /// How well the player was in the last frame: whoever is hurt has other worries.
    health: f32,
}

#[derive(Resource, Default)]
pub struct Lodge {
    pub hunting: Hunting,
    /// Frames of play since the city is new, until the lodge has looked for its place.
    new: Option<u32>,
    /// A save that was read before.
    kept: Option<Kept>,
    told: Told,
    folk: Vec<One>,
    /// Dead, and still in sight.
    left: Vec<Entity>,
    desk: Desk,
    offered: Option<(String, Deed)>,
    /// How the poacher wants to walk.
    flight: Option<(Vec2, f32, Option<f32>)>,
}

/// Begins anew in another city.
fn look_up(town: Res<Town>, mut lodge: ResMut<Lodge>, mut walls: ResMut<Walls>) {
    if !town.is_changed() {
        return;
    }
    let mut old = std::mem::take(&mut *lodge);
    let kept = old.kept.unwrap_or(old.hunting.keep());
    old.hunting.bag.clear(&mut old.told);
    // Of what was to be said only this still means something.
    old.told.0.retain(|n| matches!(n, News::Taken { .. }));
    old.told.0.extend(old.folk.iter().map(|o| News::Go(o.who)));
    walls.0.clear();
    *lodge = Lodge { new: Some(0), kept: Some(kept), told: old.told, folk: old.folk, left: old.left, ..default() };
}

fn settle(town: Res<Town>, mut lodge: ResMut<Lodge>, mut walls: ResMut<Walls>) {
    let Some(frames) = lodge.new.map(|n| n + 1) else { return };
    lodge.new = (frames < BUILT).then_some(frames);
    if frames < BUILT {
        return;
    }
    let lodge = &mut *lodge;
    lodge.hunting = Hunting::new(Places::find(&town.solids));
    walls.0 = lodge.hunting.places.solids();
    if let Some(kept) = lodge.kept.take() {
        lodge.hunting.load(kept, &mut lodge.told);
    }
}

// ---- saves ----------------------------------------------------------------------------------------------------------------

fn saves(
    mut lodge: ResMut<Lodge>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
) {
    let lodge = lodge.bypass_change_detection();
    if saving.read().count() > 0 {
        parts.0.insert(US.into(), written(&lodge.kept.unwrap_or(lodge.hunting.keep())));
    }
    if restored.read().count() > 0 {
        let kept = parts.0.get(US).map_or_else(Kept::default, read);
        if lodge.new.is_some() {
            lodge.kept = Some(kept);
        } else {
            lodge.hunting.load(kept, &mut lodge.told);
        }
    }
}

fn written(k: &Kept) -> Value {
    let job = k.tasks.on.map(|j| j as u8);
    json!({
        "until": k.law.until, "banned": k.law.banned, "today": k.law.today, "day": k.law.day,
        "call": k.kit.call, "feed": k.kit.feed, "lent": k.kit.lent,
        "best": k.records.best, "sold": k.records.sold, "trophies": k.records.trophies,
        "first": k.tasks.first as u8, "job": job, "done": k.tasks.done, "stag": k.tasks.stag,
    })
}

/// Whatever is missing in a save, or makes no sense, is as in a new game.
fn read(v: &Value) -> Kept {
    let day = |v: &Value| v.as_f64().filter(|d| d.is_finite() && *d >= 0.0);
    let whole = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    let is = |v: &Value| v.as_bool().unwrap_or(false);
    let mut law = Law { until: day(&v["until"]).unwrap_or(0.0), banned: day(&v["banned"]).unwrap_or(0.0), ..Law::default() };
    law.day = whole(&v["day"]);
    law.today = std::array::from_fn(|i| whole(&v["today"][i]));
    let kit = Kit {
        call: is(&v["call"]),
        feed: whole(&v["feed"]).min(crate::shop::MOST_FEED),
        lent: std::array::from_fn(|i| day(&v["lent"][i])),
    };
    let best: [f32; GAME.len()] = std::array::from_fn(|i| day(&v["best"][i]).unwrap_or(0.0).min(5_000.0) as f32);
    let records = Records { best, sold: whole(&v["sold"]), trophies: (whole(&v["trophies"]) & 0x7f) as u8 };
    let first = [First::Unasked, First::Weapon, First::Wait, First::Bring, First::Done][whole(&v["first"]).min(4) as usize];
    // What lay about is not in the save: the first one has to be shot again.
    let first = if first == First::Bring { First::Wait } else { first };
    let on = v["job"].as_u64().and_then(|j| [Job::Boar, Job::Poacher].get(j as usize).copied());
    let done = std::array::from_fn(|i| day(&v["done"][i]));
    Kept { law, kit, records, tasks: Tasks { first, on, done, stag: is(&v["stag"]), ..Tasks::default() } }
}

// ---- who is there ---------------------------------------------------------------------------------------------------------

type PersonRow = (Entity, &'static Body, &'static Act, &'static Owner, Has<Player>, Has<Dead>, Has<Seated>);

/// Everything one looks at.
#[derive(SystemParam)]
struct Around<'w, 's> {
    town: Res<'w, Town>,
    clock: Res<'w, Clock>,
    view: Res<'w, View>,
    weather: Option<Res<'w, Weather>>,
    wallet: Option<Res<'w, Wallet>>,
    wanted: Option<Res<'w, Wanted>>,
    held: Option<Res<'w, Held>>,
    arms: Res<'w, Arms>,
    full: Res<'w, ArmsFull>,
    me: Query<'w, 's, PersonRow, (With<Player>, With<Person>)>,
    people: Query<'w, 's, PersonRow, (With<Person>, Without<Player>)>,
    cars: Query<'w, 's, (Entity, &'static Body, &'static Vehicle)>,
}

/// A look at it all.
struct Sight {
    me: Option<Entity>,
    hero: Option<Hero>,
    cars: Vec<Car>,
    folk: [Option<Vec3>; 2],
}

impl Around<'_, '_> {
    fn look(&self, folk: &[One], hunting: &Hunting, focus: Focus, low: bool) -> Sight {
        let thief = hunting.thief();
        let me = self.me.single().ok();
        let hero = me.filter(|p| !p.5).map(|(_, body, act, _, _, _, seated)| {
            let held = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp | Act::GetIn | Act::GetOut);
            let busy = held || self.full.0 || focus != Focus::Game;
            Hero { at: body.at, velocity: body.velocity, yaw: body.yaw, on_foot: !seated, low, busy }
        });
        let near = |at: Vec3| hero.is_some_and(|h| h.at.distance_squared(at) < CARS_NEAR * CARS_NEAR);
        // What has game in it is looked at wherever it goes.
        let cars = self.cars.iter().filter(|c| near(c.1.at) || hunting.bag.rides(c.0.to_bits())).map(|(id, body, car)| {
            // Twice a frame for every car near is too often for all the words looked for in its name, while there is nothing to load.
            let hold = if hunting.bag.all.is_empty() { Hold::default() } else { hold(&car.model, body.half) };
            Car { id: id.to_bits(), at: body.at, yaw: body.yaw, velocity: body.velocity, half: body.half, hold }
        });
        let mut there = [None; 2];
        for one in folk {
            if let Ok((_, body, act, owner, _, false, false)) = self.people.get(one.entity) {
                let gives_up = one.who == Who::Poacher && thief == Some(Thief::Caught) && *act == Act::HandsUp;
                let hurt = matches!(act, Act::Limp | Act::Flinch | Act::Cower | Act::HandsUp | Act::Cuffed);
                if (!hurt || gives_up) && owner.0 == US {
                    there[one.who as usize] = Some(body.at);
                }
            }
        }
        Sight { me: me.map(|p| p.0), hero, cars: cars.collect(), folk: there }
    }

    fn see<'a>(&'a self, sight: &'a Sight) -> See<'a> {
        let air = self.weather.as_ref().map_or_else(Weather::default, |w| **w);
        See {
            solids: &self.town.solids,
            hero: sight.hero,
            cars: &sight.cars,
            eye: self.view.eye,
            forward: self.view.forward,
            day: self.clock.day,
            hour: self.clock.hour,
            seconds: self.clock.seconds,
            dt: self.clock.dt,
            wind: air.wind,
            rain: air.rain,
            cash: self.wallet.as_ref().map_or(0, |w| w.funds()),
            held: self.held.as_ref().map_or("", |h| &h.weapon),
            arms: self.arms.0.as_deref(),
            stars: self.wanted.as_ref().map_or(0, |w| w.stars),
            folk: sight.folk,
        }
    }
}

// ---- thinking -------------------------------------------------------------------------------------------------------------

/// What may be shot and how the hunter smells, written only when it is something else than before.
fn tell_animals(
    near: Around,
    pressed: Res<Pressed>,
    lodge: Res<Lodge>,
    mut season: ResMut<Season>,
    mut hunt: ResMut<Hunt>,
    mut sign: ResMut<Sign>,
) {
    let hunting = &lodge.hunting;
    let sight = near.look(&lodge.folk, hunting, pressed.focus, pressed.is(Action::Crouch));
    let s = near.see(&sight);
    let open = hunting.season(&s);
    if season.0 != open {
        season.0 = open;
    }
    let feel = hunting.feel(&s);
    let lures = || hunting.baits.iter().map(|b| Lure { kinds: b.kinds, at: b.at, reach: b.reach });
    let special = || hunting.special(&s).into_iter().map(|(kind, id, scale, at)| Special { kind, id, scale, at });
    let same = hunt.shown == feel.shown
        && hunt.scent.distance_squared(feel.scent) < 0.25
        && (feel.scent == Vec2::ZERO) == (hunt.scent == Vec2::ZERO)
        && hunt.lures.iter().copied().eq(lures())
        && hunt.special.iter().copied().eq(special());
    if !same {
        *hunt = Hunt { scent: feel.scent, shown: feel.shown, lures: lures().collect(), special: special().collect() };
    }
    sign.set_if_neq(Sign(hunting.sign(&s)));
}

fn think(
    near: Around,
    mut lodge: ResMut<Lodge>,
    mut pressed: ResMut<Pressed>,
    (mut prompt, mut blips, mut menu): (ResMut<Prompt>, ResMut<Blips>, ResMut<Menu>),
    (mut setbacks, mut reported): (MessageReader<Setback>, MessageReader<Reported>),
    health: Query<&Health, With<Player>>,
    mut walks: Query<&mut Walk, (With<Person>, Without<Player>)>,
) {
    let Lodge { hunting, told, folk, desk, offered, flight, new, .. } = &mut *lodge;
    *offered = None;
    if new.is_some() {
        setbacks.clear();
        reported.clear();
        return;
    }
    let sight = near.look(folk, hunting, pressed.focus, pressed.is(Action::Crouch));
    let s = near.see(&sight);
    for back in setbacks.read() {
        hunting.tasks.send_off(told);
        desk.wanted = false;
        if back.arrested {
            hunting.arrested(told);
        }
    }
    for r in reported.read() {
        hunting.reported(r.began, &s, told);
    }
    *flight = hunting.advance(&s, told);
    counter(hunting, desk, &s, health.single().map_or(0.0, |h| h.now), &mut pressed, &mut menu, told);

    // The hunter waits behind the counter and looks at whoever comes; the poacher does as they like.
    for one in folk.iter() {
        let (Some(at), Ok(mut walk)) = (sight.folk[one.who as usize], walks.get_mut(one.entity)) else { continue };
        let to = Vec2::new(one.post.x - at.x, one.post.z - at.z);
        *walk = match (one.who, *flight) {
            (Who::Poacher, Some((way, speed, face))) => Walk { way, speed, face: face.or((speed == 0.0).then_some(one.yaw)), jump: false },
            (Who::Hunter, _) if to.length() > 0.5 => Walk { way: to.normalize(), speed: 1.4, face: None, jump: false },
            _ => {
                let hero = sight.hero.map(|h| h.at - at).filter(|to| to.length() < 9.0);
                Walk { way: Vec2::ZERO, speed: 0.0, face: Some(hero.map_or(one.yaw, |to| to.x.atan2(to.z))), jump: false }
            }
        };
    }

    for (key, at) in hunting.marks(&s) {
        if blips.0.get(key).map(|b| b.at) == at {
            continue;
        }
        if let Some(at) = at {
            let job = key.ends_with("job");
            blips.0.insert(key.into(), Blip { at, icon: if job { BlipIcon::Goal } else { BlipIcon::Shop }, far: job });
        } else {
            blips.0.remove(key);
        }
    }
    if let Some((rank, text, deed)) = hunting.offer(&s) {
        *offered = Some((text.clone(), deed));
        prompt.offer(rank, text);
    }
}

/// The counter's menu: opens, follows the keys, and closes.
fn counter(hunting: &mut Hunting, desk: &mut Desk, s: &See, health: f32, pressed: &mut Pressed, menu: &mut ResMut<Menu>, told: &mut Told) {
    let hurt = health < desk.health - 0.5;
    desk.health = health;
    if std::mem::take(&mut desk.wanted) && !desk.open && menu.owner.is_empty() && pressed.focus == Focus::Game && s.hero.is_some() {
        (desk.open, desk.chosen, pressed.focus) = (true, 0, Focus::Menu);
        // The press that opened it chooses nothing.
        pressed.just.clear();
    }
    if !desk.open {
        return;
    }
    let mut rows = hunting.counter(s);
    let gone = menu.owner != US && !menu.owner.is_empty();
    if gone || hurt || s.hero.is_none() || s.stars > 0 || pressed.now(Action::Back) {
        desk.open = false;
        if menu.owner == US {
            **menu = Menu::default();
        }
        if !gone && pressed.focus == Focus::Menu {
            pressed.focus = Focus::Game;
        }
        pressed.just.clear();
        return;
    }
    if pressed.focus != Focus::Menu {
        return;
    }
    let n = rows.len();
    desk.chosen = desk.chosen.min(n - 1);
    let steps = i32::from(pressed.now(Action::Down)) - i32::from(pressed.now(Action::Up));
    let was = rows[desk.chosen].row;
    if steps != 0 {
        desk.chosen = (desk.chosen as i32 + steps).rem_euclid(n as i32) as usize;
        told.sound("click", s.eye, 0.5);
    } else if pressed.now(Action::Accept) {
        let done = hunting.choose(was, s, told);
        told.sound(if done { "accept" } else { "denied" }, s.eye, 0.6);
        rows = hunting.counter(s);
        // The list may be another one now: stay on the same row if it is still there.
        desk.chosen = rows.iter().position(|r| r.row == was).unwrap_or(desk.chosen.min(rows.len() - 1));
    }
    if steps != 0 || pressed.now(Action::Accept) {
        pressed.just.clear();
    }
    let note = rows[desk.chosen].note.clone();
    let rows = rows.into_iter().map(|l| MenuRow { text: l.text, right: l.right, greyed: l.greyed }).collect();
    **menu = Menu { owner: US.into(), title: "Hunters' Lodge".into(), rows, chosen: desk.chosen, note, beside: false };
}

/// Whoever drags a deer is slow, and has no hand free.
fn burden(mut commands: Commands, lodge: Res<Lodge>, mut me: Query<(Entity, &mut Walk, Has<Burden>), With<Player>>) {
    let Ok((entity, mut walk, burdened)) = me.single_mut() else { return };
    let pace = lodge.hunting.bag.pace();
    if let Some(most) = pace {
        (walk.speed, walk.jump) = (walk.speed.min(most), false);
    }
    if pace.is_some() && !burdened {
        commands.entity(entity).try_insert(Burden);
    } else if pace.is_none() && burdened {
        commands.entity(entity).try_remove::<Burden>();
    }
}

/// A poacher who is caught stands there with their hands up.
fn surrender(lodge: Res<Lodge>, mut acts: Query<&mut Act, (With<Person>, Without<Player>)>) {
    if lodge.hunting.thief() != Some(Thief::Caught) {
        return;
    }
    for one in lodge.folk.iter().filter(|o| o.who == Who::Poacher) {
        if let Ok(mut act) = acts.get_mut(one.entity)
            && *act == Act::Move
        {
            *act = Act::HandsUp;
        }
    }
}

// ---- after everybody has moved ----------------------------------------------------------------------------------------------

/// What the animals' owners tell.
fn hear(near: Around, mut lodge: ResMut<Lodge>, mut quarry: MessageReader<Quarry>, mut trod: MessageReader<Trod>) {
    if quarry.is_empty() && trod.is_empty() {
        return;
    }
    let Lodge { hunting, told, folk, .. } = &mut *lodge;
    let sight = near.look(folk, hunting, Focus::Game, false);
    let s = near.see(&sight);
    for t in trod.read() {
        hunting.trail.tread(t.kind, t.at, t.yaw, t.hurt, t.age);
    }
    // What others kill is theirs.
    for q in quarry.read().filter(|q| q.by.is_some() && q.by == sight.me) {
        match q.state {
            State::Hit => hunting.hit(q.kind, q.id, q.at, &s, told),
            State::Dead => hunting.fell(q.kind, q.id, q.size, q.at, &s, told),
            State::Taken => {}
        }
    }
}

/// The key does what the prompt says, if that is still ours; it is held to drag.
fn press(near: Around, pressed: Res<Pressed>, prompt: Res<Prompt>, mut lodge: ResMut<Lodge>) {
    let dragging = lodge.hunting.bag.dragged().is_some();
    let acts = pressed.focus == Focus::Game && pressed.now(Action::Interact);
    let lures = pressed.focus == Focus::Game && pressed.now(Action::Block);
    let lets_go = dragging && !(pressed.focus == Focus::Game && pressed.is(Action::Interact));
    if !(acts || lures || lets_go) {
        return;
    }
    let Lodge { hunting, told, folk, desk, offered, .. } = &mut *lodge;
    let sight = near.look(folk, hunting, pressed.focus, pressed.is(Action::Crouch));
    let s = near.see(&sight);
    if lets_go {
        hunting.let_go(&s, told);
    } else if acts
        && !dragging
        && let Some((_, deed)) = offered.take().filter(|o| o.0 == prompt.text)
    {
        desk.wanted = hunting.act(deed, &s, told);
    }
    if lures && !dragging {
        hunting.lure(&s, told);
    }
}

/// Dead game goes where it is dragged, carried or driven.
fn follow(near: Around, mut lodge: ResMut<Lodge>) {
    if lodge.hunting.bag.all.is_empty() {
        return;
    }
    let Lodge { hunting, told, folk, .. } = &mut *lodge;
    let sight = near.look(folk, hunting, Focus::Game, false);
    let s = near.see(&sight);
    // In a wreck nothing is left of it.
    let there = |id: u64| Entity::try_from_bits(id).is_some_and(|e| near.cars.get(e).is_ok_and(|c| c.2.shape > 0.0));
    if hunting.bag.car_gone(there, told) > 0 {
        told.tell("The car is gone, and the game with it.");
    }
    if let Some(kind) = hunting.bag.follow(&s, told).first() {
        told.tell(format!("The ranger found your {kind} and gave it to the soup kitchen."));
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    notices: MessageWriter<'w, Notice>,
    says: MessageWriter<'w, Say>,
    sounds: MessageWriter<'w, PlaySound>,
    pays: MessageWriter<'w, Pay>,
    crimes: MessageWriter<'w, Crime>,
    gives: MessageWriter<'w, GiveWeapon>,
    takes: MessageWriter<'w, TakeWeapon>,
    hauls: MessageWriter<'w, DeadGame>,
    quarry: MessageWriter<'w, Quarry>,
    moves: MessageWriter<'w, Teleport>,
    make: MessageWriter<'w, MakePerson>,
    release: MessageWriter<'w, Release>,
}

/// Passes on what the rules want.
fn say(
    mut commands: Commands,
    mut lodge: ResMut<Lodge>,
    view: Res<View>,
    people: Query<(&Body, &Owner, Has<Dead>), With<Person>>,
    player: Query<Entity, With<Player>>,
    mut out: Out,
) {
    if lodge.told.0.is_empty() && lodge.left.is_empty() {
        return;
    }
    let Lodge { told, folk, left, .. } = &mut *lodge;
    let me = player.single().ok();
    for news in told.0.drain(..) {
        match news {
            News::Tell(text) => _ = out.notices.write(Notice { text, big: false, answer: false }),
            News::Reply(text) => _ = out.notices.write(Notice { text, big: false, answer: true }),
            News::Speak { who, text } => {
                let who = if who == Who::Hunter { "Old Marten" } else { "Poacher" };
                out.says.write(Say { who: who.into(), text, seconds: 4.5, kind: Spoken::Mission });
            }
            News::Sound { name, at, volume } => {
                out.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch: 1.0 });
            }
            News::Pay { amount, why } => _ = out.pays.write(Pay { amount, why: why.into() }),
            News::Haul { kind, id, at, yaw, hidden } => _ = out.hauls.write(DeadGame { kind, id, at, yaw, hidden }),
            News::Taken { kind, id, at } => {
                out.quarry.write(Quarry { kind, id, size: 0.0, at, by: me, state: State::Taken });
            }
            News::Come { who, seed, at, yaw } => {
                let entity = commands.spawn(Dress(who)).id();
                out.make.write(MakePerson { entity, owner: US, role: Role::Civilian, seed, at, yaw });
                folk.push(One { who, entity, post: at, yaw });
            }
            News::Go(who) => {
                for one in folk.iter().filter(|o| o.who == who) {
                    match people.get(one.entity) {
                        // Whom somebody else has taken stays with them.
                        Ok((_, owner, _)) if owner.0 != US => {}
                        Ok((_, _, true)) => left.push(one.entity),
                        Ok((body, _, _)) if body.at.distance(view.eye) < AWAY => {
                            out.release.write(Release { entity: one.entity, to: CROWD });
                        }
                        _ => {
                            if let Ok(mut e) = commands.get_entity(one.entity) {
                                e.try_despawn();
                            }
                        }
                    }
                }
                folk.retain(|o| o.who != who);
            }
            // All else is done to the player.
            News::Crime(at) => {
                if let Some(by) = me {
                    out.crimes.write(Crime { kind: CrimeKind::Damage, by, victim: None, at });
                }
            }
            News::Give { weapon, rounds } => {
                if let Some(who) = me {
                    out.gives.write(GiveWeapon { who, weapon: weapon.into(), rounds });
                }
            }
            News::TakeBack(weapon) => {
                if let Some(who) = me {
                    out.takes.write(TakeWeapon { who, weapon });
                }
            }
            News::Place { at, yaw } => {
                if let Some(who) = me {
                    out.moves.write(Teleport { who, at, yaw });
                }
            }
        }
    }
    left.retain(|e| {
        let Ok((body, owner, _)) = people.get(*e) else { return false };
        let away = body.at.distance(view.eye) > OUT_OF_SIGHT;
        if away
            && owner.0 == US
            && let Ok(mut e) = commands.get_entity(*e)
        {
            e.try_despawn();
        }
        !away
    });
}

// ---- the picture ------------------------------------------------------------------------------------------------------------

/// One for what stands and lies, which seldom changes, and one for what flies.
fn make_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    for layer in 0..2 {
        let mesh = Mesh3d(meshes.add(mesh_of(Batch::default())));
        let look = (MeshTag::new(TAG), NoFrustumCulling, Transform::IDENTITY, Visibility::Visible);
        commands.spawn((HuntingMesh, Layer(layer), mesh, look));
    }
}
#[derive(Component, Clone, Copy)]
struct Layer(usize);

fn mesh_of(mut b: Batch) -> Mesh {
    if b.indices.is_empty() {
        // The renderer wants something: one triangle without a size.
        b.positions = vec![[0.0, -100.0, 0.0]; 3];
        (b.normals, b.uvs, b.colours, b.indices) = (vec![[0, 127, 0, 0]; 3], vec![[0.0; 2]; 3], vec![[0; 4]; 3], vec![0, 1, 2]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.positions)
        .with_inserted_attribute(NORMAL_LAYER, VertexAttributeValues::Snorm8x4(b.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uvs)
        .with_inserted_attribute(COLOUR_CODE, VertexAttributeValues::Unorm8x4(b.colours))
        .with_inserted_indices(Indices::U32(b.indices))
}

/// What [`show`] keeps from frame to frame.
#[derive(Default)]
struct Drawn {
    shapes: (lodge::Shapes, trail::Shapes),
    look: [i32; 5],
    /// Vertices of the last pictures.
    room: [usize; 2],
}

fn show(
    (near, lodge, filming): (Around, Res<Lodge>, Option<Res<Filming>>),
    layers: Query<(&Layer, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Drawn>,
) {
    // What flies would hang still in the picture of a sequence.
    let leaves_out = filming.is_some_and(|f| f.hides(false));
    let hunting = &lodge.hunting;
    let look = hunting.look(near.view.eye, near.clock.seconds);
    let drawn = &mut *drawn;
    for (layer, on) in &layers {
        let mut batch = Batch::with_room(drawn.room[layer.0]);
        if layer.0 == 0 {
            if look == drawn.look {
                continue;
            }
            drawn.look = look;
            hunting.draw(&drawn.shapes, near.view.eye, &mut batch);
        } else {
            if !leaves_out {
                let sight = near.look(&[], hunting, Focus::Game, false);
                hunting.draw_air(&drawn.shapes.1, &near.see(&sight), &mut batch);
            }
            if batch.indices.is_empty() && drawn.room[1] == 0 {
                continue;
            }
        }
        drawn.room[layer.0] = batch.positions.len();
        _ = meshes.insert(&on.0, mesh_of(batch));
    }
}

#[cfg(test)]
mod tests;
