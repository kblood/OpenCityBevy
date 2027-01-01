//! What one system tells another through us, a frame later at most.

use crate::{car::Car, game::Game};
use bevy::prelude::*;
use oc_contract::*;
use std::collections::HashMap;
use {
    oc_combat::{pickups::Loot, plugin::Combatant, wants as combat},
    oc_economy::wants as economy,
    oc_figures::wants as figures,
    oc_hideouts::wants as hideouts,
    oc_horses::course::Event,
    oc_hud::wants as hud,
    oc_missions::wants as missions,
    oc_people::{lights, wants as people},
    oc_police::wants as police,
    oc_sky::wants as sky,
    oc_sound::wants as sound,
    oc_traffic::wants as traffic,
    oc_vehicles::{
        damage::{Damage, Stage},
        wants as vehicles,
    },
    oc_water::swim::{Swimmer, Way},
};

// ---- the lights ---------------------------------------------------------------------------------------------------------

/// People cross by the lights the cars obey.
pub fn walk_lights(signals: Res<traffic::Signals>, mut walk: ResMut<people::WalkLights>) {
    for j in &signals.junctions {
        let lamps = j.walk.map(|w| match w {
            traffic::WalkLamp::DontWalk => lights::Lamp::Stop,
            traffic::WalkLamp::Walk => lights::Lamp::Walk,
            traffic::WalkLamp::Clear => lights::Lamp::Clear,
        });
        if walk.0.get(&j.id) != Some(&lamps) {
            walk.0.insert(j.id.clone(), lamps);
        }
    }
}

/// The drawn lamps are those of the traffic.
pub fn sky_lights(signals: Res<traffic::Signals>, mut drawn: ResMut<sky::Signals>) {
    for j in &signals.junctions {
        let [east, west, south, north] = j.lamps.map(|l| match l {
            traffic::Lamp::Red => sky::Lamp::Red,
            traffic::Lamp::Amber => sky::Lamp::Amber,
            traffic::Lamp::Green => sky::Lamp::Green,
            traffic::Lamp::Left => sky::Lamp::Left,
        });
        let walk = j.walk.map(|w| match w {
            traffic::WalkLamp::DontWalk => sky::Walk::Stop,
            traffic::WalkLamp::Walk => sky::Walk::Go,
            traffic::WalkLamp::Clear => sky::Walk::Clear,
        });
        let now = sky::Junction { cars: [west, east, north, south], walk };
        if drawn.junctions.get(&j.id) != Some(&now) {
            drawn.junctions.insert(j.id.clone(), now);
            drawn.live = true;
        }
    }
}

pub fn crossing_calls(mut asked: MessageReader<people::CrossingCall>, mut call: MessageWriter<traffic::CallWalk>) {
    for c in asked.read() {
        let along = if c.axis == 0 { traffic::Axis::X } else { traffic::Axis::Z };
        call.write(traffic::CallWalk { junction: c.junction.clone(), along });
    }
}

/// The lanes behind a roadblock: no car turns into them while it stands. The traffic has no closed lanes of its own, so the ways
/// that lead there are taken out of its map, and put back afterwards.
pub fn red_lanes(
    (red, army): (Res<police::RedLanes>, Res<oc_army::wants::ClosedLanes>),
    roads: Option<ResMut<oc_traffic::plugin::Traffic>>,
    mut was: Local<HashMap<usize, Vec<usize>>>,
) {
    let Some(mut roads) = roads else { return };
    let none = red.0.is_empty() && army.0.is_empty();
    if !(red.is_changed() || army.is_changed()) || (none && was.is_empty()) {
        return;
    }
    let edges = &mut roads.street.graph.edges;
    for (edge, next) in was.drain() {
        edges[edge].next = next;
    }
    if none {
        return;
    }
    let closed: Vec<bool> = edges.iter().map(|e| red.0.contains(&e.id) || army.0.contains(&e.id)).collect();
    for i in 0..edges.len() {
        // A way through a junction has one end, so the choice is made in the lane before it.
        let leads = |n: &usize| closed[*n] || (!edges[*n].lane && edges[*n].next.iter().all(|m| closed[*m]));
        let open: Vec<usize> = edges[i].next.iter().copied().filter(|n| !leads(n)).collect();
        if !open.is_empty() && open.len() < edges[i].next.len() {
            was.insert(i, std::mem::replace(&mut edges[i].next, open));
        }
    }
}

