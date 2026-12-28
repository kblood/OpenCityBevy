//! Joins the water: the beach, the quays and the decks as something to walk on, swimmers and riders for the figures, the bars, the
//! hum of the boats, and a camera that stays dry.

use crate::{
    collide::{Kind, Obb, World, stay_in_world},
    core::{self, Between},
    game::{Game, Ride},
    player::{RADIUS, Walker},
    sim::{Knocked, Top},
};
use bevy::prelude::*;
use oc_combat::wants::HandsFull;
use oc_contract::*;
use oc_figures::{
    swim,
    wants::{Afloat, Diver, Perch, Rides},
};
use oc_hideouts::wants::{Carries, LayBoat};
use oc_hud::wants::{Bar, Bars, Swims};
use oc_sky::wants::Veil;
use oc_sound::wants::{Hum, Tank};
use oc_water::{
    boat::Pose,
    deep::Dive,
    gear::Gear,
    plugin::{Craft, OWNER, Water, Yard},
    swim::{Way, wading},
    wants::{Drone, EchoGauge, Floats, Footing, Gauges, Murk, Rider, SHORE, Swimmer, solids},
    water::is_basin,
};
use std::ops::Deref;

pub struct WaterJoin;
impl Plugin for WaterJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                (figures, hums, hands).after(Water::Moves).in_set(Phase::Move),
                key_boat.in_set(Phase::Think),
                diver.in_set(Phase::Think),
                carried.before(core::move_all).in_set(Between::Drive),
                (settle, deck, ride).chain().after(core::carry_seated).before(core::follow_player).in_set(Between::Drive),
                dry_eye.after(core::follow_player).before(core::place_transforms).in_set(Between::Drive),
                (bars, tank).after(Phase::React).before(Phase::Show),
                veil.in_set(Phase::Show).before(oc_sky::plugin::Lit),
            )
                .run_if(resource_exists::<Town>),
        );
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// The bed of the bay, and all that stands in it, for a new city's solids.
pub fn shore(world: &mut World) {
    world.shore = Some(SHORE);
    world.add(solids());
    world.add(super::sealife::solids());
}

// ---- where people can go ------------------------------------------------------------------------------------------------

/// The city's solids, and with them the boats' decks and the way into the water. Without water it is the bare city.
#[derive(Clone, Copy)]
pub struct Land<'a> {
    pub solids: &'a World,
    water: Option<&'a Footing>,
    /// Cars near the player, to climb on.
    cars: &'a [Top],
}
impl<'a> From<&'a World> for Land<'a> {
    fn from(solids: &'a World) -> Land<'a> {
        Land { solids, water: None, cars: &[] }
    }
}
impl Deref for Land<'_> {
    type Target = World;
    fn deref(&self) -> &World {
        self.solids
    }
}
impl<'a> Land<'a> {
    pub fn new(solids: &'a World, water: Option<&'a Footing>) -> Land<'a> {
        Land { solids, water, cars: &[] }
    }
    pub fn with(self, cars: &'a [Top]) -> Land<'a> {
        Land { cars, ..self }
    }

    /// Like [`World::ground`], decks and cars included.
    pub fn ground(&self, p: Vec2, reach: f32, margin: f32) -> f32 {
        let street = self.solids.ground(p, reach, margin);
        let best = self.water.map_or(street, |w| w.ground(street, p, reach, margin));
        self.cars.iter().filter_map(|c| c.ground(p, reach)).fold(best, f32::max)
    }

    /// Whether the ground at this height is the top of a car.
    pub fn is_car(&self, p: Vec2, ground: f32) -> bool {
        self.cars.iter().any(|c| c.ground(p, ground) == Some(ground))
    }

    /// Keeps a person with their feet at this height on the map, and out of quay walls and boats.
    pub fn keep(&self, p: Vec2, feet: f32) -> Vec2 {
        self.water.map_or_else(|| stay_in_world(p, RADIUS), |w| w.keep(p, RADIUS, feet))
    }

    /// How fast one walks here: less with water round the legs.
    pub fn pace(&self, feet: Vec3) -> f32 {
        self.water.map_or(1.0, |w| wading(w.wet(feet)))
    }

    /// Over deep water nobody is put on the bottom, but with the head out.
    pub fn stand(&self, at: Vec3) -> Vec3 {
        let up = self.water.and_then(|w| w.afloat(self.solids.ground(flat(at), at.y + 0.6, 0.0), at));
        at.with_y(up.map_or(at.y, |surface| at.y.max(surface - 1.4)))
    }
}

