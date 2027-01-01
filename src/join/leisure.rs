//! Joins the places for fun: a running game's camera, the hands on its things and its help on the screen, and the shapes of those
//! things. The places themselves are built in [`super::solids`] and [`super::shapes`], and their lamps lit in `stage`.

use super::{air, citylife, shapes::dress, water};
use crate::{
    core::Between,
    game::Game,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    mesh::MeshTag,
    prelude::*,
};
use oc_air::wants::Look as Wish;
use oc_citylife::{shapes::gear, wants::Gear};
use oc_combat::wants::{HandsFull, TurnView, Wields};
use oc_contract::{Body, Clock, Notice, Phase, PlaySound, Player, Seated};
use oc_economy::{
    plugin::Holdings,
    shops::{Kind as ShopKind, SHOPS, Shop},
    wants as economy,
};
use oc_figures::wants as figures;
use oc_hideouts::wants::{self as hideouts, Carries};
use oc_hud::wants::{Bar, Bars, Drawing, GameCard, SetMarker};
use oc_leisure::{
    courier::{self, Door},
    fish, golf, hoops,
    lights::Lamp,
    plugin::Leisure,
    pool, range,
    wants::{AppShut, Arms, Doors, Errand, Grip, Hips, Laden, MarkMap, OnPhone, OpenApp, Parcel, Partner, Playing, Prop},
};
use oc_missions::wants::{AppOpened, BackToPhone, PhoneApp, PhoneApps};
use oc_sealife::{body, kinds::Kind};
use oc_water::wants::Swimmer;
use std::{
    collections::HashMap,
    f32::consts::{PI, TAU},
};