// ---- crimes and the police ----------------------------------------------------------------------------------------------

pub fn reports(
    mut seen: MessageReader<people::Witnessed>,
    mut robbed: MessageReader<economy::Witnessed>,
    mut stopped: MessageReader<people::CallStopped>,
    mut report: MessageWriter<police::Report>,
    mut stop: MessageWriter<police::ReportStopped>,
) {
    for w in seen.read() {
        report.write(police::Report { who: w.who, crime: w.crime, calls_in_seconds: w.calls_in_seconds });
    }
    for w in robbed.read() {
        report.write(police::Report { who: w.who, crime: w.crime, calls_in_seconds: w.calls_in_seconds });
    }
    for s in stopped.read() {
        stop.write(police::ReportStopped { who: s.who });
    }
}

pub fn stars(
    mut sprayed: MessageReader<economy::ClearWanted>,
    mut told: MessageReader<missions::SetWanted>,
    mut clear: MessageWriter<police::ClearStars>,
    mut set: MessageWriter<police::SetStars>,
) {
    if sprayed.read().count() > 0 {
        clear.write(police::ClearStars);
    }
    for w in told.read() {
        if w.stars == 0 {
            clear.write(police::ClearStars);
        } else {
            set.write(police::SetStars { stars: w.stars });
        }
    }
}

/// The helicopter that a mission sends for.
pub fn air_unit(asked: Res<missions::AirUnit>, mut send: ResMut<police::SendAir>) {
    send.set_if_neq(police::SendAir(asked.0.map(|c| police::AirCall { at: c.at, velocity: c.velocity })));
}

/// Combat takes the arrested player to the station; the police only do so when nobody else does.
pub fn cuffs(mut cuffed: MessageReader<police::Cuffed>, mut tell: MessageWriter<combat::Cuffed>) {
    for c in cuffed.read() {
        tell.write(combat::Cuffed { who: c.who });
    }
}