/// Who stands on a moving deck goes with it.
fn carried(clock: Res<Clock>, footing: Res<Footing>, mut people: Query<&mut Body, (With<Person>, Without<Seated>, Without<Swimmer>)>) {
    if footing.decks.is_empty() {
        return;
    }
    for mut body in &mut people {
        if is_basin(flat(body.at)) {
            let by = footing.carries(body.at) * clock.dt;
            if by != Vec2::ZERO {
                body.at += Vec3::new(by.x, 0.0, by.y);
            }
        }
    }
}

type Moved = (With<Person>, Or<(With<Swimmer>, With<Rider>)>);

/// Core's walker waits where the water has its person, and forgets how it fell in: cold water wakes everybody.
fn settle(mut people: Query<(&Body, &mut Walker, &mut Knocked), Moved>) {
    for (body, mut walker, mut knocked) in &mut people {
        *walker = Walker::new(body.at, body.yaw);
        (knocked.limp, knocked.down) = (false, 0.0);
    }
}

/// The deck under the player as a floor among the solids, where the figure's feet look for it.
fn deck(
    town: ResMut<Town>,
    mut game: ResMut<Game>,
    footing: Res<Footing>,
    player: Query<&Body, (With<Player>, Without<Seated>, Without<Swimmer>)>,
    mut laid: Local<bool>,
) {
    let on = player.single().ok().map(|b| b.at).filter(|at| is_basin(flat(*at)));
    if on.is_none() && !*laid {
        return;
    }
    let (mut town, key) = (town, super::solids::key("deck", 0));
    super::solids::edit(&mut town, &mut game, |world| {
        world.remove(key);
        *laid = false;
        let Some(at) = on else { return };
        let bare = world.ground(flat(at), at.y + 0.3, 0.1);
        let floor = footing.ground(bare, flat(at), at.y + 0.3, 0.1);
        if floor > bare + 0.01 {
            *laid = true;
            let size = Vec3::new(1.0, 0.1, 1.0);
            world.put(key, Obb::new(at.with_y(floor - 0.05), size, 0.0, 0.0, Kind::Floor));
        }
    });
}

// ---- what the others show -----------------------------------------------------------------------------------------------

type Wet<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static Floats>, Option<&'static Swimmer>, Option<&'static mut Afloat>),
    (With<Person>, Or<(With<Floats>, With<Afloat>)>),
>;

/// Swimmers and riders, as the figures want them.
pub(super) fn figures(mut commands: Commands, mut wet: Wet, mut riders: Query<(Entity, &Rider, Option<&mut Rides>), With<Seated>>) {
    for (who, floats, swimmer, old) in &mut wet {
        let Some(floats) = floats else {
            commands.entity(who).try_remove::<Afloat>();
            continue;
        };
        let way = match swimmer {
            Some(s) if s.way == Way::Under => swim::Way::Under,
            Some(s) => s.climbs().map_or(swim::Way::Surface, |out| swim::Way::Climb { land: out.land }),
            None => swim::Way::Surface,
        };
        let new = Afloat { surface: floats.surface, way, stroke: swimmer.map_or(0.0, |s| s.stroke) };
        match old {
            Some(mut old) => _ = old.set_if_neq(new),
            None => _ = commands.entity(who).try_insert(new),
        }
    }
    for (who, r, old) in &mut riders {
        let new = holds(r);
        match old {
            Some(mut old) => *old = new,
            None => _ = commands.entity(who).try_insert(new),
        }
    }
}