pub struct LeisureJoin;
impl Plugin for LeisureJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (hands, partner, fresh, shut, parcels).in_set(Between::Begin))
            // The camera writes its own rows first.
            .add_systems(Update, row.after(Between::Begin).before(Phase::Think))
            .add_systems(Update, (opened, store, mark, parcel).in_set(Between::Answer))
            .add_systems(Update, (camera.after(air::camera), aboard.after(water::figures)).in_set(Phase::Move))
            .add_systems(Update, (turn, card, errand).in_set(Phase::React))
            .add_systems(Update, draw.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// What the fish on the hook look like: a body of the sea's life, and a colour over it.
const FISH: [(Kind, u32); fish::SPECIES.len()] = {
    use Kind::*;
    const OWN: u32 = 0xff_ffff;
    [
        (Herring, OWN),
        (Mackerel, OWN),
        (Flounder, OWN),
        (Garfish, OWN),
        (Cod, OWN),
        (Bass, OWN),
        (Eel, OWN),
        (Tuna, OWN),
        (Perch, OWN),
        (Roach, OWN),
        (Pike, OWN),
        (Carp, OWN),
        // The rare ones: sturgeon, sea trout, turbot, catfish, golden trout, halibut, swordfish.
        (Barracuda, 0xb8b0a0),
        (Bass, 0xf0e4d0),
        (Flounder, 0xd8c8a8),
        (Moray, 0x787c70),
        (Roach, 0xffd040),
        (Flounder, 0xa8b0a0),
        (Tuna, 0xc8d0e8),
        (Lobster, OWN),
        (Crab, OWN),
    ]
};

// ---- fish at home, and on the phone ---------------------------------------------------------------------------------------

/// Our app on the phone.
const APP: &str = "fishing";

fn fresh(leisure: Res<Leisure>, mut fresh: ResMut<economy::FreshFood>) {
    if leisure.is_changed() {
        fresh.set_if_neq(economy::FreshFood(leisure.book.food()));
    }
}
/// Their fish go into the fridge.
fn store(
    mut asked: MessageReader<economy::StoreFood>,
    (mut leisure, mut holdings): (ResMut<Leisure>, ResMut<Holdings>),
    (mut notice, mut sound): (MessageWriter<Notice>, MessageWriter<PlaySound>),
) {
    for economy::StoreFood { room } in asked.read() {
        let had = leisure.book.basket.len();
        let meals = leisure.book.cook(*room);
        if meals == 0 {
            continue;
        }
        holdings.0.meals += meals;
        let gone = had - leisure.book.basket.len();
        notice.write(Notice { text: format!("{gone} fish in the fridge: {meals} meals"), big: false, answer: true });
        sound.write(PlaySound { name: "menu-yes".into(), at: None, volume: 0.6, pitch: 1.0 });
    }
}

fn row(ours: Res<OnPhone>, mut phone: ResMut<PhoneApps>) {
    let there = phone.0.iter().position(|a| a.id == APP);
    let Some((n, of)) = ours.0 else {
        if let Some(i) = there {
            phone.0.remove(i);
        }
        return;
    };
    let right = format!("{n} of {of}");
    match there {
        Some(i) if phone.0[i].right == right => {}
        Some(i) => phone.0[i].right = right,
        None => {
            let note = "What bites now and where, what is wanted today, and your pots".into();
            phone.0.push(PhoneApp { id: APP.into(), name: "Fishing".into(), right, note, why: None });
        }
    }
}
fn opened(mut opened: MessageReader<AppOpened>, mut open: MessageWriter<OpenApp>) {
    open.write_batch(opened.read().filter(|o| o.id == APP).map(|_| OpenApp));
}
fn shut(mut shut: MessageReader<AppShut>, mut back: MessageWriter<BackToPhone>) {
    back.write_batch(shut.read().map(|_| BackToPhone { id: APP.into() }));
}
fn mark(mut asked: MessageReader<MarkMap>, mut marker: MessageWriter<SetMarker>) {
    marker.write_batch(asked.read().map(|m| SetMarker(Some(m.0))));
}

/// The parcel's name among the hideouts' boxes.
const PARCEL: &str = "courier parcel";

/// Which shops take a parcel, and whether it is in the player's arms.
fn parcels(clock: Res<Clock>, boxes: Res<hideouts::Boxes>, mut arms: ResMut<Arms>, mut doors: ResMut<Doors>, mut last: Local<Option<u32>>) {
    if boxes.is_changed() {
        arms.set_if_neq(Arms(boxes.carried.as_ref().map(|c| c.0 == PARCEL)));
    }
    if last.replace(clock.hour as u32) != Some(clock.hour as u32) {
        doors.set_if_neq(Doors(takers(clock.hour)));
    }
}
/// The shops in houses with a counter, still open for some hours. No bank: nobody carries a box into one unasked.
fn takers(hour: f32) -> Vec<Door> {
    let sells = |k: ShopKind| {
        use ShopKind::*;
        !k.is_stall() && !matches!(k, Bank | Dealer | TowLot | Broker)
    };
    let open = |s: &&Shop| sells(s.kind) && s.open(hour) && s.open((hour + courier::OPEN) % 24.0);
    SHOPS.iter().filter(open).map(|s| Door { name: s.name.into(), at: s.counter }).collect()
}
fn parcel(mut asked: MessageReader<Parcel>, mut haul: MessageWriter<hideouts::Haul>) {
    haul.write_batch(asked.read().map(|p| match p {
        Parcel::New => hideouts::Haul::New { car: None, name: PARCEL.into(), worth: 0 },
        Parcel::Handed => hideouts::Haul::Handed,
    }));
}
/// Behind the bars of everybody else.
const TIME: &str = "z-parcel";
fn errand(errand: Res<Errand>, mut bars: ResMut<Bars>) {
    if !errand.is_changed() {
        return;
    }
    match &errand.0 {
        Some((text, fill, good)) => _ = bars.0.insert(TIME, Bar { text: text.clone(), fill: *fill, good: *good }),
        None => _ = bars.0.remove(TIME),
    }
}

/// Our bar among the others of the HUD; the first by name is shown.
const BAR: &str = "a-leisure";

type Me = (
    Entity,
    Option<&'static Wields>,
    Option<&'static figures::Wields>,
    Option<&'static figures::Holds>,
    Has<HandsFull>,
    Has<Swimmer>,
    Has<Carries>,
    Has<Seated>,
);

/// Whoever plays has put the weapon away, and may hold one of the game's instead, which is only seen, or its rod, ball or club.
/// Whoever has their arms full already cannot begin.
fn hands(mut commands: Commands, playing: Res<Playing>, player: Query<Me, With<Player>>, mut laden: ResMut<Laden>, mut lent: Local<bool>) {
    let Ok((me, own, shown, holds, full, swims, carries, seated)) = player.single() else { return };
    laden.set_if_neq(Laden(carries || full && !*lent));
    if !playing.on && !*lent {
        return;
    }
    let mut e = commands.entity(me);
    if playing.on && !seated {
        *lent = true;
        let new = playing.hands.map(|g| figures::Holds { hands: g.at, fists: g.fists, bent: g.bent });
        match new {
            Some(new) if holds != Some(&new) => _ = e.try_insert(new),
            None if holds.is_some() => _ = e.try_remove::<figures::Holds>(),
            _ => {}
        }
        if !full {
            e.try_insert(HandsFull);
        }
        if shown.is_none_or(|w| w.0 != playing.tool) {
            e.try_insert(figures::Wields(playing.tool));
        }
    } else if std::mem::take(&mut *lent) {
        if !swims && !carries {
            e.try_remove::<HandsFull>();
        }
        e.try_remove::<figures::Holds>();
        e.try_insert(figures::Wields(own.map_or("", |w| w.0)));
    }
}

/// Whoever plays beside the player holds their cue as the player does.
fn partner(mut commands: Commands, partner: Res<Partner>, mut last: Local<Partner>) {
    if *partner == *last {
        return;
    }
    if let Some((old, _)) = last.0.filter(|(old, _)| partner.0.is_none_or(|p| p.0 != *old))
        && let Ok(mut e) = commands.get_entity(old)
    {
        e.try_remove::<(figures::Holds, HandsFull)>();
    }
    if let Some((who, g)) = partner.0
        && let Ok(mut e) = commands.get_entity(who)
    {
        e.try_insert((figures::Holds { hands: g.at, fists: g.fists, bent: g.bent }, HandsFull));
    }
    *last = *partner;
}

/// Who fishes out of a boat lets go of wheel, oars or sheet, and turns on the seat to where the line goes.
fn aboard(playing: Res<Playing>, mut hips: ResMut<Hips>, mut rider: Query<(&Body, &mut figures::Rides), (With<Player>, With<Seated>)>) {
    let Ok((body, mut rides)) = rider.single_mut() else { return };
    hips.set_if_neq(Hips(rides.seat.y - body.at.y));
    if let Some(grip) = playing.hands {
        *rides = turned(&rides, body.at, &grip);
    }
}
fn turned(rides: &figures::Rides, feet: Vec3, grip: &Grip) -> figures::Rides {
    let ahead = rides.turn * Vec3::Z;
    let by = (grip.yaw - ahead.x.atan2(ahead.z) + PI).rem_euclid(TAU) - PI;
    let hands = grip.at.map(|p| feet + Quat::from_rotation_y(grip.yaw) * p);
    // On a saddle one stays astride as long as the arms reach.
    if rides.pose == figures::Perch::Astride && by.abs() < 0.7 {
        return figures::Rides { hands, ..*rides };
    }
    let round = Quat::from_rotation_y(by);
    let pose = if rides.pose == figures::Perch::Stand { rides.pose } else { figures::Perch::Sit };
    let feet = rides.feet.map(|f| rides.seat + round * (f - rides.seat));
    figures::Rides { pose, seat: rides.seat, turn: round * rides.turn, hands, feet, torso_lean: 0.05 }
}

/// The aircraft's camera has been set just before, to nothing on the ground; so ours ends with its game.
fn camera(playing: Res<Playing>, game: Option<ResMut<Game>>) {
    let Some(mut game) = game.filter(|_| playing.on) else { return };
    // In a boat the view would swing back over the bow as soon as nobody turns it.
    game.eye.idle = 0.0;
    if let Some(c) = playing.camera {
        // The way it looks now is the way it shall look: nothing eases back.
        let (yaw, pitch) = (game.eye.yaw, game.eye.pitch);
        game.flight = Some(Wish { anchor: c.anchor, yaw, pitch, back: c.back, fov: c.fov, roll: 0.0 });
    }
}

fn turn(playing: Res<Playing>, mut turns: MessageWriter<TurnView>) {
    if playing.on && playing.turn != Vec2::ZERO {
        turns.write(TurnView { yaw: playing.turn.x, pitch: playing.turn.y });
    }
}

pub(crate) fn card(playing: Res<Playing>, mut card: ResMut<GameCard>, mut bars: ResMut<Bars>) {
    if !playing.is_changed() {
        return;
    }
    match playing.bar {
        Some((text, fill, good)) => _ = bars.0.insert(BAR, Bar { text: text.into(), fill, good }),
        None if bars.0.contains_key(BAR) => _ = bars.0.remove(BAR),
        None => {}
    }
    let picture = playing.picture.as_ref();
    card.set_if_neq(GameCard {
        title: playing.title.clone(),
        text: playing.text.clone(),
        hint: playing.hint.clone(),
        cross: playing.cross,
        picture: picture.map(|p| Drawing { width: p.width, height: p.height, count: p.count, dots: p.dots.clone() }),
        ..default()
    });
}

// ---- shapes -------------------------------------------------------------------------------------------------------------

fn draw(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    new: Query<(Entity, &Prop), Added<Prop>>,
    mut known: Local<HashMap<String, Drawn>>,
) {
    for (e, prop) in &new {
        let tint = if let Prop::Fish(n) = prop { FISH[*n as usize % FISH.len()].1 } else { 0xff_ffff };
        let drawn = known.entry(format!("{prop:?}")).or_insert_with(|| dress(&stage, &mut meshes, shape(*prop)));
        commands.entity(e).try_insert((drawn.clone(), NoFrustumCulling, MeshTag::new(TAG_TINT | tint)));
    }
}

fn plain(hex: u32) -> Paint {
    Paint::new(hex, Layer::Plain)
}

/// A ball of `bands` rings, each with a colour of its own; a middle band of another colour shows how it rolls.
fn ball(out: &mut Builder, middle: Vec3, r: f32, sides: usize, colours: [u32; 5]) {
    let ring = |i: usize| {
        let a = (i as f32 / colours.len() as f32 - 0.5) * std::f32::consts::PI;
        (a.cos() * r, a.sin() * r)
    };
    for (i, hex) in colours.into_iter().enumerate() {
        let ((low, foot), (high, top)) = (ring(i), ring(i + 1));
        // The ends come to a point, but never to nothing.
        out.cone(middle + Vec3::Y * foot, low.max(0.002), high.max(0.002), top - foot, sides, 0.0, plain(hex), false);
    }
}

fn shape(prop: Prop) -> (Mesh, Aabb) {
    // The same as the others on the courts have.
    match prop {
        Prop::Racket => return citylife::mesh(&gear(Gear::Racket)),
        Prop::TennisBall => return citylife::mesh(&gear(Gear::TennisBall)),
        _ => {}
    }
    let mut out = Builder::default();
    // A bar along +z, one metre long.
    let bar = |out: &mut Builder, thick: f32, from: f32, to: f32, paint: Paint| {
        out.block(Vec3::Z * (from + to) / 2.0, Vec3::new(thick, thick, to - from), paint);
    };
    match prop {
        Prop::Basketball => {
            const ORANGE: u32 = 0xd8702c;
            ball(&mut out, Vec3::ZERO, hoops::BALL, 10, [ORANGE, 0xc8622a, 0x3a2418, ORANGE, 0xc8622a]);
        }
        // Twice its size, or it would be less than a dot of the picture.
        Prop::GolfBall => ball(&mut out, Vec3::Y * golf::BALL * 0.4, golf::BALL * 1.4, 8, [0xf4f2ea; 5]),
        Prop::TheirBall => ball(&mut out, Vec3::Y * golf::BALL * 0.4, golf::BALL * 1.4, 8, [0xf08a2a; 5]),
        Prop::Target => {
            let middle = Vec3::Y * range::RINGS[2].0;
            out.block(middle - Vec3::Z * 0.02, Vec3::new(0.66, 0.62, 0.02), plain(0x5a4a38));
            let hexes = [0xe8e4d8, 0x2f6fa8, 0xc83a2c];
            for (i, hex) in hexes.into_iter().enumerate() {
                disc(&mut out, middle + Vec3::Z * (0.002 + 0.006 * i as f32), range::RINGS[2 - i].0, plain(hex));
            }
        }
        Prop::Lamp(lamp) => {
            let hex = match lamp {
                Lamp::Off => 0x3a3630,
                Lamp::On => 0xffd23a,
                Lamp::Right => 0x4ae06a,
                Lamp::Wrong => 0xff3a2a,
            };
            let paint = if lamp == Lamp::Off { plain(hex) } else { plain(hex).code(LAMP) };
            out.block(Vec3::Z * -0.05, Vec3::new(0.26, 0.26, 0.06), plain(0x1c1a18));
            disc(&mut out, Vec3::ZERO, 0.1, paint);
            // On a stick beside the board, which falls back freely.
            out.block(Vec3::new(0.0, -0.95, -0.09), Vec3::new(0.05, 1.9, 0.04), plain(0x2a2826));
        }
        Prop::Hole => disc(&mut out, Vec3::ZERO, 0.022, plain(0x101010)),
        Prop::Sails => {
            for i in 0..4 {
                let turned = Mat3::from_rotation_z(i as f32 * TAU / 4.0);
                let mut part = |at: Vec3, half: Vec3, hex: u32| out.cuboid(turned * at, half, turned, 0x3f, plain(hex), plain(hex));
                part(Vec3::new(0.0, -0.975, 0.0), Vec3::new(0.04, 0.975, 0.03), 0x4a3a2c);
                part(Vec3::new(0.16, -1.2, 0.01), Vec3::new(0.2, 0.74, 0.012), 0xe8e4d8);
                part(Vec3::new(0.16, -1.2, 0.024), Vec3::new(0.2, 0.05, 0.006), 0xb8402f);
            }
            out.block(Vec3::Z * 0.04, Vec3::new(0.24, 0.24, 0.14), plain(0x4a3a2c));
        }
        Prop::Screen(n) => {
            let glow = |hex: u32| plain(hex).code(LAMP);
            let mut part = |x: f32, y: f32, w: f32, h: f32, hex: u32| {
                out.block(Vec3::new(x, y, 0.012), Vec3::new(w, h, 0.01), glow(hex));
            };
            match n {
                // The lighthouse, its beam and a ship.
                0 => {
                    part(0.0, -0.03, 0.04, 0.12, 0xe8e4d6);
                    part(0.14, 0.05, 0.24, 0.05, 0xffec8c);
                    part(0.24, 0.0, 0.05, 0.03, 0xc8543c);
                }
                // The boat before a gate, between the quays.
                1 => {
                    part(-0.28, 0.0, 0.05, 0.4, 0x605c60);
                    part(0.28, 0.0, 0.05, 0.4, 0x605c60);
                    part(0.0, -0.1, 0.05, 0.1, 0xf4c43c);
                    part(-0.1, 0.06, 0.04, 0.05, 0xe23a2c);
                    part(0.12, 0.06, 0.04, 0.05, 0x3cc85a);
                }
                // Two roofs, a lamp and somebody over the gap.
                2 => {
                    part(-0.18, -0.12, 0.24, 0.16, 0xaa5846);
                    part(0.2, -0.15, 0.2, 0.1, 0x606c8c);
                    part(0.02, 0.04, 0.035, 0.08, 0xce3c3c);
                    part(0.13, 0.1, 0.03, 0.04, 0xffec8c);
                }
                _ => {
                    part(0.0, -0.17, 0.6, 0.07, 0x1c4028);
                    for (x, y) in [(-0.2, 0.08), (-0.06, -0.04), (0.1, 0.12), (0.2, -0.02)] {
                        part(x, y, 0.03, 0.03, 0xfff482);
                    }
                }
            }
            let back = [0x1c2e52, 0x1a4e76, 0x6e4660, 0x0c1430][n as usize % 4];
            out.block(Vec3::ZERO, Vec3::new(0.62, 0.42, 0.02), glow(back));
        }
        Prop::Float => {
            out.cone(Vec3::Y * -0.05, 0.02, 0.05, 0.05, 6, 0.0, plain(0xf0ede4), false);
            out.cone(Vec3::ZERO, 0.05, 0.015, 0.07, 6, 0.0, plain(0xd8402c), true);
            out.cone(Vec3::Y * 0.07, 0.008, 0.008, 0.07, 4, 0.0, plain(0xf0c040), true);
        }
        Prop::Rod => {
            bar(&mut out, 0.036, -0.1, 0.16, plain(0x2a2420));
            bar(&mut out, 0.026, 0.16, 0.6, plain(0x9a6a38));
            bar(&mut out, 0.02, 0.6, 1.0, plain(0xc89a58));
            out.block(Vec3::new(0.0, -0.05, 0.1), Vec3::new(0.06, 0.07, 0.03), plain(0xa8acb0));
        }
        Prop::Line => bar(&mut out, 1.0, 0.0, 1.0, plain(0xe8ecec)),
        Prop::Club => {
            bar(&mut out, 0.03, 0.0, 0.25, plain(0x1c1c20));
            bar(&mut out, 0.016, 0.25, 1.0, plain(0xb8bcc0));
            out.block(Vec3::new(0.0, 0.0, 0.99), Vec3::new(0.13, 0.04, 0.03), plain(0x8c9298));
        }
        Prop::Spot => {
            for i in 0..8 {
                let turned = Mat3::from_rotation_y(i as f32 * TAU / 8.0);
                let glow = plain(0xffd860).code(LAMP);
                out.cuboid(turned * Vec3::new(0.0, 0.03, 0.42), Vec3::new(0.11, 0.012, 0.035), turned, 0x3f, glow, glow);
            }
        }
        Prop::PoolBall(n) => {
            const COLOURS: [u32; 7] = [0xe8b820, 0x2048a8, 0xc82c22, 0x5a2a80, 0xe07020, 0x1c7040, 0x7c2024];
            const IVORY: u32 = 0xf2eee0;
            let own = |n: u8| COLOURS[(n as usize + 6) % 7];
            let rings = match n {
                0 => [IVORY; 5],
                8 => [0x141416; 5],
                1..=7 => [own(n); 5],
                _ => [IVORY, own(n - 8), own(n - 8), own(n - 8), IVORY],
            };
            ball(&mut out, Vec3::ZERO, pool::BALL, 10, rings);
        }
        Prop::Cue => {
            bar(&mut out, 0.034, 0.0, 0.3, plain(0x2a1c18));
            bar(&mut out, 0.027, 0.3, 0.62, plain(0xc89a58));
            bar(&mut out, 0.02, 0.62, 0.985, plain(0xd8b070));
            bar(&mut out, 0.02, 0.985, 1.0, plain(0x3060a0));
        }
        Prop::DartBoard => {
            use oc_leisure::{darts::*, font};
            const RED: u32 = 0xb8302a;
            const GREEN: u32 = 0x2f7a48;
            let at = |r: f32, turn: f32| {
                let (s, c) = (turn * TAU / 20.0).sin_cos();
                Vec3::new(s * r, c * r, 0.004)
            };
            let mut ring = |k: f32, (low, high): (f32, f32), hex: u32| {
                let [a, b, c, d] = [at(low, k - 0.5), at(high, k - 0.5), at(high, k + 0.5), at(low, k + 0.5)];
                out.triangle([a, c, b], [Vec2::ZERO; 3], plain(hex));
                out.triangle([a, d, c], [Vec2::ZERO; 3], plain(hex));
            };
            let edge = RINGS[5] * 1.3;
            for k in 0..20 {
                let (field, thin) = if k % 2 == 0 { (0x1c1a1c, RED) } else { (0xe4d8b4, GREEN) };
                let k = k as f32;
                ring(k, (RINGS[1], RINGS[2]), field);
                ring(k, (RINGS[2], RINGS[3]), thin);
                ring(k, (RINGS[3], RINGS[4]), field);
                ring(k, (RINGS[4], RINGS[5]), thin);
                ring(k, (RINGS[5], edge), 0x141214);
                ring(k, (RINGS[0], RINGS[1]), GREEN);
                ring(k, (0.0005, RINGS[0]), RED);
            }
            const DOT: f32 = 0.0062;
            for (k, n) in ORDER.into_iter().enumerate() {
                let (text, middle) = (n.to_string(), at(RINGS[5] * 1.15, k as f32));
                let left = middle.x - font::width(&text) as f32 * DOT / 2.0;
                for (column, row, long) in font::runs(&text) {
                    let middle = Vec3::new(left + (column as f32 + long as f32 / 2.0) * DOT, middle.y + (2.0 - row as f32) * DOT, 0.006);
                    out.block(middle, Vec3::new(long as f32 * DOT, DOT, 0.002), plain(0xe8e4d8));
                }
            }
            out.block(Vec3::Z * -0.008, Vec3::new(edge * 1.5, edge * 1.5, 0.016), plain(0x141214));
        }
        Prop::Disc(side) => {
            let (hex, rim) = if side == 0 { (0xe8b83a, 0xc08a20) } else { (0xc83a32, 0x8e241e) };
            // Eight sides of a flat drum, with a ring on both faces.
            for k in 0..4 {
                let round = Mat3::from_rotation_z(k as f32 * TAU / 8.0);
                out.cuboid(Vec3::ZERO, Vec3::new(0.035, 0.0145, 0.012), round, 0x3f, plain(rim), plain(rim));
            }
            for z in [0.013, -0.013] {
                let k = if z > 0.0 { 1.0 } else { -1.0 };
                for i in 0..12 {
                    let at = |i: usize| {
                        let (s, c) = (i as f32 * TAU / 12.0).sin_cos();
                        Vec3::new(c * 0.027, s * 0.027 * k, z)
                    };
                    out.triangle([Vec3::Z * z, at(i), at(i + 1)], [Vec2::ZERO; 3], plain(hex));
                }
            }
        }
        Prop::Mark => {
            // Four bars lying flat, just outside a card (0.11 by 0.155 m): bright, so that the pointed card is never in doubt.
            let (hex, bar, reach) = (0xf2d04a, 0.011, Vec3::new(0.055 + 0.0055, 0.0, 0.0775 + 0.0055));
            for (sx, sz) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                let (x, z) = (sx * reach.x, sz * reach.z);
                let size = if sx == 0.0 { Vec3::new(0.11 + 2.0 * bar, 0.002, bar) } else { Vec3::new(bar, 0.002, 0.155 + 2.0 * bar) };
                out.block(Vec3::new(x, 0.003, z), size, plain(hex));
            }
        }
        Prop::Card(n) => {
            use oc_leisure::{
                font,
                tables::{rank, suit},
            };
            const HALF: Vec3 = Vec3::new(0.055, 0.0012, 0.0775);
            /// Hearts, diamonds, spades and clubs, seven dots wide.
            const SUITS: [[u8; 7]; 4] = [
                [0b0110110, 0b1111111, 0b1111111, 0b0111110, 0b0011100, 0b0001000, 0],
                [0b0001000, 0b0011100, 0b0111110, 0b1111111, 0b0111110, 0b0011100, 0b0001000],
                [0b0001000, 0b0011100, 0b0111110, 0b1111111, 0b1111111, 0b0001000, 0b0011100],
                [0b0011100, 0b0011100, 0b1101011, 0b1111111, 0b1101011, 0b0001000, 0b0011100],
            ];
            out.block(Vec3::ZERO, HALF * 2.0, plain(0xf2eee2));
            // Its back lies below. Layers nearer than this to each other flicker at arm's length.
            out.block(Vec3::Y * -0.0027, Vec3::new(0.098, 0.003, 0.143), plain(0x2a4a86));
            out.block(Vec3::Y * -0.0057, Vec3::new(0.07, 0.003, 0.115), plain(0x6f8cc0));
            out.block(Vec3::Y * -0.0087, Vec3::new(0.046, 0.003, 0.09), plain(0x2a4a86));
            let ink = plain(if suit(n) < 2 { 0xb82a28 } else { 0x1c1c22 });
            let text = match rank(n) {
                11 => "J".to_owned(),
                12 => "Q".into(),
                13 => "K".into(),
                14 => "A".into(),
                r => r.to_string(),
            };
            let mut dots = |x: f32, z: f32, long: f32, dot: f32| {
                out.block(Vec3::new(x, 0.0027, z), Vec3::new(long * dot, 0.003, dot), ink);
            };
            const DOT: f32 = 0.0098;
            let left = -(font::width(&text) as f32) * DOT / 2.0;
            for (column, row, long) in font::runs(&text) {
                dots(left + (column as f32 + long as f32 / 2.0) * DOT, -0.058 + row as f32 * DOT, long as f32, DOT);
            }
            const SMALL: f32 = 0.0078;
            for (row, line) in SUITS[suit(n) as usize].into_iter().enumerate() {
                for column in (0..7).filter(|c| line >> (6 - c) & 1 == 1) {
                    dots((column as f32 - 3.0) * SMALL, 0.014 + row as f32 * SMALL, 1.0, SMALL);
                }
            }
        }
        Prop::Dart => {
            bar(&mut out, 0.004, -0.05, 0.0, plain(0xc8ccd0));
            bar(&mut out, 0.012, -0.11, -0.05, plain(0xb08a3c));
            bar(&mut out, 0.006, -0.15, -0.11, plain(0x202024));
            for wide in [Vec3::new(0.05, 0.002, 0.05), Vec3::new(0.002, 0.05, 0.05)] {
                out.block(Vec3::Z * -0.17, wide, plain(0xd83c30));
            }
        }
        Prop::Buoy => {
            let (orange, white) = (0xe8602c, 0xf0ede4);
            ball(&mut out, Vec3::Y * 0.02, 0.26, 8, [orange, orange, white, orange, orange]);
            out.block(Vec3::Y * 0.62, Vec3::new(0.035, 0.8, 0.035), plain(0x3a3430));
            out.block(Vec3::new(0.0, 0.9, 0.17), Vec3::new(0.015, 0.22, 0.32), plain(orange));
        }
        Prop::Pot => {
            let (wood, rope) = (plain(0x9a7448), plain(0x4c7a68));
            for x in [-0.34f32, 0.34] {
                for y in [0.02f32, 0.4] {
                    out.block(Vec3::new(x, y, 0.0), Vec3::new(0.04, 0.04, 0.5), wood);
                }
                for z in [-0.23f32, 0.23] {
                    out.block(Vec3::new(x, 0.21, z), Vec3::new(0.04, 0.36, 0.04), wood);
                }
            }
            for z in [-0.23f32, -0.08, 0.08, 0.23] {
                out.block(Vec3::new(0.0, 0.02, z), Vec3::new(0.72, 0.03, 0.05), wood);
            }
            for z in [-0.23f32, 0.23] {
                out.block(Vec3::new(0.0, 0.4, z), Vec3::new(0.72, 0.04, 0.04), wood);
                // The net between the slats.
                for i in 1..6 {
                    out.block(Vec3::new(-0.34 + 0.113 * i as f32, 0.21, z), Vec3::new(0.012, 0.36, 0.012), rope);
                }
                for y in [0.13f32, 0.25] {
                    out.block(Vec3::new(0.0, y, z), Vec3::new(0.68, 0.012, 0.012), rope);
                }
            }
        }
        Prop::Fish(n) => {
            for f in body::shape(FISH[n as usize % FISH.len()].0, body::Detail::Near) {
                let [r, g, b, _] = f.colour;
                let paint = plain(u32::from_be_bytes([0, r, g, b]));
                let [p, q, s, t] = f.at;
                out.triangle([p, q, s], [Vec2::ZERO; 3], paint);
                if s.distance(t) > 1e-4 {
                    out.triangle([p, s, t], [Vec2::ZERO; 3], paint);
                }
            }
            if fish::SPECIES[n as usize % FISH.len()].name == "Swordfish" {
                out.block(Vec3::Z * 0.64, Vec3::new(0.018, 0.008, 0.32), plain(0x3a4658));
            }
        }
        // They have been made above.
        Prop::Mug(side) => {
            use oc_leisure::mugs::{MUG, TALL};
            let (body, band) = if side == 0 { (0xe8b83a, 0xf4ecd8) } else { (0xb8443a, 0xf4ecd8) };
            out.cone(Vec3::ZERO, MUG * 0.92, MUG, TALL * 0.3, 10, 0.0, plain(body), false);
            out.cone(Vec3::Y * TALL * 0.3, MUG, MUG, TALL * 0.25, 10, 0.0, plain(band), false);
            out.cone(Vec3::Y * TALL * 0.55, MUG, MUG, TALL * 0.45, 10, 0.0, plain(body), false);
            // What is in it, a little under the rim.
            out.cone(Vec3::Y * (TALL - 0.012), MUG * 0.9, MUG * 0.9, 0.006, 10, 0.0, plain(0x6a3a1c), true);
            for (y, long) in [(0.028, 0.03), (0.082, 0.03)] {
                out.block(Vec3::new(MUG + long / 2.0 - 0.004, y, 0.0), Vec3::new(long, 0.012, 0.014), plain(body));
            }
            out.block(Vec3::new(MUG + 0.024, 0.055, 0.0), Vec3::new(0.012, 0.066, 0.014), plain(body));
        }
        Prop::Racket | Prop::TennisBall => {}
        Prop::Guide => {
            for i in 0..5 {
                let from = 0.12 + 0.18 * i as f32;
                bar(&mut out, 0.022, from, from + 0.1, plain(0xffd860).code(LAMP));
            }
        }
    }
    out.finish()
}