type OthersCar = (&'static Vehicle, Has<oc_economy::plugin::Mine>);
fn belongs_to_others(vehicle: &Vehicle, mine: bool) -> bool {
    !mine && matches!(vehicle.keeper, Keeper::Civilian | Keeper::Police)
}

/// The player sits behind the wheel of a car that is not theirs. Who sees it is up to the crowd.
pub fn thefts(
    mut got_in: MessageReader<GotIn>,
    player: Query<(&Body, Option<&Seated>), With<Player>>,
    cars: Query<OthersCar>,
    guarded: Query<&oc_theft::wants::Guarded>,
    mut crime: MessageWriter<Crime>,
    mut taken: ResMut<Taken>,
) {
    for g in got_in.read().filter(|g| g.seat == 0) {
        let (Ok((body, sits)), Ok((vehicle, mine))) = (player.get(g.who), cars.get(g.car)) else { continue };
        // A boat and a seaplane side by side may both have taken them aboard: only one of the two is stolen.
        if sits.is_some_and(|s| s.car != g.car) {
            continue;
        }
        if belongs_to_others(vehicle, mine) {
            let kind = if g.pulled_out.is_some() { CrimeKind::CarJacking } else { CrimeKind::CarTheft };
            // At a lock the street saw what there was to see. Whoever simply gets in passes for the owner.
            if g.pulled_out.is_some() || !guarded.get(g.car).is_ok_and(|g| g.0.grade > 0) {
                crime.write(Crime { kind, by: g.who, victim: g.pulled_out, at: body.at });
            }
            taken.0.push((g.who, g.car, 3));
        }
    }
}

/// Stolen cars that become the player's: who, which, and in how many frames. The others first hear whose it was.
#[derive(Resource, Default)]
pub struct Taken(pub Vec<(Entity, Entity, u8)>);

/// The water keeps and saves every boat of the player's own, the stable the one horse. A stolen one is only at hand, as a stolen car is.
pub fn keepers(mut taken: ResMut<Taken>, mut cars: Query<(&mut Vehicle, Option<&OffRoad>)>) {
    taken.0.retain_mut(|(who, car, wait)| {
        *wait -= 1;
        if *wait == 0
            && let Ok((mut v, kind)) = cars.get_mut(*car)
            && v.seats[0] == Some(*who)
        {
            v.keeper = if matches!(kind, Some(OffRoad::Boat | OffRoad::Horse)) { Keeper::Nobody } else { Keeper::Player };
        }
        *wait > 0
    });
}

/// From this speed on, m/s, a bump is a crime.
const RAM: f32 = 5.0;

/// The player drives into somebody's car. Whoever came faster is to blame.
pub fn rams(
    clock: Res<Clock>,
    mut crashes: MessageReader<Crash>,
    game: Res<Game>,
    cars: Query<(&Body, OthersCar)>,
    mut crime: MessageWriter<Crime>,
    mut last: Local<(f32, HashMap<Entity, f64>)>,
) {
    let (speed, told) = &mut *last;
    let drives = |v: &Vehicle| v.seats[0] == Some(game.me);
    let mine = game.at_wheel.and_then(|car| cars.get(car).ok().filter(|c| drives(c.1.0)).map(|c| (car, c.0)));
    for c in crashes.read() {
        let (Some((car, body)), Some(other)) = (mine, c.other) else { continue };
        let victim = if c.car == car { other } else { c.car };
        if (c.car != car && other != car) || c.speed < RAM {
            continue;
        }
        let Ok((theirs, (vehicle, owned))) = cars.get(victim) else { continue };
        // `Crash::car` is the faster one; standing still at the lights is never the player's fault.
        let guilty = c.car == car || *speed > theirs.velocity.length();
        if !guilty || *speed < 2.0 || !belongs_to_others(vehicle, owned) || told.get(&victim).is_some_and(|t| clock.seconds < t + 6.0) {
            continue;
        }
        told.retain(|_, t| clock.seconds < *t + 6.0);
        told.insert(victim, clock.seconds);
        crime.write(Crime { kind: CrimeKind::Damage, by: game.me, victim: vehicle.seats[0], at: body.at });
    }
    *speed = mine.map_or(0.0, |(_, b)| b.velocity.length());
}

// ---- cars ---------------------------------------------------------------------------------------------------------------

pub fn shots(mut shot: MessageReader<combat::ShotCar>, mut hit: MessageWriter<vehicles::HitCar>) {
    for s in shot.read() {
        hit.write(vehicles::HitCar { car: s.car, by: s.by, amount: s.amount, at: s.at, way: s.way });
    }
}

/// The phone rings on the screen too.
pub fn calling(from: Res<missions::Calling>, mut to: ResMut<hud::Calling>) {
    if from.0 != to.0 {
        to.0.clone_from(&from.0);
    }
}

/// No traffic comes through a race.
pub fn race_street(race: Res<missions::RaceStreet>, mut closed: ResMut<traffic::ClosedStreet>) {
    closed.set_if_neq(traffic::ClosedStreet(race.0));
}

/// Nobody rings somebody who dives or races.
pub fn occupied(
    me: Query<&Swimmer, With<Player>>,
    trials: Res<oc_finds::wants::Scene>,
    stable: Res<oc_horses::plugin::Stable>,
    zoo: Res<oc_zoo::plugin::Grounds>,
    bus: Res<oc_transit::wants::Work>,
    mut now: ResMut<missions::Occupied>,
) {
    // The trail knows no hurry.
    let rides = matches!(stable.event, Event::Race(_) | Event::Course(_));
    // Away from the zoo nobody looks for its animals.
    let keeps = zoo.awake && zoo.zoo.as_ref().is_some_and(|z| z.tasks.round.is_some() || z.tasks.loose.is_some());
    now.set_if_neq(missions::Occupied { dives: me.iter().any(|s| s.way == Way::Under), works: trials.trial || rides || keeps || bus.on });
}

pub fn spikes(mut spiked: MessageReader<police::Spiked>, mut cars: Query<&mut Damage>) {
    for s in spiked.read() {
        if let Ok(mut d) = cars.get_mut(s.car) {
            d.tyres.0.iter_mut().for_each(|t| t.hit(1.0, true));
            d.version += 1;
        }
    }
}

/// Seconds of water that put a fire out.
const WATER: f32 = 2.0;

/// Fires the missions light, and the water they pour on them.
pub fn fires(
    mut lit: MessageReader<missions::Ignite>,
    mut poured: MessageReader<missions::Douse>,
    mut cars: Query<&mut Damage>,
    mut water: Local<HashMap<Entity, f32>>,
) {
    for i in lit.read() {
        if let Ok(mut d) = cars.get_mut(i.car) {
            d.ignite_for(i.seconds);
            water.remove(&i.car);
        }
    }
    // One that is gone needs no more.
    water.retain(|car, _| cars.contains(*car));
    for w in poured.read() {
        let Ok(mut d) = cars.get_mut(w.car) else { continue };
        let so_far = water.entry(w.car).or_default();
        *so_far += w.seconds;
        if *so_far >= WATER || w.out {
            water.remove(&w.car);
            if d.on_fire() {
                put_out(&mut d);
            }
        }
    }
}

/// The fire is out; everything it did stays. `Damage` keeps the fire's clock to itself, so all else is carried over a repair.
fn put_out(d: &mut Damage) {
    let was = d.clone();
    d.repair();
    (d.sides, d.dents, d.glass, d.lamps, d.tyres) = (was.sides, was.dents, was.glass, was.lamps, was.tyres);
    (d.breaks, d.plating) = (was.breaks, was.plating);
    (d.health, d.engine, d.stage) = (was.health.max(0.05), was.engine.min(0.6), Stage::Dark);
}

// ---- small things on the ground -----------------------------------------------------------------------------------------

/// How near a purse and a roll of notes are to be one person's, and within what time.
const SAME: (f32, f64) = (3.0, 1.5);

/// The dead leave their money once: when the crowd has thrown it down already, combat's purse beside it goes.
pub fn one_purse(
    mut commands: Commands,
    clock: Res<Clock>,
    mut drops: MessageReader<people::DropCash>,
    purses: Query<(Entity, &combat::Pickup, &Transform)>,
    mut recent: Local<Vec<(Vec3, f64)>>,
) {
    recent.retain(|(_, t)| clock.seconds < t + SAME.1);
    recent.extend(drops.read().map(|d| (d.at, clock.seconds)));
    if recent.is_empty() {
        return;
    }
    for (e, p, place) in &purses {
        let young = p.until.is_some_and(|t| t > clock.seconds + oc_combat::pickups::SECONDS - SAME.1);
        if young && matches!(p.loot, Loot::Cash(_)) && recent.iter().any(|(at, _)| at.distance(place.translation) < SAME.0) {
            commands.entity(e).try_despawn();
        }
    }
}

/// The figures draw what lies about.
pub fn things(
    mut commands: Commands,
    pickups: Query<(Entity, &combat::Pickup), Added<combat::Pickup>>,
    notes: Query<Entity, Added<MeshMaterial3d<StandardMaterial>>>,
) {
    for (e, p) in &pickups {
        let name = match &p.loot {
            Loot::Cash(_) => "notes",
            Loot::Rounds(_) => "rounds",
            Loot::Armour => "vest",
            Loot::Weapon(id, _) => id,
        };
        commands.entity(e).try_insert(figures::Loose(name.into()));
    }
    // The crowd's own roll of notes wears a material that this picture does not have.
    for e in &notes {
        commands.entity(e).try_remove::<(Mesh3d, MeshMaterial3d<StandardMaterial>)>().try_insert(figures::Loose("notes".into()));
    }
}

/// Who leans out of a car window with a gun.
pub fn car_aims(
    mut commands: Commands,
    aims: Query<(Entity, &combat::CarAim), Changed<combat::CarAim>>,
    mut done: RemovedComponents<combat::CarAim>,
) {
    for e in done.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figures::CarAim>();
        }
    }
    for (e, a) in &aims {
        commands.entity(e).try_insert(figures::CarAim { from: a.from, way: a.way });
    }
}