/// How somebody on a boat's seat sits and holds on.
pub(crate) fn holds(r: &Rider) -> Rides {
    let pose = match r.pose {
        Pose::Sit => Perch::Sit,
        Pose::Astride => Perch::Astride,
        Pose::Stand => Perch::Stand,
        Pose::Row => Perch::Row,
    };
    Rides { pose, seat: r.hip, turn: r.turn, hands: r.hands, feet: r.feet, torso_lean: r.lean }
}

/// The player wears the diving gear they have on.
fn diver(dive: Res<oc_water::deep::Dive>, me: Query<(Entity, Option<&Diver>), With<Player>>, mut commands: Commands) {
    for (who, wears) in &me {
        let worn = dive.worn();
        let new = Diver {
            tank: worn.tank,
            twins: worn.has(Gear::Twins),
            suit: worn.has(Gear::Suit),
            fins: worn.has(Gear::Fins),
            lamp: worn.has(Gear::Lamp),
        };
        if wears.copied().unwrap_or_default() != new {
            commands.entity(who).try_insert(new);
        }
    }
}

/// Swimmers need their hands. Whoever comes ashore with a load still has them full.
fn hands(
    mut commands: Commands,
    new: Query<Entity, (With<Swimmer>, Without<HandsFull>)>,
    mut ashore: RemovedComponents<Swimmer>,
    free: Query<(), (With<HandsFull>, Without<Swimmer>, Without<Carries>)>,
) {
    for who in &new {
        commands.entity(who).try_insert(HandsFull);
    }
    for who in ashore.read().filter(|who| free.contains(*who)) {
        commands.entity(who).try_remove::<HandsFull>();
    }
}

fn hums(
    mut commands: Commands,
    changed: Query<(Entity, &Drone), Changed<Drone>>,
    quiet: Query<Entity, (With<Craft>, With<Hum>, Without<Drone>)>,
) {
    for (boat, d) in &changed {
        commands.entity(boat).try_insert(Hum { sound: d.sound, volume: d.volume, pitch: d.pitch });
    }
    for boat in &quiet {
        commands.entity(boat).try_remove::<Hum>();
    }
}

/// The boat that a found key fits.
fn key_boat(mut asked: MessageReader<LayBoat>, mut make: MessageWriter<MakeCar>, mut commands: Commands) {
    for b in asked.read() {
        make.write(MakeCar {
            entity: commands.spawn_empty().id(),
            owner: OWNER,
            model: b.model.into(),
            paint: 0xe0ddd0,
            keeper: Keeper::Player,
            at: b.at,
            yaw: b.yaw,
            motion: Motion::Guided,
        });
    }
}

/// With the tank one hears the player's breath under water.
fn tank(dive: Res<Dive>, mut tank: ResMut<Tank>) {
    tank.set_if_neq(Tank(dive.worn().tank));
}

/// What the sounder tells, in one line.
fn echo(e: &EchoGauge) -> String {
    match e.far {
        Some((far, side)) => format!("{} M · ECHO {far} M {side}", e.deep),
        None => format!("{} M DEEP", e.deep),
    }
}

