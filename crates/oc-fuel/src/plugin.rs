//! Runs the player's tank, serves at the pumps, and burns them.
//!
//! What it costs is bounded: only the car that the player drives burns fuel, the pumps are looked for only on the lot of the nearest
//! station, and a pump that is hurt smokes only while the player is near. Saved are the tanks of the player's own cars.

mod burning;
mod pumps;
#[cfg(test)]
mod tests;

use crate::{
    fire::Fires,
    serve::Filling,
    stations::{self, STATIONS},
    tank::{self, Level},
    wants::*,
};
use bevy::prelude::*;
use oc_contract::*;
use std::collections::BTreeMap;

const KEY: &str = "fuel";
/// Whoever lends a car to the player for a while, or drives them, looks after its tank.
const LENDERS: [&str; 5] = ["missions", "scenes", "encounters", "transit", "errands"];
/// A car that somebody drove until now is not full, and never nearly empty.
const LEFT: (f32, f32) = (0.35, 0.95);
/// Slower than this it stands.
const STANDS: f32 = 0.6;

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct FuelPlugin;
impl Plugin for FuelPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Mend>().add_message::<Blocks>().add_message::<Blast>().add_message::<Boom>().add_message::<Flames>();
        app.init_resource::<Fuel>().init_resource::<Uses>().init_resource::<Fleet>();
        app.init_resource::<Gauge>().init_resource::<Pouring>().init_resource::<Can>().init_resource::<Fixing>();
        let town = resource_exists::<Town>;
        app.add_systems(Update, marks.in_set(Phase::Think).run_if(town));
        // After core has written the pedals, and when everybody has offered something for the use key.
        app.add_systems(Update, (runs, pumps::serve).chain().after(Phase::Think).before(Phase::Move).run_if(town));
        app.add_systems(Update, (story, burning::burns, sold, saves, keeps).chain().in_set(Phase::React).run_if(town));
    }
}

/// On a vehicle that the player has driven, or owns.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Tank {
    pub litres: f32,
    pub full: f32,
    /// What the player has been told of it.
    told: Level,
}
impl Tank {
    /// With `litres` in it, or full. For a car that comes from another player's machine as well.
    pub fn new(model: &str, litres: Option<f32>) -> Tank {
        let full = tank::of(model).litres;
        Tank { litres: litres.map_or(full, |l| l.clamp(0.0, full)), full, told: Level::Good }
    }
    pub fn share(&self) -> f32 {
        self.litres / self.full
    }
    pub fn room(&self) -> f32 {
        self.full - self.litres
    }
}

/// The hose is in this car.
#[derive(Clone, Copy, Debug)]
struct Hose {
    car: Entity,
    station: usize,
    pump: usize,
    filling: Filling,
}

#[derive(Resource)]
pub struct Fuel {
    /// The racks stand.
    built: bool,
    /// The stations are on the map.
    marked: bool,
    /// Litres in the player's own cars, by their number.
    tanks: BTreeMap<u32, f32>,
    dice: Dice,
    /// A mission runs: it is hard enough without this.
    mission: Option<String>,
    hose: Option<Hose>,
    can: bool,
    /// Seconds.
    poured: f32,
    fixed: f32,
    fires: Fires,
    puff: f64,
    crime: f64,
}
impl Default for Fuel {
    fn default() -> Fuel {
        Fuel {
            built: false,
            marked: false,
            tanks: BTreeMap::new(),
            dice: Dice(0xf0e1),
            mission: None,
            hose: None,
            can: false,
            poured: 0.0,
            fixed: 0.0,
            fires: Fires::default(),
            puff: f64::MIN,
            crime: f64::MIN,
        }
    }
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
fn sound(name: &str, at: Vec3, volume: f32) -> PlaySound {
    PlaySound { name: name.into(), at: Some(at), volume, pitch: 1.0 }
}

/// Builds the racks once, and shows the stations on the map as long as anybody needs them.
fn marks(mut fuel: ResMut<Fuel>, uses: Res<Uses>, mut blips: ResMut<Blips>, mut build: MessageWriter<Blocks>) {
    if !fuel.built {
        fuel.built = true;
        build.write_batch(STATIONS.iter().map(|s| Blocks { key: format!("fuel/{}", s.id), blocks: stations::rack(s) }));
    }
    if fuel.marked != uses.0 {
        fuel.marked = uses.0;
        for s in &STATIONS {
            let key = format!("fuel/{}", s.id);
            if uses.0 {
                let m = s.middle();
                blips.0.insert(key, Blip { at: Vec3::new(m.x, 0.2, m.y), icon: BlipIcon::Fuel, far: false });
            } else {
                blips.0.remove(&key);
            }
        }
    }
}

type Driven = (
    &'static mut Pedals,
    &'static Body,
    &'static Vehicle,
    Option<&'static mut Tank>,
    (Option<&'static Owner>, Option<&'static OffRoad>, Has<Own>, Has<Stalled>),
);

/// Whether this one has a tank that anybody looks at.
fn drinks(vehicle: &Vehicle, owner: Option<&Owner>, off_road: Option<&OffRoad>) -> bool {
    !vehicle.pedalled() && off_road.is_none() && vehicle.keeper != Keeper::Story && owner.is_none_or(|o| !LENDERS.contains(&o.0))
}

/// The engine of what the player drives.
fn runs(
    mut commands: Commands,
    mut fuel: ResMut<Fuel>,
    (clock, uses, mut gauge): (Res<Clock>, Res<Uses>, ResMut<Gauge>),
    player: Query<&Seated, With<Player>>,
    mut cars: Query<Driven>,
    stalled: Query<(Entity, &Vehicle), With<Stalled>>,
    (mut notice, mut hint, mut play): (MessageWriter<Notice>, MessageWriter<Hint>, MessageWriter<PlaySound>),
) {
    let driven = player.single().ok().filter(|s| s.seat == 0 && uses.0).map(|s| s.car);
    // Whoever else takes the wheel has some in a can.
    for (e, vehicle) in &stalled {
        if !uses.0 || driven != Some(e) && vehicle.seats[0].is_some() {
            commands.entity(e).try_remove::<Stalled>();
        }
    }
    let mut shows = None;
    if let Some(car) = driven
        && let Ok((mut pedals, body, vehicle, tank, (owner, off_road, own, stalled))) = cars.get_mut(car)
        && drinks(vehicle, owner, off_road)
    {
        if let Some(mut tank) = tank {
            let ahead = body.velocity.dot(Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()));
            if clock.dt > 0.0 && fuel.mission.is_none() && vehicle.shape > 0.0 && tank.litres > 0.0 {
                let burnt = tank::of(&vehicle.model).burns(ahead, pedals.drive, clock.dt);
                tank.litres = (tank.litres - burnt).max(0.0);
            }
            let (share, level) = (tank.share(), tank::level(tank.share()));
            let pulls = tank::pulls(share, clock.seconds);
            if !pulls {
                pedals.drive = tank::pedal(pedals.drive, ahead);
            }
            if pulls == stalled {
                if pulls {
                    commands.entity(car).try_remove::<Stalled>();
                } else {
                    commands.entity(car).try_insert(Stalled);
                }
            }
            if level > tank.told {
                let tell = |text: String| Notice { text, big: false, answer: false };
                if level == Level::Low {
                    let (i, off) = stations::nearest(flat(body.at));
                    notice.write(tell(format!("Low on fuel · {} is {} m away", STATIONS[i].name, (off / 10.0).round() * 10.0)));
                    let text = "Stop beside a pump and press {interact}. The map shows them.";
                    hint.write(Hint { id: "fuel-low".into(), title: "Fuel".into(), text: text.into() });
                } else {
                    notice.write(tell("Out of fuel".into()));
                    let text = "Filling stations sell cans. Hold {interact} beside the car to pour.";
                    hint.write(Hint { id: "fuel-out".into(), title: "Out of fuel".into(), text: text.into() });
                    play.write(sound("shutdown", body.at, 0.7));
                }
            }
            if level != tank.told {
                tank.told = level;
            }
            shows = Some(share);
        } else if !own {
            let share = fuel.dice.between(LEFT.0, LEFT.1);
            commands.entity(car).try_insert(Tank::new(&vehicle.model, Some(tank::of(&vehicle.model).litres * share)));
        }
    }
    gauge.set_if_neq(Gauge(shows));
}