type Rearmed = Or<(Changed<combat::Wields>, Changed<combat::Fitted>)>;

pub fn wields(mut commands: Commands, armed: Query<(Entity, &combat::Wields, &combat::Fitted), Rearmed>) {
    for (e, w, shown) in &armed {
        commands.entity(e).try_insert((figures::Wields(shown.0), sound::Wields(w.0)));
    }
}

/// Whom the player put to sleep in a hideout stays down for as long as the guards' rules say.
pub fn sleep(clock: Res<Clock>, mut asked: MessageReader<hideouts::Sleep>, mut folk: Query<&mut Combatant>) {
    for s in asked.read() {
        if let Ok(mut c) = folk.get_mut(s.who) {
            c.sleep_until(clock.seconds + f64::from(s.seconds));
        }
    }
}

/// The guards wear their group's colours.
pub fn uniforms(mut commands: Commands, guards: Query<(Entity, &hideouts::Uniform), Changed<hideouts::Uniform>>) {
    for (e, u) in &guards {
        commands.entity(e).try_insert(figures::Colours { top: u.top, legs: u.legs, hat: u.hat });
    }
}

// ---- sound and words ----------------------------------------------------------------------------------------------------

pub fn thunder(mut flash: MessageReader<sky::Lightning>, mut tell: MessageWriter<sound::Lightning>) {
    for l in flash.read() {
        tell.write(sound::Lightning { distance: l.distance, strength: l.strength });
    }
}