/// The bar that matters most: air, the water in the boat, what the sounder hears, strength, the sheet.
fn bars(gauges: Res<Gauges>, mut bars: ResMut<Bars>, mut swims: ResMut<Swims>) {
    const KEY: &str = "water";
    if !gauges.is_changed() {
        return;
    }
    swims.set_if_neq(Swims(gauges.strength.is_some()));
    let bar = |text: &str, fill: f32, good: bool| Some(Bar { text: text.into(), fill, good });
    let boat = gauges.boat.as_ref();
    let air = || match gauges.diver {
        Some((left, deep)) => format!("AIR {}:{:02} · {deep} M", left / 60, left % 60),
        None => "AIR".into(),
    };
    let new = (gauges.breath.and_then(|b| bar(&air(), b, b > 0.35)))
        .or_else(|| boat.filter(|b| b.flood > 0.05).and_then(|b| bar("WATER IN THE BOAT", b.flood, false)))
        .or_else(|| gauges.echo.and_then(|e| bar(&echo(&e), e.far.map_or(0.0, |f| 1.0 - f.0 as f32 / oc_water::cleft::HEARS), true)))
        .or_else(|| gauges.strength.filter(|s| *s < 0.98).and_then(|s| bar("STRENGTH", s, s > 0.3)))
        .or_else(|| boat.and_then(|b| b.sheet).and_then(|s| bar("SAIL", s, true)));
    match new {
        Some(new) => _ = bars.0.insert(KEY, new),
        None if bars.0.contains_key(KEY) => _ = bars.0.remove(KEY),
        None => {}
    }
}

// ---- the camera ---------------------------------------------------------------------------------------------------------

/// The boat the player is in, for the camera. Whoever has the player ride on something else comes after it.
pub(crate) fn ride(mut game: ResMut<Game>, player: Query<&Seated, With<Player>>, boats: Query<(&Craft, &Body)>, yard: Res<Yard>) {
    let own = player.single().ok().and_then(|s| boats.get(s.car).ok());
    game.ride = own.map(|(craft, body)| {
        let half = yard.0[craft.kind].model.half();
        // Over the wheelhouse and what stands behind it.
        let up = (1.9 + half.z * 0.05).max(half.y * 1.44 + 0.7);
        Ride { at: body.at, yaw: body.yaw, velocity: body.velocity, up, back: half.z * 1.3 + 3.0 }
    });
}

/// Boats do not hide the player, waves do not wash over the camera, and a diver is not watched from the air.
pub fn dry_eye(mut game: ResMut<Game>, mut view: ResMut<View>, footing: Res<Footing>, player: Query<Option<&Swimmer>, With<Player>>) {
    if game.ride.is_none() && game.driving.is_none() {
        let head = game.walker.position + Vec3::Y * 1.52;
        let sight = footing.sight(head, view.eye);
        if sight < head.distance(view.eye) {
            view.eye = head + (view.eye - head).normalize() * sight;
            game.eye.place = view.eye;
            game.eye.boom = game.eye.boom.min(sight);
        }
    }
    let Some(water) = footing.sea.surface(flat(view.eye)) else { return };
    let under = player.single().ok().flatten().filter(|s| s.way == Way::Under);
    let y = match under {
        Some(_) if game.walker.position.y + 1.5 < water.height - 0.6 => view.eye.y.min(water.height - 0.35),
        Some(_) => return,
        None => view.eye.y.max(water.height + 0.4),
    };
    game.eye.place.y = y;
    view.eye.y = y;
}