/// A round of eight corners that looks along +z.
fn disc(out: &mut Builder, middle: Vec3, r: f32, paint: Paint) {
    let on = |i: usize| {
        let (s, c) = ((i as f32 + 0.5) * TAU / 8.0).sin_cos();
        middle + Vec3::new(c * r, s * r, 0.0)
    };
    for i in 0..8 {
        out.triangle([middle, on(i), on(i + 1)], [Vec2::ZERO; 3], paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_have_the_size_their_game_thinks() {
        let size = |p: Prop| {
            let (_, b) = shape(p);
            (Vec3::from(b.center), Vec3::from(b.half_extents) * 2.0)
        };
        for p in [Prop::Line, Prop::Guide, Prop::Club, Prop::Rod, Prop::Cue] {
            let (middle, long) = size(p);
            let end = middle.z + long.z / 2.0;
            assert!((0.9..=1.01).contains(&end) && middle.z - long.z / 2.0 > -0.15, "{p:?} ends at {end}");
        }
        for (n, (kind, _)) in FISH.iter().enumerate() {
            let (middle, all) = size(Prop::Fish(n as u8));
            // A crab is wider than long.
            assert!((0.9..1.4).contains(&all.max_element()) && middle.z.abs() < 0.2, "{}: {middle} {all}", fish::SPECIES[n].name);
            assert!((12..19).contains(&n) || fish::SPECIES[n].name.to_lowercase() == kind.title());
        }
        let (middle, board) = size(Prop::Target);
        assert!((middle.y - 0.31).abs() < 0.01 && (board.y - 0.62).abs() < 0.03, "{middle} {board}");
        let (_, sails) = size(Prop::Sails);
        assert!((sails.y - 3.9).abs() < 0.05);
        assert!((size(Prop::Basketball).1.y - 2.0 * hoops::BALL).abs() < 0.01);
    }

    #[test]
    fn who_fishes_from_a_boat_turns_on_the_seat() {
        let deck = Vec3::new(5.0, -1.8, 3.0);
        let old = figures::Rides {
            pose: figures::Perch::Row,
            seat: deck + Vec3::Y * 0.45,
            turn: Quat::from_rotation_y(0.4),
            hands: [Vec3::ZERO; 2],
            feet: [0.15f32, -0.15].map(|x| deck + Quat::from_rotation_y(0.4) * Vec3::new(x, 0.0, 0.6)),
            torso_lean: 0.3,
        };
        let grip = |yaw| Grip { at: [Vec3::new(-0.1, 0.9, 0.3), Vec3::new(-0.1, 1.1, 0.4)], yaw, fists: true, bent: false };
        for yaw in [0.4, 2.0, -2.9, 3.5] {
            let new = turned(&old, deck, &grip(yaw));
            let own = |p: Vec3| Quat::from_rotation_y(-yaw) * (p - deck);
            assert!(new.pose == figures::Perch::Sit && new.seat == old.seat);
            assert!((new.turn * Vec3::Z).distance(Vec3::new(yaw.sin(), 0.0, yaw.cos())) < 1e-4, "{yaw}");
            assert!(own(new.hands[1]).distance(Vec3::new(-0.1, 1.1, 0.4)) < 1e-4, "{yaw}");
            assert!(own(new.feet[0]).distance(Vec3::new(0.15, 0.0, 0.6)) < 1e-4, "{yaw}");
        }
        let saddle = figures::Rides { pose: figures::Perch::Astride, ..old };
        assert_eq!(turned(&saddle, deck, &grip(0.9)).pose, figures::Perch::Astride);
        assert_eq!(turned(&saddle, deck, &grip(1.9)).pose, figures::Perch::Sit);
    }
}