/// What the vehicle the player sits in has, for the ring that Tab opens. Nothing on foot.
pub fn fitted(
    player: Query<&Seated, With<Player>>,
    cars: Query<(&Vehicle, Option<&OffRoad>, Has<Unstarted>, Has<super::boost::Boost>, Option<&oc_water::plugin::Craft>)>,
    yard: Option<Res<oc_water::plugin::Yard>>,
    mut shown: ResMut<hud::Fitted>,
) {
    let now = match player.single().ok().and_then(|seat| Some((seat, cars.get(seat.car).ok()?))) {
        None => hud::Fitted::default(),
        Some((seat, (v, _, cold, boost, boat))) => {
            let craft = match oc_sound::drive::Make::of(&v.model) {
                oc_sound::drive::Make::Car => hud::Craft::Road,
                oc_sound::drive::Make::Motorcycle | oc_sound::drive::Make::Bicycle => hud::Craft::Bike,
                oc_sound::drive::Make::Boat => hud::Craft::Boat,
                oc_sound::drive::Make::Aircraft => hud::Craft::Air,
                oc_sound::drive::Make::Horse => hud::Craft::Nothing,
            };
            let sail = boat
                .is_some_and(|b| yard.as_ref().and_then(|y| y.0.get(b.kind)).is_some_and(|k| k.model.drive == oc_water::boat::Drive::Sail));
            hud::Fitted {
                craft,
                driving: seat.seat == 0,
                radio: oc_sound::drive::has_radio(&v.model),
                sail,
                boost: boost && seat.seat == 0,
                cold,
            }
        }
    };
    shown.set_if_neq(now);
}

pub fn radio(now: Res<sound::RadioNow>, mut shown: ResMut<hud::OnAir>) {
    if now.is_changed() {
        shown.set_if_neq(hud::OnAir { station: now.station.clone(), title: now.title.clone() });
    }
}

/// What a radio station tells of a mission.
pub fn news(mut told: MessageReader<missions::RadioNews>, mut tell: MessageWriter<sound::RadioNews>) {
    tell.write_batch(told.read().map(|n| sound::RadioNews { station: n.station.clone(), text: n.text.clone() }));
}

/// A stick is not a mouse: with a pad the aim is drawn to people.
pub fn pad(pad: Res<hud::OnPad>, mut help: ResMut<combat::AimHelp>) {
    if pad.is_changed() {
        help.0.pull = if pad.0 { 0.6 } else { 0.0 };
    }
}

/// The eye, the ring on the map and the bars over the prompt. The eye is that of the guards and of the people in a mission while no
/// police are after the player.
pub fn watch(
    watch: Res<police::Watch>,
    guards: Res<hideouts::Noticed>,
    mission: Res<missions::Noticed>,
    wanted: Res<Wanted>,
    mut eye: ResMut<hud::Suspicion>,
    mut bars: ResMut<hud::Bars>,
) {
    if !watch.is_changed() && !guards.is_changed() && !mission.is_changed() && !wanted.is_changed() {
        return;
    }
    let mut notice = watch.sure;
    if wanted.stars == 0 {
        notice = notice.max(mission.0).max(if guards.near { guards.notice } else { 0.0 });
    }
    *eye = hud::Suspicion { notice, middle: watch.middle, radius: watch.radius, wide: watch.wide };
    let mut put = |key, text: &str, fill: Option<f32>, good| match fill {
        Some(fill) => drop(bars.0.insert(key, hud::Bar { text: text.into(), fill, good })),
        None => drop(bars.0.remove(key)),
    };
    put("a-cuffs", "BREAK FREE", watch.free, true);
    put("call", "SOMEBODY CALLS THE POLICE", watch.call, false);
}