/// Everything the camera sees fades in the same green when it is under water.
fn veil(murk: Res<Murk>, mut veil: ResMut<Veil>) {
    if murk.is_changed() {
        let m = *murk;
        veil.0 = m.deep.map(|_| {
            // The light's own rows end with the room's, which the water does not know.
            Box::new(move |rows: &mut [Vec4; oc_sky::wants::BLOCK]| {
                if let Some(own) = rows.first_chunk_mut() {
                    m.dim(own);
                }
            }) as _
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_water::{
        plugin::voice,
        water::{MOLE, PONTOONS, QUAY, SEA},
    };

    fn world() -> World {
        let mut w = World::default();
        shore(&mut w);
        w
    }

    #[test]
    fn the_sound_knows_of_the_tank() {
        let mut app = App::new();
        app.init_resource::<Dive>().init_resource::<Tank>().add_systems(Update, tank);
        for has in [false, true, false] {
            app.world_mut().resource_mut::<Dive>().tank = has;
            app.update();
            assert_eq!(app.world().resource::<Tank>().0, has);
        }
    }

    #[test]
    fn the_hints_at_a_boat_fit_the_smallest_picture() {
        let room = oc_hud::view::Places::of(320, 180).prompt.w - 8;
        for hint in [oc_water::plugin::RIDE_HINT, oc_water::plugin::SHEET_HINT, oc_water::plugin::DECK_HINT, oc_water::plugin::SIDE_HINT] {
            assert!(oc_hud::canvas::width(hint) <= room, "{hint}: {} of {room}", oc_hud::canvas::width(hint));
        }
        for hint in [oc_water::plugin::DECK_HINT, oc_water::plugin::SIDE_HINT] {
            let own = oc_water::plugin::on_own_deck(hint).replace("{reload}", "R");
            assert!(oc_hud::canvas::width(&own) <= room, "{own}: {} of {room}", oc_hud::canvas::width(&own));
        }
    }

    #[test]
    fn one_walks_off_the_quay_over_the_gangway_and_down_the_beach() {
        let (w, sea) = (world(), Footing::default());
        let land = Land::new(&w, Some(&sea));
        let walk = |z: f32, seconds: f32| {
            let mut me = Walker::new(Vec3::new(QUAY - 4.0, 0.0, z), 0.0);
            let mut lowest = 0.0f32;
            for _ in 0..(seconds * 60.0) as usize {
                me.go(Vec2::new(2.0, 0.0), None, false, land, 1.0 / 60.0);
                lowest = lowest.min(me.position.y);
            }
            (me.position, me.grounded)
        };
        let (off, _) = walk(200.0, 3.0);
        assert!(off.x > QUAY + 0.5 && off.y < -1.0, "fell in: {off}");
        for z in PONTOONS {
            let (deck, stands) = walk(z, 10.0);
            assert!(stands && deck.x > QUAY + 10.0 && (deck.y - (SEA + 0.55)).abs() < 0.02, "{deck}");
        }
        let (sand, stands) = walk(MOLE - 60.0, 12.0);
        assert!(stands && sand.x > QUAY + 15.0 && (sand.y + 0.05 * (sand.x - QUAY)).abs() < 0.05, "{sand}");
        // Without the water's plugin the old limit holds.
        assert!(Land::from(&w).keep(Vec2::new(640.0, 0.0), 0.0).x < QUAY);
    }

    #[test]
    fn shots_meet_the_quay_wall_but_not_the_street_over_the_water() {
        let w = world();
        let from = Vec3::new(QUAY + 20.0, SEA + 1.0, 200.0);
        assert!((w.sweep(from, Vec3::NEG_X, 60.0, 0.0) - 20.0).abs() < 0.05);
        assert_eq!(w.sweep(from, Vec3::new(0.0, -0.05, 1.0).normalize(), 60.0, 0.0), 60.0);
        assert!(w.keep_wheels(Vec2::new(640.0, 200.0), 2.0).x < QUAY && w.keep_wheels(Vec2::new(640.0, -300.0), 2.0).x > QUAY + 20.0);
    }

    #[test]
    fn every_boat_asks_for_a_loop_that_sound_keeps_as_it_is() {
        let yard = Yard::read(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/boats"));
        assert!(yard.0.len() >= 8);
        for kind in yard.0.iter() {
            let asked = voice(&kind.model, 1.0, 5.0);
            assert!(oc_sound::table::sound(asked.sound).is_some_and(|s| s.looped), "{}: {}", kind.model.id, asked.sound);
            assert_eq!(oc_sound::drive::voice(&kind.model.id, asked.sound), (asked.sound, 1.0), "{}", kind.model.id);
        }
    }

    #[test]
    fn who_is_put_over_deep_water_floats() {
        let (w, sea) = (world(), Footing::default());
        let y = Land::new(&w, Some(&sea)).stand(Vec3::new(QUAY + 15.0, -6.5, 200.0)).y;
        assert!((SEA - 1.6..SEA - 1.3).contains(&y), "{y}");
        assert_eq!(Land::new(&w, Some(&sea)).stand(Vec3::ZERO), Vec3::ZERO);
    }
}