fn story(mut fuel: ResMut<Fuel>, mut began: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>) {
    if let Some(mission) = began.read().last() {
        fuel.mission = Some(mission.id.clone());
    }
    for mission in ended.read() {
        if fuel.mission.as_deref() == Some(mission.id.as_str()) {
            fuel.mission = None;
        }
    }
}

/// A number may be given to another car later.
fn sold(mut fuel: ResMut<Fuel>, fleet: Res<Fleet>) {
    if fleet.is_changed() {
        fuel.tanks.retain(|id, _| fleet.0.contains(id));
    }
}

/// Writes the tanks into the save, and takes them out of one.
fn saves(
    mut commands: Commands,
    mut fuel: ResMut<Fuel>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut parts: ResMut<SaveParts>,
    tanks: Query<Entity, With<Tank>>,
    mut build: MessageWriter<Blocks>,
) {
    if saving.read().count() > 0 {
        let litres: BTreeMap<String, f64> =
            fuel.tanks.iter().map(|(id, l)| (id.to_string(), (f64::from(*l) * 10.0).round() / 10.0)).collect();
        if litres.is_empty() {
            parts.0.remove(KEY);
        } else {
            parts.0.insert(KEY.into(), serde_json::json!({ "tanks": litres }));
        }
    }
    if restored.read().count() == 0 {
        return;
    }
    fuel.tanks.clear();
    if let Some(saved) = parts.0.get(KEY).and_then(|p| p["tanks"].as_object()) {
        let litres = |v: &serde_json::Value| v.as_f64().map(|l| l as f32).filter(|l| l.is_finite() && *l >= 0.0);
        fuel.tanks.extend(saved.iter().filter_map(|(id, l)| Some((id.parse().ok()?, litres(l)?))));
    }
    (fuel.hose, fuel.can, fuel.poured, fuel.mission, fuel.crime) = (None, false, 0.0, None, f64::MIN);
    for e in &tanks {
        commands.entity(e).try_remove::<(Tank, Stalled)>();
    }
    for s in fuel.fires.clear() {
        build.write(burning::soot(s, &fuel.fires));
    }
}

/// Own cars have a tank from the start, and what is in it is remembered while they are in a garage.
fn keeps(
    mut commands: Commands,
    mut fuel: ResMut<Fuel>,
    fleet: Res<Fleet>,
    bare: Query<(Entity, &Own, &Vehicle, Option<&Owner>, Option<&OffRoad>), Without<Tank>>,
    changed: Query<(&Own, &Tank), Or<(Changed<Tank>, Changed<Own>)>>,
) {
    for (own, tank) in &changed {
        if fleet.0.contains(&own.0) {
            fuel.tanks.insert(own.0, tank.litres);
        }
    }
    for (e, own, vehicle, owner, off_road) in &bare {
        if drinks(vehicle, owner, off_road) {
            commands.entity(e).try_insert(Tank::new(&vehicle.model, fuel.tanks.get(&own.0).copied()));
        }
    }
}