/// The gear of the player's car, for the dashboard.
pub fn gear(mut commands: Commands, game: Res<Game>, cars: Query<(&Car, Option<&hud::Gear>)>) {
    let Some((entity, (car, shown))) = game.at_wheel.and_then(|e| Some((e, cars.get(e).ok()?))) else { return };
    let gear = if car.gear == 0 { -1 } else { car.gear as i8 };
    if shown.is_none_or(|g| g.0 != gear) {
        commands.entity(entity).try_insert(hud::Gear(gear));
    }
}

pub fn curtain(black: Res<combat::Blackout>, mut curtain: ResMut<hud::Curtain>) {
    if black.is_changed() {
        *curtain = hud::Curtain { dark: black.dark, arrested: black.text.eq_ignore_ascii_case("busted") };
    }
}

/// The settings say how much of the city the camera shows, how still it stays, and how much lightning and sirens may flash.
pub fn field_of_view(settings: Res<hud::Settings>, mut game: ResMut<Game>, mut flashes: ResMut<sky::Flashes>) {
    if settings.is_changed() || game.is_added() {
        game.eye.wider = settings.fov as f32 - oc_hud::settings::FOV as f32;
        game.eye.steady = settings.calm;
        flashes.0 = if settings.no_flash { 0.15 } else { 1.0 };
    }
}

/// The places of the camera that the player chose last, on foot and on wheels, are there again next time.
pub fn chosen_views(mut settings: ResMut<hud::Settings>, mut game: ResMut<Game>) {
    let (said, shown) = ((settings.foot_view, settings.car_view), (game.eye.on_foot, game.eye.in_car));
    if said == shown {
        return;
    }
    if settings.is_changed() || game.is_added() {
        (game.eye.on_foot, game.eye.in_car) = said;
    } else {
        (settings.foot_view, settings.car_view) = shown;
    }
}

/// The settings say how loud; sound wants shares of one.
pub fn volumes(settings: Res<hud::Settings>, mut volumes: ResMut<sound::Volumes>) {
    if !settings.is_changed() {
        return;
    }
    let part = |p: u8| (p as f32 / 10.0).powi(2);
    volumes.master = part(settings.volume);
    volumes.music = part(settings.radio);
    volumes.voices = part(settings.voices);
    let effects = part(settings.effects);
    (volumes.effects, volumes.vehicles, volumes.city) = (0.9 * effects, 0.8 * effects, 0.7 * effects);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::{RunSystemOnce, SystemState};

    /// Every weapon that can be dropped, picked up or carried has a shape of its own: one that is not drawn would be picked up
    /// from where nothing shows.
    #[test]
    fn every_weapon_that_can_lie_on_the_ground_has_a_shape_of_its_own() {
        for w in &oc_combat::weapons::WEAPONS {
            assert!(oc_figures::props::prop(w.id).is_some(), "no shape for the weapon {}", w.id);
            assert!(oc_figures::props::prop(&format!("{}{}", w.id, oc_figures::props::LAMP)).is_some(), "{}", w.id);
        }
        assert!(oc_figures::props::prop("").is_none() && oc_figures::props::prop("nonesuch").is_none());
        assert!(!oc_figures::props::unknown().shape.verts.is_empty());
    }

    #[test]
    fn the_chosen_views_are_kept_and_come_back() {
        let mut app = App::new();
        app.insert_resource(hud::Settings { foot_view: 3, car_view: 4, ..default() }).insert_resource(Game::new(default()));
        app.add_systems(Update, chosen_views);
        let game = |app: &App| {
            let eye = &app.world().resource::<Game>().eye;
            (eye.on_foot, eye.in_car)
        };
        app.update();
        assert_eq!(game(&app), (3, 4), "as they were last time");
        app.world_mut().resource_mut::<Game>().eye.on_foot = 0;
        app.update();
        app.update();
        let settings = app.world().resource::<hud::Settings>();
        assert_eq!((settings.foot_view, settings.car_view, game(&app)), (0, 4, (0, 4)));
    }

    #[test]
    fn the_police_hear_where_a_mission_sends_the_helicopter_and_when_no_longer() {
        let mut app = App::new();
        app.init_resource::<missions::AirUnit>().init_resource::<police::SendAir>().add_systems(Update, air_unit);
        let (at, velocity) = (Vec2::new(980.0, -26.0), Vec2::X * 19.0);
        for call in [Some(missions::AirCall { at, velocity }), None] {
            app.world_mut().resource_mut::<missions::AirUnit>().0 = call;
            app.update();
            let sent = app.world().resource::<police::SendAir>().0;
            assert_eq!(sent, call.map(|_| police::AirCall { at, velocity }));
        }
    }

    #[test]
    fn two_seconds_of_water_put_a_fire_out_and_a_car_that_is_gone_is_forgotten() {
        type Asked<'w, 's> = (
            MessageReader<'w, 's, missions::Ignite>,
            MessageReader<'w, 's, missions::Douse>,
            Query<'w, 's, &'static mut Damage>,
            Local<'s, HashMap<Entity, f32>>,
        );
        let mut world = World::new();
        world.init_resource::<Messages<missions::Ignite>>();
        world.init_resource::<Messages<missions::Douse>>();
        let [wet, gone] = [(); 2].map(|()| world.spawn(Damage::default()).id());
        let mut state = SystemState::<Asked>::new(&mut world);
        let mut frame = |world: &mut World, poured: &[Entity]| {
            for &car in poured {
                world.write_message(missions::Douse { car, seconds: 1.2, out: false });
            }
            let (lit, poured, cars, water) = state.get_mut(world).unwrap();
            fires(lit, poured, cars, water);
            state.get_mut(world).unwrap().3.len()
        };
        world.write_message(missions::Ignite { car: wet, seconds: 60.0 });
        assert_eq!(frame(&mut world, &[wet, gone]), 2);
        assert!(world.get::<Damage>(wet).unwrap().on_fire());
        world.despawn(gone);
        // Water still comes for it, and the other one has had enough.
        assert_eq!(frame(&mut world, &[wet, gone]), 0);
        assert!(!world.get::<Damage>(wet).unwrap().on_fire());
    }

    #[test]
    fn nobody_rings_a_diver_or_a_racer() {
        let mut app = App::new();
        app.init_resource::<missions::Occupied>().init_resource::<oc_finds::wants::Scene>();
        app.init_resource::<oc_horses::plugin::Stable>().init_resource::<oc_zoo::plugin::Grounds>();
        app.init_resource::<oc_transit::wants::Work>();
        let me = app.world_mut().spawn((Player, Swimmer::default())).id();
        let mut now = |way, trial| {
            app.world_mut().get_mut::<Swimmer>(me).unwrap().way = way;
            app.world_mut().resource_mut::<oc_finds::wants::Scene>().trial = trial;
            app.world_mut().run_system_once(occupied).unwrap();
            let now = app.world().resource::<missions::Occupied>();
            (now.dives, now.works)
        };
        assert_eq!(
            [now(Way::Surface, false), now(Way::Under, false), now(Way::Surface, true)],
            [(false, false), (true, false), (false, true)]
        );
    }

    #[test]
    fn one_theft_at_a_time_and_no_stolen_boat_is_owned() {
        let mut app = App::new();
        app.add_message::<GotIn>().add_message::<Crime>().init_resource::<Taken>();
        let craft = |app: &mut App, kind: OffRoad| app.world_mut().spawn((Vehicle { keeper: Keeper::Civilian, ..default() }, kind)).id();
        let [boat, plane] = [OffRoad::Boat, OffRoad::Aircraft].map(|kind| craft(&mut app, kind));
        let car = app.world_mut().spawn(Vehicle { keeper: Keeper::Civilian, ..default() }).id();
        let me = app.world_mut().spawn((Player, Body::default())).id();
        for (at_once, sits, then) in [(vec![boat, plane], boat, Keeper::Nobody), (vec![car], car, Keeper::Player)] {
            app.world_mut().entity_mut(me).insert(Seated { car: sits, seat: 0 });
            app.world_mut().get_mut::<Vehicle>(sits).unwrap().seats[0] = Some(me);
            for car in at_once {
                app.world_mut().write_message(GotIn { who: me, car, seat: 0, pulled_out: None });
            }
            app.world_mut().run_system_once(thefts).unwrap();
            app.world_mut().resource_mut::<Messages<GotIn>>().clear();
            assert_eq!(app.world_mut().resource_mut::<Messages<Crime>>().drain().count(), 1);
            for _ in 0..3 {
                app.world_mut().run_system_once(keepers).unwrap();
            }
            assert_eq!(app.world().get::<Vehicle>(sits).unwrap().keeper, then);
        }
        assert_eq!(app.world().get::<Vehicle>(plane).unwrap().keeper, Keeper::Civilian);
    }
}
