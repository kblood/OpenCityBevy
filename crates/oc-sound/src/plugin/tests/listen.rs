//! Renders the sounds of the listening page: real scenes through the real plugin and the real desk, into files. Nothing is
//! played and no device is opened. Lives on its own branch and is never joined to the game.

use super::*;
use std::{
    f32::consts::PI,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

/// Six blocks of the desk.
const STEP: f32 = 0.016;
const FRAME: usize = BLOCK * 6;

#[derive(Clone, Copy)]
struct Now {
    n: i32,
    /// Seconds, below 0 before the recording begins.
    t: f32,
}
impl Now {
    /// True in the one frame at `x` seconds.
    fn at(self, x: f32) -> bool {
        self.n == (x / STEP).round() as i32
    }
    /// True `count` times from `from` on, once every `every` seconds.
    fn beat(self, from: f32, every: f32, count: i32) -> bool {
        (0..count).any(|i| self.at(from + every * i as f32))
    }
}

type Play = Box<dyn FnMut(&mut Game, Now)>;
type Set = Box<dyn Fn(&mut Game) -> Play + Send + Sync>;

struct Take {
    id: &'static str,
    group: &'static str,
    title: &'static str,
    note: &'static str,
    /// Seconds before the recording, and of it.
    before: f32,
    seconds: f32,
    set: Set,
}

// ---- places -------------------------------------------------------------------------------------------------------------

/// A pavement between houses, a field, a jetty and the open bay.
const PAVEMENT: Vec3 = Vec3::new(7.0, 0.0, 0.0);
const FIELD: Vec3 = Vec3::new(150.0, 0.0, 0.0);
const JETTY: Vec3 = Vec3::new(700.0, 0.0, 0.0);
const QUAYSIDE: Vec3 = Vec3::new(611.0, 0.0, 0.0);
const BAY: Vec3 = Vec3::new(800.0, -2.0, 0.0);

fn town(district: &str) -> Town {
    let mut tile = road();
    tile.bounds = Bounds { min_x: -400.0, min_z: -400.0, max_x: 400.0, max_z: 400.0 };
    tile.roads = vec![Rect { x0: -5.0, z0: -400.0, x1: 5.0, z1: 400.0, kind: 0 }];
    let side = |x0, x1| Rect { x0, z0: -400.0, x1, z1: 400.0, kind: 0 };
    tile.slabs = vec![side(-10.0, -5.0), side(5.0, 10.0)];
    let house = |x| Obb::new(Vec3::new(x, 8.0, 0.0), Vec3::new(5.0, 16.0, 400.0), 0.0, 0.0, Kind::Solid);
    let folder = std::env::temp_dir().join(format!("oc-listen-{district}"));
    std::fs::create_dir_all(&folder).unwrap();
    let corners = "[-9999,-9999],[9999,-9999],[9999,9999],[-9999,9999]";
    let layout = format!(r#"{{"districts":[{{"profile":"{district}","polygon":[{corners}]}}]}}"#);
    std::fs::write(folder.join("layout.json"), layout).unwrap();
    Town {
        city: Arc::new(City { tiles: vec![tile], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 }),
        solids: Arc::new(Solids::from_boxes(vec![house(-15.0), house(15.0)])),
        folder,
    }
}

impl Game {
    fn put(&mut self, at: Vec3) -> Entity {
        let me = self.player();
        self.body(me, at, Vec3::ZERO);
        me
    }
    fn body(&mut self, who: Entity, at: Vec3, velocity: Vec3) {
        let mut body = self.0.world_mut().get_mut::<Body>(who).unwrap();
        (body.at, body.velocity) = (at, velocity);
        if velocity.xz().length() > 0.1 {
            body.yaw = velocity.x.atan2(velocity.z);
        }
    }
    fn studio(&mut self) -> Mut<'_, Studio> {
        self.0.world_mut().resource_mut::<Studio>()
    }
    fn volume(&mut self, change: impl FnOnce(&mut Volumes)) {
        change(&mut self.0.world_mut().resource_mut::<Volumes>());
    }
    fn ask(&mut self, name: &str, at: Option<Vec3>, volume: f32, pitch: f32) {
        self.tell(PlaySound { name: name.into(), at, volume, pitch });
    }
    fn vehicle(&mut self, car: Entity) -> Mut<'_, Vehicle> {
        self.0.world_mut().get_mut::<Vehicle>(car).unwrap()
    }
    fn pedals(&mut self, car: Entity, drive: f32, handbrake: bool) {
        *self.0.world_mut().get_mut::<Pedals>(car).unwrap() = Pedals { drive, steer: 0.0, handbrake };
    }
    fn hum(&mut self, who: Entity, sound: &'static str, volume: f32, pitch: f32) {
        self.0.world_mut().entity_mut(who).insert(Hum { sound, volume, pitch });
    }
    fn leave(&mut self, who: Entity, car: Entity) {
        self.0.world_mut().entity_mut(who).remove::<Seated>();
        self.vehicle(car).seats[0] = None;
        self.tell(GotOut { who, car });
    }
    fn look(&mut self, forward: Vec3) {
        self.0.world_mut().resource_mut::<View>().forward = forward;
    }
}

// ---- scenes -------------------------------------------------------------------------------------------------------------

fn set(f: impl Fn(&mut Game) -> Play + Send + Sync + 'static) -> Set {
    Box::new(f)
}

/// Sounds asked for by name, as the other systems ask: when, name, place from the player (`None`: in the head), volume, pitch.
type Ask = (f32, &'static str, Option<Vec3>, f32, f32);
fn asks<const N: usize>(list: [Ask; N]) -> Set {
    set(move |game| {
        game.put(PAVEMENT);
        Box::new(move |game, now| {
            for (when, name, at, volume, pitch) in &list {
                if now.at(*when) {
                    game.ask(name, at.map(|at| PAVEMENT + at), *volume, *pitch);
                }
            }
        })
    })
}

/// Something with wheels drives by on the street, from left to right, nearest in the middle of `seconds`.
fn pass(model: &'static str, kmh: f32, seconds: f32, drive: f32, change: fn(&mut Vehicle)) -> Set {
    set(move |game| {
        game.put(PAVEMENT);
        let car = game.car(model, Vec3::ZERO);
        game.vehicle(car).keeper = Keeper::Civilian;
        change(&mut game.vehicle(car));
        game.pedals(car, drive, false);
        let v = kmh / 3.6;
        Box::new(move |game, now| game.body(car, Vec3::new(2.0, 0.0, v * (seconds / 2.0 - now.t)), Vec3::NEG_Z * v))
    })
}

/// The player drives: `plan` gives the pedal, -1 to 1, by the time. Gets in when the recording is `enter` seconds old.
fn wheel(model: &'static str, enter: f32, pull: f32, top: f32, plan: fn(f32) -> f32) -> Set {
    set(move |game| {
        let me = game.put(PAVEMENT);
        let car = game.car(model, Vec3::new(2.0, 0.0, 200.0));
        game.body(me, Vec3::new(3.0, 0.0, 200.0), Vec3::ZERO);
        game.volume(|v| v.music = 0.0);
        let (mut v, mut z) = (0.0f32, 200.0);
        Box::new(move |game, now| {
            if now.at(enter) {
                game.enter(me, car);
            }
            let drive = if now.t > enter { plan(now.t) } else { 0.0 };
            v = (v + if drive > 0.0 { pull * drive * (1.0 - v / top) } else { drive * 8.0 - 0.6 } * STEP).max(0.0);
            z -= v * STEP;
            game.pedals(car, drive, false);
            game.body(car, Vec3::new(2.0, 0.0, z), Vec3::NEG_Z * v);
        })
    })
}

/// The player's car runs into something after a second.
fn crash(model: &'static str, speed: f32) -> Set {
    set(move |game| {
        let me = game.put(PAVEMENT);
        let car = game.car(model, Vec3::ZERO);
        game.enter(me, car);
        game.volume(|v| v.music = 0.0);
        Box::new(move |game, now| {
            let v = if now.t < 1.0 { speed } else { 0.0 };
            game.body(car, Vec3::new(2.0, 0.0, -v * (now.t - 1.0).min(0.0)), Vec3::NEG_Z * v);
            game.pedals(car, if now.t < 1.0 { 0.4 } else { 0.0 }, false);
            if now.at(1.0) {
                game.tell(Crash { car, other: None, speed, at: Vec3::new(2.0, 0.5, -2.0) });
            }
        })
    })
}

fn horn(model: &'static str) -> Set {
    set(move |game| {
        game.put(PAVEMENT);
        let car = game.car(model, PAVEMENT + Vec3::new(-5.0, 0.0, 0.0));
        Box::new(move |game, now| game.vehicle(car).horn = (0.2..0.45).contains(&now.t) || (0.8..1.9).contains(&now.t))
    })
}

/// Shots by the player, or by somebody `far` metres down the street.
fn shots(weapon: &'static str, far: f32, from: f32, every: f32, count: i32) -> Set {
    set(move |game| {
        let me = game.put(PAVEMENT);
        let (by, at) = if far > 0.0 { (game.person(PAVEMENT + Vec3::Z * far), PAVEMENT + Vec3::Z * far) } else { (me, PAVEMENT) };
        game.0.world_mut().entity_mut(by).insert(Wields(weapon));
        game.0.world_mut().resource_mut::<Held>().weapon = weapon.into();
        Box::new(move |game, now| {
            if now.beat(from, every, count) {
                let to = at + Vec3::new(-17.0, 1.5, 30.0);
                for i in 0..if weapon == "shotgun" { 9 } else { 1 } {
                    game.tell(Fired { by, from: at + Vec3::Y * 1.4, to: to + Vec3::Y * i as f32 * 0.1, hit: None });
                }
            }
        })
    })
}

/// The player on foot at `at`, at a speed, on wet or dry ground.
fn walk(at: Vec3, speed: f32, wet: f32) -> Set {
    set(move |game| {
        let me = game.put(at);
        game.0.world_mut().resource_mut::<Weather>().wet = wet;
        Box::new(move |game, now| game.body(me, at + Vec3::Z * speed * now.t, Vec3::Z * speed))
    })
}

/// A boat goes by the quay.
fn sail_by(model: &'static str, kmh: f32, seconds: f32, hum: (&'static str, f32, f32)) -> Set {
    set(move |game| {
        game.put(QUAYSIDE);
        game.look(Vec3::X);
        let boat = game.car(model, BAY);
        game.vehicle(boat).keeper = Keeper::Civilian;
        game.hum(boat, hum.0, hum.1, hum.2);
        let v = kmh / 3.6;
        Box::new(move |game, now| game.body(boat, Vec3::new(626.0, -2.0, v * (now.t - seconds / 2.0)), Vec3::Z * v))
    })
}

/// The player at the wheel of a boat, from the start to full throttle and back.
fn helm(model: &'static str, top: f32, hum: fn(f32) -> (&'static str, f32, f32)) -> Set {
    set(move |game| {
        let me = game.put(BAY + Vec3::Z);
        let boat = game.car(model, BAY);
        game.look(Vec3::Z);
        let (mut v, mut z, mut pull) = (0.0f32, 0.0, 0.0f32);
        Box::new(move |game, now| {
            if now.at(0.2) {
                game.enter(me, boat);
            }
            let goal = if (2.2..7.5).contains(&now.t) { 1.0 } else { 0.0 };
            pull += (goal - pull) * STEP / 0.35;
            v += (pull * top - v) * STEP / 1.6;
            z += v * STEP;
            if now.t > 0.2 {
                let (name, volume, pitch) = if model.contains("rowboat") { ("water", (v / 4.0).min(0.8), 1.2) } else { hum(pull) };
                game.hum(boat, name, volume, pitch);
            }
            game.body(boat, BAY + Vec3::Z * z, Vec3::Z * v);
        })
    })
}

fn outboard(p: f32) -> (&'static str, f32, f32) {
    ("bike_low", 0.45 + 0.45 * p, 0.55 + 0.6 * p)
}
fn jet(p: f32) -> (&'static str, f32, f32) {
    ("bike_low", 0.4 + 0.45 * p, 0.7 + 0.9 * p)
}
fn airprop(p: f32) -> (&'static str, f32, f32) {
    ("rotor", 0.4 + 0.6 * p, 1.1 + 0.9 * p)
}
fn inboard(p: f32) -> (&'static str, f32, f32) {
    ("idle_b", 0.6 + 0.4 * p, 0.5 + 0.6 * p)
}
fn rotor(turning: f32, p: f32) -> (&'static str, f32, f32) {
    ("rotor", turning * (0.6 + 0.3 * p), 0.45 + 0.5 * turning + 0.08 * p)
}
fn propeller(turning: f32, p: f32) -> (&'static str, f32, f32) {
    ("propeller", turning * (0.35 + 0.6 * p), 0.55 + 0.6 * p)
}

/// Something flies past over the field.
fn fly_by(model: &'static str, kmh: f32, height: f32, aside: f32, seconds: f32, hum: (&'static str, f32, f32)) -> Set {
    set(move |game| {
        game.put(FIELD);
        let craft = game.car(model, FIELD);
        game.hum(craft, hum.0, hum.1, hum.2);
        let v = kmh / 3.6;
        Box::new(move |game, now| {
            let z = v * (seconds / 2.0 - now.t);
            game.body(craft, FIELD + Vec3::new(-aside, height, z), Vec3::NEG_Z * v);
        })
    })
}

/// The city around the player, who stands still, or sits in a car.
fn air(district: &'static str, at: Vec3, hour: f32, weather: Weather, in_car: bool) -> Set {
    set(move |game| {
        let me = game.put(at);
        game.0.insert_resource(town(district)).insert_resource(weather);
        game.0.world_mut().resource_mut::<Clock>().hour = hour;
        game.studio().still = false;
        if in_car {
            let car = game.car("linden_saloon", at);
            game.0.world_mut().entity_mut(me).insert(Seated { car, seat: 1 });
            game.volume(|v| v.music = 0.0);
        }
        Box::new(|_, _| {})
    })
}
fn sky(rain: f32, wind: f32) -> Weather {
    Weather { rain, fog: 0.0, cloud: 0.5, wet: rain, wind: Vec2::new(wind, 0.0) }
}

/// Lightning strikes `distance` metres away at `when`.
fn thunder(distance: f32, when: f32, rain: f32) -> Set {
    let around = air("downtown", PAVEMENT, 15.0, sky(rain, 6.0), false);
    set(move |game| {
        let mut play = around(game);
        Box::new(move |game, now| {
            play(game, now);
            if now.at(when) {
                game.tell(Lightning { distance, strength: 1.0 });
            }
        })
    })
}

/// A car radio: tuned from the station before (or from "off") to this one as the recording begins, with news after a while.
fn station(index: usize) -> Set {
    set(move |game| {
        let me = game.put(PAVEMENT);
        let car = game.car("mote_hatch", Vec3::ZERO);
        game.enter(me, car);
        game.volume(|v| v.vehicles = 0.0);
        let all = radio::stations();
        let before = if index == 0 { String::new() } else { all[index - 1].name.clone() };
        let id = all[index].id.clone();
        // In the middle of a song.
        let calm = |t: &f64| {
            let air = all[index].on_air(*t);
            air.line.is_none() && air.at > 24.0 && air.left > 40.0 && all.iter().all(|s| s.on_air(*t).line.is_none())
        };
        let wall = (0..90_000).map(|i| 1.798e9 + i as f64).find(calm).unwrap();
        Box::new(move |game, now| {
            game.studio().wall = Some(wall + now.t as f64);
            let elsewhere = game.0.world().resource::<RadioNow>().station != before;
            let turn = now.at(0.0) || (-3.5..-1.0).contains(&now.t) && now.n % 2 == 0 && elsewhere;
            game.0.world_mut().resource_mut::<Pressed>().just = if turn { vec![Action::RadioNext] } else { vec![] };
            if now.at(1.0) {
                let text = "The harbour ferry is late again. Bring a book.".into();
                game.tell(RadioNews { station: id.clone(), text });
            }
        })
    })
}

/// The end of a song, the host's notes and mumbling, and the next song.
fn host(index: usize) -> Set {
    set(move |game| {
        let me = game.put(PAVEMENT);
        let car = game.car("mote_hatch", Vec3::ZERO);
        game.enter(me, car);
        game.volume(|v| v.vehicles = 0.0);
        let station = &radio::stations()[index];
        let name = station.name.clone();
        let wall = (0..90_000)
            .map(|i| 1.798e9 + i as f64 * 0.1)
            .find(|t| matches!(station.on_air(*t), a if a.line == Some(0) && a.at < 0.2))
            .unwrap();
        Box::new(move |game, now| {
            game.studio().wall = Some(wall - 2.0 + now.t as f64);
            let elsewhere = game.0.world().resource::<RadioNow>().station != name;
            let turn = now.t < -4.0 && now.n % 2 == 0 && elsewhere;
            game.0.world_mut().resource_mut::<Pressed>().just = if turn { vec![Action::RadioNext] } else { vec![] };
            // The words are made in the background, in real time.
            std::thread::sleep(Duration::from_micros(if now.t < 0.0 { 1500 } else { 0 }));
        })
    })
}

fn menu(play: fn(&mut Game, Now)) -> Set {
    set(move |game| {
        game.put(PAVEMENT);
        Box::new(play)
    })
}
fn show(game: &mut Game, owner: &str, chosen: usize) {
    let mut menu = game.0.world_mut().resource_mut::<Menu>();
    (menu.owner, menu.chosen) = (owner.into(), chosen);
}

// ---- the list -----------------------------------------------------------------------------------------------------------

/// For the measurements: somebody shoots, a police car howls or something blows up at a place seen from the player's.
fn shot_at(weapon: &'static str, away: Vec3) -> Set {
    set(move |game| {
        game.put(PAVEMENT);
        let by = game.person(PAVEMENT + away);
        game.0.world_mut().entity_mut(by).insert(Wields(weapon));
        Box::new(move |game, now| {
            if now.beat(0.2, 0.5, 3) {
                let from = PAVEMENT + away + Vec3::Y * 1.4;
                game.tell(Fired { by, from, to: from + Vec3::Z * 30.0, hit: None });
            }
        })
    })
}
fn siren_at(away: Vec3, in_car: bool) -> Set {
    set(move |game| {
        let me = game.put(PAVEMENT);
        if in_car {
            let car = game.car("linden_saloon", PAVEMENT);
            game.0.world_mut().entity_mut(me).insert(Seated { car, seat: 1 });
            game.volume(|v| v.music = 0.0);
        }
        let police = game.car("police_saloon", PAVEMENT + away);
        game.vehicle(police).siren = true;
        Box::new(|_, _| {})
    })
}
fn blast_at(away: Vec3) -> Set {
    set(move |game| {
        game.put(PAVEMENT);
        Box::new(move |game, now| {
            if now.at(0.2) {
                game.tell(Effect { kind: Fx::Blast, at: PAVEMENT + away, way: Vec3::Y, size: 1.0 });
            }
        })
    })
}

/// The musician plays a whole piece four metres away; two people listen.
fn concert(piece: u64) -> Set {
    set(move |game| {
        let (me, musician) = (game.put(PAVEMENT), game.person(PAVEMENT + Vec3::new(-3.0, 0.0, 2.6)));
        game.look(Vec3::NEG_X);
        game.0.world_mut().entity_mut(musician).insert((Pastime::Guitar, Person { role: Role::Civilian, seed: piece }));
        for z in [0.6, -0.4] {
            let listener = game.person(PAVEMENT + Vec3::new(-2.0, 0.0, z));
            let way = Vec3::new(-1.0, 0.0, 2.6 - z);
            game.0.world_mut().get_mut::<Body>(listener).unwrap().yaw = way.x.atan2(way.z);
        }
        let _ = me;
        Box::new(|_, _| {})
    })
}

/// In from the street, where a car goes by every four seconds, and out again.
fn shop(kind: &'static str, rain: f32) -> Set {
    let around = air("downtown", PAVEMENT, 14.0, sky(rain, 3.0), false);
    set(move |game| {
        let mut play = around(game);
        let me = game.0.world_mut().query_filtered::<Entity, With<Player>>().single(game.0.world()).unwrap();
        game.0.insert_resource(Inside { kind: Room::of(kind), low: Vec3::new(10.2, 0.1, -5.0), high: Vec3::new(19.8, 3.6, 5.0) });
        let cars = [0, 1].map(|_| game.car("linden_saloon", Vec3::ZERO));
        cars.iter().for_each(|car| game.vehicle(*car).keeper = Keeper::Civilian);
        Box::new(move |game, now| {
            play(game, now);
            let x = 7.0 + 7.0 * ((now.t - 3.0) / 2.5).clamp(0.0, 1.0) - 7.0 * ((now.t - 14.0) / 2.5).clamp(0.0, 1.0);
            let walks = (3.0..5.5).contains(&now.t) || (14.0..16.5).contains(&now.t);
            game.body(me, Vec3::new(x, 0.18, 0.0), if walks { Vec3::X * 2.8 } else { Vec3::ZERO });
            for (i, car) in cars.iter().enumerate() {
                let z = ((now.t + 8.0 + 4.0 * i as f32) * 14.0).rem_euclid(112.0) - 56.0;
                game.body(*car, Vec3::new(2.0, 0.0, z), Vec3::Z * 14.0);
            }
        })
    })
}

fn takes() -> Vec<Take> {
    let mut all = vec![];
    let mut add = |group, id, title, note, before, seconds, set| all.push(Take { id, group, title, note, before, seconds, set });
    let plain: fn(&mut Vehicle) = |_| {};

    let g = "Biler og motorcykler";
    add(g, "bil-lille", "Lille bil kører forbi", "50 km/t, fem meter fra dig", 1.0, 6.0, pass("mote_hatch", 50.0, 6.0, 0.0, plain));
    add(g, "bil-sedan", "Almindelig bil kører forbi", "50 km/t", 1.0, 6.0, pass("linden_saloon", 50.0, 6.0, 0.0, plain));
    add(g, "bil-suv", "Stor bil (SUV) kører forbi", "50 km/t", 1.0, 6.0, pass("halden_suv", 50.0, 6.0, 0.0, plain));
    add(g, "bil-varevogn", "Varevogn kører forbi", "45 km/t", 1.0, 6.0, pass("tolvan_box", 45.0, 6.0, 0.0, plain));
    add(g, "bil-coupe", "Hurtig bil med gas på kører forbi", "90 km/t", 1.0, 5.0, pass("vireo_coupe", 90.0, 5.0, 0.8, plain));
    add(g, "bil-sport", "Sportsvogn med fuld gas kører forbi", "140 km/t", 1.0, 4.5, pass("skarv_gt", 140.0, 4.5, 1.0, plain));
    add(g, "mc-forbi", "Motorcykel kører forbi", "80 km/t med gas på", 1.0, 5.0, pass("basalt_roadster", 80.0, 5.0, 0.7, plain));
    let bicycle = |drive| pass("tallow_bicycle", 18.0, 5.0, drive, plain);
    add(g, "cykel-trampe", "Cykel kører forbi, rytteren træder", "18 km/t", 1.0, 5.0, bicycle(0.6));
    add(g, "cykel-friloeb", "Cykel kører forbi i friløb", "Kun navets klikken", 1.0, 5.0, bicycle(0.0));
    let plan = |t: f32| if (2.5..9.5).contains(&t) { 1.0 } else { 0.0 };
    add(g, "bil-start", "Du sætter dig ind, starter og kører", "Lille bil: dør, startmotor, fuld gas og slip", 0.5, 12.0, {
        wheel("mote_hatch", 0.2, 4.2, 42.0, plan)
    });
    add(g, "sport-start", "Du kører sportsvognen", "Fuld gas gennem gearene og slip", 0.5, 12.0, wheel("skarv_gt", 0.2, 8.0, 65.0, plan));
    add(g, "mc-start", "Du kører motorcyklen", "Start, fuld gas gennem gearene og slip", 0.5, 12.0, {
        wheel("basalt_roadster", 0.2, 8.5, 60.0, plan)
    });
    add(g, "bil-stop", "Du slukker bilen og stiger ud", "Tomgang, motoren slukkes, døren smækkes", 3.0, 4.0, {
        set(|game| {
            let me = game.put(PAVEMENT);
            let car = game.car("mote_hatch", Vec3::new(5.0, 0.0, 0.0));
            game.enter(me, car);
            game.volume(|v| v.music = 0.0);
            Box::new(move |game, now| {
                if now.at(1.2) {
                    game.leave(me, car);
                }
            })
        })
    });
    add(g, "bil-blink", "Blinklys, når du selv kører", "Bilen holder i tomgang", 3.0, 4.0, {
        set(|game| {
            let me = game.put(PAVEMENT);
            let car = game.car("mote_hatch", Vec3::new(5.0, 0.0, 0.0));
            game.enter(me, car);
            game.volume(|v| v.music = 0.0);
            game.vehicle(car).blinker = 1;
            Box::new(|_, _| {})
        })
    });
    add(g, "hvin", "Dækkene hviner i et udskrid", "En bil otte meter væk, først hårdt og så til stop", 0.5, 4.0, {
        set(|game| {
            game.put(PAVEMENT);
            let car = game.car("vireo_coupe", Vec3::ZERO);
            game.vehicle(car).keeper = Keeper::Civilian;
            game.pedals(car, 0.0, true);
            Box::new(move |game, now| {
                let v = (18.0 - 5.0 * now.t.max(0.0)).max(0.0);
                game.body(car, Vec3::new(1.0, 0.0, 20.0 - 14.0 * now.t), Vec3::NEG_Z * v);
                let mut body = game.0.world_mut().get_mut::<Body>(car).unwrap();
                body.yaw = PI + 0.6;
            })
        })
    });
    add(g, "horn-lille", "Horn: lille bil og motorcykel", "Et kort og et langt dyt", 0.3, 2.6, horn("mote_hatch"));
    add(g, "horn-mellem", "Horn: almindelig bil og sportsvogn", "Et kort og et langt dyt", 0.3, 2.6, horn("linden_saloon"));
    add(g, "horn-suv", "Horn: stor bil", "Et kort og et langt dyt", 0.3, 2.6, horn("halden_suv"));
    add(g, "horn-lastbil", "Horn: varevogn, bus og lastbil", "Et kort og et langt dyt", 0.3, 2.6, horn("tolvan_box"));
    add(
        g,
        "horn-dyt",
        "Kort dyt fra en bil i missionerne",
        "Otte meter væk",
        0.0,
        1.5,
        asks([(0.2, "horn", Some(Vec3::new(-8.0, 0.8, 0.0)), 1.0, 1.0)]),
    );
    add(g, "sammenstoed-let", "Sammenstød: let", "Du kører ind i noget med 15 km/t", 3.0, 3.0, crash("mote_hatch", 4.2));
    add(g, "sammenstoed-mellem", "Sammenstød: mellem", "35 km/t", 3.0, 3.5, crash("mote_hatch", 9.7));
    add(g, "sammenstoed-haardt", "Sammenstød: hårdt", "80 km/t", 3.0, 4.0, crash("mote_hatch", 22.0));
    add(g, "mc-styrt", "Motorcyklen vælter", "40 km/t", 3.0, 3.5, crash("basalt_roadster", 11.0));
    add(g, "paakoersel", "En bil rammer en fodgænger", "Otte meter væk", 0.0, 2.0, {
        set(|game| {
            let me = game.put(PAVEMENT);
            let car = game.car("linden_saloon", Vec3::new(0.0, 0.0, 2.0));
            Box::new(move |game, now| {
                if now.at(0.3) {
                    game.tell(Struck { who: me, car, speed: 9.0, at: Vec3::new(-1.0, 0.8, 0.0) });
                }
            })
        })
    });
    add(
        g,
        "punktering",
        "Et dæk springer",
        "Fem meter væk",
        0.0,
        2.0,
        asks([(0.2, "tyre_burst", Some(Vec3::new(-5.0, 0.3, 0.0)), 0.9, 1.0)]),
    );
    add(
        g,
        "bilrude",
        "En bilrude går i stykker",
        "Fem meter væk",
        0.0,
        2.5,
        asks([(0.2, "glass_large", Some(Vec3::new(-5.0, 1.0, 0.0)), 0.7, 1.1)]),
    );
    add(g, "bilbrand", "En bil bryder i brand", "Seks meter væk", 0.0, 6.0, {
        set(|game| {
            game.put(PAVEMENT);
            let at = PAVEMENT + Vec3::X * -6.0;
            let car = game.car("linden_saloon", at);
            Box::new(move |game, now| {
                if now.at(0.4) {
                    game.vehicle(car).on_fire = true;
                    game.ask("fire_start", Some(at), 0.9, 1.0);
                }
            })
        })
    });
    let blast = |far: f32| {
        set(move |game| {
            game.put(PAVEMENT);
            Box::new(move |game, now| {
                if now.at(0.3) {
                    game.tell(Effect { kind: Fx::Blast, at: PAVEMENT + Vec3::Z * far, way: Vec3::Y, size: 1.0 });
                }
            })
        })
    };
    add(g, "eksplosion-naer", "En bil eksploderer tæt på", "15 meter væk", 0.0, 5.0, blast(15.0));
    add(g, "eksplosion-fjern", "En bil eksploderer langt væk", "200 meter væk", 0.0, 5.5, blast(200.0));
    add(g, "garageport", "Garageport", "Tre meter væk", 0.0, 3.0, asks([(0.2, "garage-door", Some(Vec3::new(-3.0, 1.0, 0.0)), 1.0, 1.0)]));
    add(g, "maling", "Værksted: bilen males", "Lige ved dig", 0.0, 2.5, asks([(0.2, "spray", Some(Vec3::Y), 1.0, 1.0)]));
    add(g, "vaerktoej", "Værksted: bilen repareres", "Lige ved dig", 0.0, 1.8, asks([(0.2, "wrench", Some(Vec3::Y), 1.0, 1.0)]));

    let g = "Våben";
    add(g, "pistol", "Din pistol", "Tre skud i en gade", 0.0, 3.5, shots("pistol", 0.0, 0.2, 0.5, 3));
    add(g, "maskinpistol", "Din maskinpistol", "En salve på 10 skud", 0.0, 3.0, shots("smg", 0.0, 0.2, 0.075, 10));
    add(g, "haglgevaer", "Dit haglgevær", "To skud", 0.0, 4.0, shots("shotgun", 0.0, 0.2, 0.78, 2));
    add(g, "riffel", "Din riffel", "En salve på 8 skud", 0.0, 3.5, shots("rifle", 0.0, 0.2, 0.086, 8));
    add(g, "pistol-25", "En anden skyder med pistol", "25 meter væk i gaden", 0.0, 3.5, shots("pistol", 25.0, 0.2, 0.5, 3));
    add(g, "riffel-60", "En anden skyder med riffel", "60 meter væk", 0.0, 3.5, shots("rifle", 60.0, 0.2, 0.086, 6));
    add(g, "haglgevaer-60", "En anden skyder med haglgevær", "60 meter væk", 0.0, 4.0, shots("shotgun", 60.0, 0.2, 0.78, 2));
    add(g, "pistol-250", "Skud langt væk i byen", "Pistol, 250 meter væk", 0.0, 3.5, shots("pistol", 250.0, 0.2, 0.5, 3));
    add(g, "ramt-mur", "Skud rammer muren ved siden af dig", "Fire skud", 0.0, 2.5, {
        set(|game| {
            game.put(PAVEMENT);
            Box::new(|game, now| {
                for i in 0..4 {
                    if now.at(0.2 + 0.4 * i as f32) {
                        game.ask("ricochet", Some(PAVEMENT + Vec3::new(2.0, 1.5, 1.0 + i as f32)), 0.8, 1.2);
                    }
                }
            })
        })
    });
    add(g, "ramt-bil", "Skud rammer en bil", "Pistol, bilen er seks meter væk", 0.0, 3.0, {
        set(|game| {
            let me = game.put(PAVEMENT);
            let at = PAVEMENT + Vec3::X * -6.0;
            game.car("linden_saloon", at);
            game.0.world_mut().resource_mut::<Held>().weapon = "pistol".into();
            Box::new(move |game, now| {
                if now.beat(0.2, 0.5, 3) {
                    game.tell(Fired { by: me, from: PAVEMENT + Vec3::Y * 1.4, to: at + Vec3::Y, hit: None });
                }
            })
        })
    });
    add(g, "vaaben-frem", "Du tager et våben frem", "", 0.0, 1.2, asks([(0.2, "weapon_draw", Some(Vec3::Y), 0.5, 1.0)]));
    add(g, "lad-magasin", "Du lader med magasin", "Magasinet ud og et nyt i", 0.0, 2.2, {
        asks([(0.2, "reload_out", Some(Vec3::Y), 0.6, 1.0), (1.35, "reload_in", Some(Vec3::Y), 0.6, 1.0)])
    });
    add(g, "lad-patroner", "Du lader haglgeværet", "Tre patroner, en ad gangen", 0.0, 2.2, {
        asks([
            (0.2, "shell_in", Some(Vec3::Y), 0.6, 1.0),
            (0.68, "shell_in", Some(Vec3::Y), 0.6, 1.0),
            (1.16, "shell_in", Some(Vec3::Y), 0.6, 1.0),
        ])
    });
    add(g, "tomt-vaaben", "Våbnet er tomt", "Klik", 0.0, 1.0, asks([(0.2, "dry_fire", Some(Vec3::Y), 0.6, 1.0)]));
    add(g, "sving-naeve", "Et slag i luften, med næven", "", 0.0, 1.2, asks([(0.2, "whoosh", Some(Vec3::Y), 0.4, 1.0)]));
    add(g, "sving-bat", "Et slag i luften, med bat", "", 0.0, 1.2, asks([(0.2, "whoosh", Some(Vec3::Y), 0.7, 1.0)]));
    let hits: [Ask; 6] = [
        (0.2, "whoosh", Some(Vec3::Y), 0.4, 1.0),
        (0.35, "hit_blunt", Some(Vec3::new(-1.2, 1.4, 0.0)), 1.0, 1.0),
        (1.0, "whoosh", Some(Vec3::Y), 0.4, 1.0),
        (1.15, "hit_blunt", Some(Vec3::new(-1.2, 1.4, 0.0)), 1.0, 1.0),
        (1.8, "whoosh", Some(Vec3::Y), 0.4, 1.0),
        (1.95, "hit_blunt", Some(Vec3::new(-1.2, 1.4, 0.0)), 1.0, 1.0),
    ];
    add(g, "slag", "Tre slag, der rammer", "Næver", 0.0, 2.8, asks(hits));
    add(g, "blokering", "Et slag bliver blokeret", "", 0.0, 1.5, asks([(0.2, "block", Some(Vec3::new(-1.0, 1.4, 0.0)), 0.7, 1.0)]));

    let g = "Politi";
    let siren: fn(&mut Vehicle) = |v| (v.siren, v.keeper) = (true, Keeper::Police);
    add(g, "politi-forbi", "Politibil med sirene kører forbi", "90 km/t", 1.0, 9.0, pass("police_saloon", 90.0, 9.0, 0.6, siren));
    add(g, "politi-sirene", "Sirenen fra en politibil, der holder stille", "15 meter væk, alle tre mønstre", 0.5, 15.0, {
        set(|game| {
            game.put(PAVEMENT);
            let car = game.car("police_saloon", Vec3::new(2.0, 0.0, 14.0));
            game.vehicle(car).siren = true;
            Box::new(|_, _| {})
        })
    });
    add(g, "politi-fjern", "Sirene langt væk", "110 meter væk om hjørnet, bag husene", 0.5, 6.0, {
        set(|game| {
            game.put(PAVEMENT);
            let car = game.car("police_saloon", Vec3::new(40.0, 0.0, 105.0));
            game.vehicle(car).siren = true;
            Box::new(|_, _| {})
        })
    });
    add(
        g,
        "politi-i-bil",
        "Politiet jagter dig, mens du kører",
        "Sirenen 15 meter bag din bil, som du hører den inde i bilen",
        3.0,
        7.0,
        {
            set(move |game| {
                let me = game.put(PAVEMENT);
                let (own, police) = (game.car("linden_saloon", Vec3::ZERO), game.car("police_saloon", Vec3::ZERO));
                game.enter(me, own);
                game.volume(|v| v.music = 0.0);
                siren(&mut game.vehicle(police));
                game.pedals(own, 0.7, false);
                game.pedals(police, 0.7, false);
                Box::new(move |game, now| {
                    let z = 100.0 - 25.0 * now.t;
                    game.body(own, Vec3::new(2.0, 0.0, z), Vec3::NEG_Z * 25.0);
                    game.body(police, Vec3::new(2.0, 0.0, z + 15.0), Vec3::NEG_Z * 25.0);
                })
            })
        },
    );
    add(g, "politi-radio", "Politiradioen bipper", "Når du får en stjerne, eller centralen melder noget", 0.0, 1.0, {
        menu(|game, now| {
            if now.at(0.2) {
                game.0.world_mut().resource_mut::<Wanted>().stars = 1;
            }
        })
    });
    add(g, "politi-skud", "En betjent skyder efter dig", "15 meter væk, fire skud", 0.0, 3.5, shots("pistol", 15.0, 0.2, 0.45, 4));
    add(g, "politi-haandjern", "Håndjern", "", 0.0, 1.2, asks([(0.2, "cuffs", Some(Vec3::Y), 1.0, 1.0)]));
    add(g, "politi-vaelter", "Politiet slår en spærring eller et mål til skrot", "Ti meter væk", 0.0, 2.5, {
        asks([(0.2, "crunch", Some(Vec3::new(-10.0, 0.3, 0.0)), 1.0, 1.0)])
    });
    add(g, "politi-helikopter", "Politihelikopteren kredser over dig", "35 meter oppe", 1.0, 9.0, {
        set(|game| {
            game.put(FIELD);
            let heli = game.car("kestrel_heli", FIELD);
            game.hum(heli, "rotor", 1.0, 1.0);
            Box::new(move |game, now| {
                let a = now.t * 0.6;
                let at = FIELD + Vec3::new(30.0 * a.cos(), 35.0, 30.0 * a.sin());
                game.body(heli, at, Vec3::new(-a.sin(), 0.0, a.cos()) * 18.0);
            })
        })
    });
    add(g, "alarm-sted", "Alarmen går et bevogtet sted", "40 meter væk", 0.0, 5.0, {
        set(|game| {
            game.put(PAVEMENT);
            Box::new(|game, now| {
                if now.at(0.2) {
                    game.tell(Alarm { at: PAVEMENT + Vec3::Z * 40.0, kind: AlarmKind::Siren, by: None, reach: 150.0 });
                }
            })
        })
    });
    add(g, "alarm-hyler", "Hylende alarm i et skjulested", "20 meter væk, bliver ved", 0.5, 6.0, {
        set(|game| {
            game.put(PAVEMENT);
            let e = game.person(PAVEMENT + Vec3::Z * 20.0);
            game.hum(e, "klaxon", 0.8, 1.0);
            Box::new(|_, _| {})
        })
    });

    let g = "Både og vand";
    add(
        g,
        "speedbaad-forbi",
        "Speedbåd sejler forbi kajen",
        "55 km/t, 15 meter ude",
        1.0,
        8.0,
        sail_by("skerry_speedboat", 55.0, 8.0, outboard(0.8)),
    );
    add(g, "vandscooter-forbi", "Vandscooter sejler forbi", "60 km/t", 1.0, 7.0, sail_by("gannet_jetski", 60.0, 7.0, jet(0.8)));
    add(g, "sumpbaad-forbi", "Sumpbåd med propel sejler forbi", "60 km/t", 1.0, 8.0, sail_by("reed_airboat", 60.0, 8.0, airprop(0.8)));
    add(g, "gummibaad-forbi", "Gummibåd sejler forbi", "50 km/t", 1.0, 7.0, sail_by("harbour_rib", 50.0, 7.0, outboard(0.7)));
    add(g, "kutter-forbi", "Fiskekutter sejler forbi", "18 km/t", 1.0, 10.0, sail_by("cormorant_trawler", 18.0, 10.0, inboard(0.6)));
    add(g, "yacht-forbi", "Motoryacht sejler forbi", "35 km/t", 1.0, 9.0, sail_by("heron_cruiser", 35.0, 9.0, inboard(0.7)));
    add(
        g,
        "patruljebaad-forbi",
        "Politiets patruljebåd sejler forbi",
        "50 km/t",
        1.0,
        8.0,
        sail_by("harbour_patrol", 50.0, 8.0, inboard(0.9)),
    );
    add(g, "patruljebaad-sirene", "Politiets patruljebåd med sirene", "50 km/t, 15 meter ude", 1.0, 9.0, {
        let sail = sail_by("harbour_patrol", 50.0, 9.0, ("diesel", 0.96, 1.26));
        set(move |game| {
            let mut play = sail(game);
            let mut boats = game.0.world_mut().query::<&mut Vehicle>();
            boats.iter_mut(game.0.world_mut()).for_each(|mut boat| (boat.siren, boat.keeper) = (true, Keeper::Police));
            Box::new(move |game, now| play(game, now))
        })
    });
    add(g, "sejlbaad-forbi", "Sejlbåd sejler forbi", "14 km/t", 1.0, 8.0, sail_by("tern_sloop", 14.0, 8.0, ("water", 0.8, 1.2)));
    add(g, "speedbaad-du", "Du sejler speedbåden", "Start, fuld gas og slip", 0.5, 10.0, helm("skerry_speedboat", 17.0, outboard));
    add(g, "vandscooter-du", "Du sejler vandscooteren", "Start, fuld gas og slip", 0.5, 10.0, helm("gannet_jetski", 18.0, jet));
    add(g, "sumpbaad-du", "Du sejler sumpbåden", "Start, fuld gas og slip", 0.5, 10.0, helm("reed_airboat", 17.0, airprop));
    add(g, "kutter-du", "Du sejler fiskekutteren", "Start, fuld gas og slip", 0.5, 10.0, helm("cormorant_trawler", 6.0, inboard));
    add(g, "robaad-du", "Du ror robåden", "", 0.5, 10.0, helm("otter_rowboat", 2.5, inboard));
    add(g, "baad-stoed", "Båden støder på noget", "Skroget rammer kajen med 30 km/t", 2.0, 3.0, {
        set(|game| {
            let me = game.put(BAY);
            let boat = game.car("skerry_speedboat", BAY);
            game.enter(me, boat);
            game.hum(boat, "bike_low", 0.6, 0.75);
            Box::new(move |game, now| {
                if now.at(0.5) {
                    game.tell(Crash { car: boat, other: None, speed: 8.3, at: BAY });
                }
            })
        })
    });
    add(g, "plask-lille", "Lille plask", "Noget falder i vandet fem meter væk", 0.0, 2.0, {
        set(|game| {
            game.put(QUAYSIDE);
            Box::new(|game, now| {
                if now.at(0.2) {
                    game.tell(Effect { kind: Fx::Splash, at: Vec3::new(616.0, -2.0, 0.0), way: Vec3::Y, size: 0.8 });
                }
            })
        })
    });
    add(g, "plask-stort", "Stort plask", "En bil ryger i vandet ti meter væk", 0.0, 3.5, {
        set(|game| {
            game.put(QUAYSIDE);
            Box::new(|game, now| {
                if now.at(0.2) {
                    game.tell(Effect { kind: Fx::Splash, at: Vec3::new(621.0, -2.0, 0.0), way: Vec3::Y, size: 2.0 });
                }
            })
        })
    });
    add(g, "svoemme", "Du svømmer", "Med hovedet oppe", 1.0, 5.0, {
        set(|game| {
            let me = game.put(BAY);
            Box::new(move |game, now| {
                game.body(me, BAY + Vec3::new(0.0, -1.46, 1.4 * now.t), Vec3::Z * 1.4);
                if now.beat(0.3, 1.1, 5) {
                    game.tell(Effect { kind: Fx::Splash, at: BAY + Vec3::Z * 1.4 * now.t, way: Vec3::Y, size: 0.3 });
                }
            })
        })
    });
    add(g, "dykke", "Du dykker og kommer op igen", "Ned, under vandet, op og et gisp", 1.0, 8.0, {
        set(|game| {
            let me = game.put(BAY);
            Box::new(move |game, now| {
                let y = if (1.0..6.0).contains(&now.t) { -4.0 } else { -1.46 };
                game.body(me, BAY + Vec3::new(0.0, y, now.t), Vec3::Z);
                if now.at(6.1) {
                    game.ask("gasp", Some(BAY + Vec3::new(0.0, 0.14, now.t)), 0.8, 1.0);
                }
            })
        })
    });

    let g = "Fly og helikoptere";
    add(g, "heli-start", "Helikopter starter og letter", "15 meter fra dig", 0.0, 12.0, {
        set(|game| {
            game.put(FIELD);
            let heli = game.car("kestrel_heli", FIELD);
            Box::new(move |game, now| {
                let turning = (now.t / 6.0).clamp(0.0, 1.0);
                let up = (now.t - 7.0).max(0.0);
                let (name, volume, pitch) = rotor(turning, up.min(1.0));
                if turning > 0.08 {
                    game.hum(heli, name, volume, pitch);
                }
                let velocity = Vec3::new(0.0, up * 2.0, -up * 2.0);
                game.body(heli, FIELD + Vec3::new(-15.0, up * up, -up * up), velocity);
            })
        })
    });
    add(
        g,
        "heli-forbi",
        "Helikopter flyver forbi",
        "120 km/t, 35 meter oppe",
        1.0,
        10.0,
        fly_by("osprey_heli", 120.0, 35.0, 10.0, 10.0, rotor(1.0, 0.8)),
    );
    add(g, "heli-fjern", "Helikopter langt væk", "300 meter væk", 1.0, 6.0, fly_by("osprey_heli", 40.0, 60.0, 290.0, 6.0, rotor(1.0, 0.8)));
    add(
        g,
        "fly-forbi",
        "Propelfly flyver forbi",
        "200 km/t, 30 meter oppe",
        1.0,
        8.0,
        fly_by("plover_plane", 200.0, 30.0, 10.0, 8.0, propeller(1.0, 0.8)),
    );
    add(
        g,
        "stuntfly-forbi",
        "Stuntfly flyver tæt forbi",
        "300 km/t, 20 meter oppe",
        1.0,
        7.0,
        fly_by("swift_stunt", 300.0, 20.0, 10.0, 7.0, propeller(1.0, 1.0)),
    );
    add(
        g,
        "tomotors-forbi",
        "Tomotors fly flyver forbi",
        "250 km/t",
        1.0,
        8.0,
        fly_by("courier_twin", 250.0, 40.0, 10.0, 8.0, propeller(1.0, 0.8)),
    );
    add(
        g,
        "ultralet-forbi",
        "Ultralet fly flyver forbi",
        "80 km/t",
        1.0,
        8.0,
        fly_by("drift_ultralight", 80.0, 20.0, 10.0, 8.0, propeller(1.0, 0.8)),
    );
    add(g, "fly-du", "Du starter flyet og letter", "Hjulene ruller på banen, til du er i luften", 0.5, 12.0, {
        set(|game| {
            let me = game.put(FIELD);
            let plane = game.car("plover_plane", FIELD);
            game.enter(me, plane);
            let (mut v, mut z) = (0.0f32, 0.0);
            Box::new(move |game, now| {
                let turning = ((now.t + 0.5) / 2.0).clamp(0.1, 1.0);
                let p = ((now.t - 2.5) / 1.5).clamp(0.0, 1.0);
                let (name, volume, pitch) = propeller(turning, p);
                game.hum(plane, name, volume, pitch);
                v += p * 5.0 * STEP;
                z -= v * STEP;
                let up = (now.t - 9.0).max(0.0) * 4.0;
                game.body(plane, FIELD + Vec3::new(0.0, up, z), Vec3::NEG_Z * v);
            })
        })
    });
    add(g, "stall", "Advarsel: flyet mister opdriften", "Tuden i dit cockpit", 1.0, 3.5, {
        set(|game| {
            let me = game.put(FIELD);
            let plane = game.car("plover_plane", FIELD);
            game.enter(me, plane);
            game.hum(plane, "propeller", 0.65, 0.85);
            Box::new(move |game, now| {
                game.body(plane, FIELD + Vec3::new(0.0, 80.0, -25.0 * now.t), Vec3::NEG_Z * 25.0);
                if now.beat(0.5, 0.45, 5) {
                    game.ask("stall", None, 0.6, 1.0);
                }
            })
        })
    });
    add(g, "vandfly", "Vandfly lander på vandet", "Plask og vand langs pontonerne", 1.0, 7.0, {
        set(|game| {
            game.put(QUAYSIDE);
            game.look(Vec3::X);
            let plane = game.car("pelican_seaplane", BAY);
            let (name, volume, pitch) = propeller(1.0, 0.2);
            game.hum(plane, name, volume, pitch);
            let mut z = -60.0f32;
            Box::new(move |game, now| {
                let v = (28.0 - 3.0 * now.t.max(0.0)).max(0.0);
                z += v * STEP;
                let at = Vec3::new(631.0, -2.0 + (2.0 - now.t).max(0.0) * 3.0, z);
                game.body(plane, at, Vec3::Z * v);
                if now.at(2.0) {
                    game.ask("splash", Some(at), 1.0, 0.7);
                }
            })
        })
    });
    add(g, "faldskaerm", "Du lander med faldskærm", "", 0.0, 1.5, asks([(0.2, "hit_blunt", Some(Vec3::ZERO), 0.5, 0.6)]));

    let g = "Militær";
    add(g, "army-lastbil", "Militærlastbil kører forbi", "50 km/t", 1.0, 7.0, pass("army_truck", 50.0, 7.0, 0.5, plain));
    add(g, "army-spejder", "Pansret spejdervogn kører forbi", "60 km/t", 1.0, 6.5, pass("army_scout", 60.0, 6.5, 0.5, plain));
    add(g, "army-baelte", "Bæltekøretøj kører forbi", "35 km/t", 1.0, 9.0, pass("army_tracked", 35.0, 9.0, 0.6, plain));
    add(g, "army-baelte-du", "Du kører bæltekøretøjet", "Start, fuld gas og slip", 0.5, 11.0, wheel("army_tracked", 0.2, 2.5, 14.0, plan));
    add(
        g,
        "army-gevaer",
        "Maskingeværet på et militærkøretøj",
        "20 meter væk, en salve på 8 skud",
        0.0,
        3.5,
        shots("army_scout", 20.0, 0.2, 0.11, 8),
    );
    add(g, "army-gevaer-fjern", "Maskingeværet langt væk", "150 meter væk", 0.0, 4.0, shots("army_scout", 150.0, 0.2, 0.11, 8));
    add(g, "army-kanon", "Kanonen skyder", "30 meter væk, granaten rammer 80 meter væk", 0.0, 5.5, {
        asks([(0.2, "cannon", Some(Vec3::new(-6.0, 2.0, 30.0)), 1.0, 1.0), (1.0, "explosion", Some(Vec3::new(-6.0, 0.0, -80.0)), 1.0, 1.0)])
    });
    add(g, "army-roeg", "Røggranat", "Otte meter væk", 0.0, 4.0, asks([(0.2, "smoke", Some(Vec3::new(-8.0, 0.5, 0.0)), 1.0, 1.0)]));
    add(
        g,
        "army-heli",
        "Militærhelikopter flyver forbi",
        "130 km/t, 40 meter oppe",
        1.0,
        10.0,
        fly_by("army_heli", 130.0, 40.0, 10.0, 10.0, rotor(1.0, 1.0)),
    );
    add(
        g,
        "army-port",
        "Porten til basen",
        "Otte meter væk",
        0.0,
        2.0,
        asks([(0.2, "metal_medium", Some(Vec3::new(-8.0, 1.0, 0.0)), 1.0, 1.0)]),
    );
    add(g, "army-radio", "Militærets melding i radioen", "Dybere bip end politiets", 0.0, 1.0, asks([(0.2, "scanner", None, 1.0, 0.8)]));

    let g = "Mennesker";
    add(g, "gang-fortov", "Du går på fortovet", "", 1.0, 4.0, walk(PAVEMENT, 1.8, 0.0));
    add(g, "loeb-fortov", "Du løber på fortovet", "", 1.0, 4.0, walk(PAVEMENT, 5.5, 0.0));
    add(g, "loeb-vaadt", "Du løber på vådt fortov", "", 1.0, 4.0, walk(PAVEMENT, 5.5, 1.0));
    add(g, "gang-graes", "Du går på græs", "", 1.0, 4.0, walk(FIELD, 1.8, 0.0));
    add(g, "loeb-trae", "Du løber på en bådebro", "", 1.0, 4.0, walk(JETTY, 5.0, 0.0));
    add(g, "gang-vand", "Du går i vand ved stranden", "", 1.0, 5.0, walk(Vec3::new(640.0, -2.5, -400.0), 1.8, 0.0));
    add(g, "folk-forbi", "En fodgænger går forbi dig", "To meter væk", 1.0, 6.0, {
        set(|game| {
            game.put(PAVEMENT);
            let other = game.person(PAVEMENT);
            Box::new(move |game, now| game.body(other, PAVEMENT + Vec3::new(-2.0, 0.0, 1.5 * (3.0 - now.t)), Vec3::NEG_Z * 1.5))
        })
    });
    add(g, "lande", "Du lander efter et højt spring", "", 0.0, 1.5, {
        set(|game| {
            let me = game.put(PAVEMENT);
            Box::new(move |game, now| {
                let fall = if now.t < 0.3 { -8.0 } else { 0.0 };
                game.body(me, PAVEMENT, Vec3::Y * fall);
            })
        })
    });
    add(g, "gisp", "Et gisp efter luft", "", 0.0, 1.5, asks([(0.2, "gasp", Some(Vec3::Y * 1.6), 0.8, 1.0)]));
    add(g, "floejt", "Du fløjter for at lokke en vagt", "", 0.0, 1.8, asks([(0.2, "whistle", Some(Vec3::Y * 1.5), 0.5, 1.0)]));
    add(g, "sten", "En sten lander", "Du kaster den for at lokke en vagt; ti meter væk", 0.0, 1.5, {
        asks([(0.2, "stone", Some(Vec3::new(-10.0, 0.0, 0.0)), 0.9, 1.0)])
    });
    add(g, "pengeskab-drej", "Du drejer på et pengeskab", "Fire klik", 0.0, 2.0, {
        asks([
            (0.2, "safe_dial", Some(Vec3::new(-0.6, 0.6, 0.0)), 0.7, 1.0),
            (0.55, "safe_dial", Some(Vec3::new(-0.6, 0.6, 0.0)), 0.7, 1.0),
            (0.9, "safe_dial", Some(Vec3::new(-0.6, 0.6, 0.0)), 0.7, 1.0),
            (1.25, "safe_dial", Some(Vec3::new(-0.6, 0.6, 0.0)), 0.7, 1.0),
        ])
    });
    add(g, "pengeskab-op", "Pengeskabet går op", "", 0.0, 2.5, asks([(0.2, "safe", Some(Vec3::new(-0.8, 0.6, 0.0)), 0.8, 1.0)]));
    add(g, "afbryder", "Du slår strømmen fra", "", 0.0, 1.0, asks([(0.2, "switch", Some(Vec3::new(-0.6, 1.4, 0.0)), 0.8, 1.0)]));
    add(
        g,
        "rude",
        "En butiksrude bliver smadret",
        "Fem meter væk",
        0.0,
        2.5,
        asks([(0.2, "glass", Some(Vec3::new(-5.0, 1.2, 0.0)), 1.0, 1.0)]),
    );

    let g = "Byen og vejret";
    add(
        g,
        "by-dag",
        "Centrum midt på dagen",
        "Kun baggrunden, uden biler tæt på",
        8.0,
        10.0,
        air("downtown", PAVEMENT, 12.0, sky(0.0, 2.0), false),
    );
    add(g, "by-nat", "Centrum om natten", "Klokken tre", 8.0, 8.0, air("downtown", PAVEMENT, 3.0, sky(0.0, 2.0), false));
    add(
        g,
        "villa-morgen",
        "Villakvarteret om morgenen",
        "Halv syv, fuglene synger",
        8.0,
        10.0,
        air("suburb", FIELD, 6.5, sky(0.0, 2.0), false),
    );
    add(g, "villa-nat", "Villakvarteret om natten", "Klokken 23, insekter", 8.0, 10.0, air("suburb", FIELD, 23.0, sky(0.0, 2.0), false));
    add(
        g,
        "bil-stille",
        "Centrum set indefra en bil",
        "Lukket bil, slukket motor",
        8.0,
        7.0,
        air("downtown", Vec3::ZERO, 12.0, sky(0.0, 2.0), true),
    );
    add(g, "regn-let", "Let regn", "", 8.0, 8.0, air("downtown", PAVEMENT, 15.0, sky(0.2, 3.0), false));
    add(g, "regn-kraftig", "Kraftig regn", "", 8.0, 8.0, air("downtown", PAVEMENT, 15.0, sky(1.0, 6.0), false));
    add(
        g,
        "regn-i-bil",
        "Kraftig regn på biltaget",
        "Inde i en lukket bil",
        8.0,
        8.0,
        air("downtown", Vec3::ZERO, 15.0, sky(1.0, 6.0), true),
    );
    add(g, "blaest", "Hård vind", "", 8.0, 8.0, air("suburb", FIELD, 14.0, sky(0.0, 15.0), false));
    add(g, "torden-taet", "Torden tæt på", "Lynet slår ned 400 meter væk, i regn", 6.0, 9.0, thunder(400.0, -0.5, 0.8));
    add(g, "torden-fjern", "Torden langt væk", "Lynet slår ned 3 km væk", 8.0, 10.0, thunder(3000.0, -7.5, 0.3));
    add(g, "kaj", "Vandet ved kajen", "", 8.0, 8.0, air("midrise", QUAYSIDE, 14.0, sky(0.0, 4.0), false));
    add(
        g,
        "gade-blandet",
        "Alt på én gang: en travl gade",
        "Baggrund, biler, en motorcykel, fodgængere, en sirene og skud",
        8.0,
        16.0,
        {
            let around = air("downtown", PAVEMENT, 17.0, sky(0.0, 3.0), false);
            set(move |game| {
                let mut play = around(game);
                let models = ["linden_saloon", "tolvan_box", "mote_hatch", "basalt_roadster", "halden_suv"];
                let cars = models.map(|m| game.car(m, Vec3::Z * 300.0));
                cars.iter().for_each(|c| game.vehicle(*c).keeper = Keeper::Civilian);
                let police = game.car("police_saloon", Vec3::Z * 300.0);
                siren(&mut game.vehicle(police));
                let folk = [game.person(PAVEMENT), game.person(PAVEMENT)];
                let shooter = game.person(PAVEMENT + Vec3::Z * 45.0);
                Box::new(move |game, now| {
                    play(game, now);
                    for (i, car) in cars.iter().enumerate() {
                        let (v, way) = (12.0 + i as f32, if i % 2 == 0 { -1.0 } else { 1.0 });
                        let z = way * v * (now.t - 1.5 - 2.2 * i as f32);
                        game.body(*car, Vec3::new(way * 2.5, 0.0, z), Vec3::Z * way * v);
                    }
                    game.body(police, Vec3::new(-2.0, 0.0, 25.0 * (11.0 - now.t)), Vec3::NEG_Z * 25.0);
                    for (i, who) in folk.iter().enumerate() {
                        let way = if i == 0 { 1.0 } else { -1.0 };
                        game.body(*who, PAVEMENT + Vec3::new(1.5, 0.0, way * 1.5 * (now.t - 4.0 - 4.0 * i as f32)), Vec3::Z * way * 1.5);
                    }
                    if now.beat(13.0, 0.45, 4) {
                        let at = PAVEMENT + Vec3::Z * 45.0;
                        game.tell(Fired { by: shooter, from: at + Vec3::Y * 1.4, to: at + Vec3::new(-17.0, 1.0, 10.0), hit: None });
                    }
                })
            })
        },
    );

    let g = "Menuer";
    add(g, "menu-aaben", "En menu åbner", "", 0.0, 1.2, {
        menu(|game, now| {
            if now.at(0.2) {
                show(game, "shop", 0);
                game.ask("menu.open", None, 0.6, 1.0);
            }
        })
    });
    add(g, "menu-flyt", "Du flytter i en menu", "Fire trin", 0.5, 1.8, {
        menu(|game, now| {
            if now.at(-0.4) {
                show(game, "shop", 0);
            }
            for i in 1..5 {
                if now.at(0.25 * i as f32) {
                    show(game, "shop", i);
                    game.ask("menu.move", None, 0.6, 1.0);
                }
            }
        })
    });
    add(g, "menu-vaelg", "Du vælger i en menu", "", 0.0, 1.2, asks([(0.2, "menu.choose", None, 0.6, 1.0)]));
    add(g, "menu-luk", "En menu lukker", "", 1.0, 1.2, {
        menu(|game, now| {
            if now.at(-0.9) {
                show(game, "shop", 0);
            }
            if now.at(0.2) {
                show(game, "", 0);
            }
        })
    });
    add(g, "menu-nej", "Det kan du ikke", "For eksempel når du mangler penge", 0.0, 1.2, asks([(0.2, "denied", None, 0.6, 1.0)]));
    let pay = |amount| {
        set(move |game| {
            game.put(PAVEMENT);
            Box::new(move |game, now| {
                if now.at(0.2) {
                    game.tell(Pay { amount, why: String::new() });
                }
            })
        })
    };
    add(g, "penge-ind", "Du får penge", "", 0.0, 1.5, pay(100));
    add(g, "penge-ud", "Du betaler", "", 0.0, 1.5, pay(-100));
    add(g, "besked", "En stor besked på skærmen", "", 0.0, 2.0, {
        menu(|game, now| {
            if now.at(0.2) {
                game.tell(Notice { text: "Besked".into(), big: true });
            }
        })
    });
    add(g, "mission-start", "En mission begynder", "", 0.0, 2.0, {
        menu(|game, now| {
            if now.at(0.2) {
                game.tell(MissionStarted { id: "x".into() });
            }
        })
    });
    let ended = |won| {
        set(move |game| {
            game.put(PAVEMENT);
            Box::new(move |game, now| {
                if now.at(0.2) {
                    game.tell(MissionEnded { id: "x".into(), won });
                }
            })
        })
    };
    add(g, "mission-klaret", "Missionen er klaret", "", 0.0, 3.0, ended(true));
    add(g, "mission-tabt", "Missionen er tabt", "", 0.0, 3.0, ended(false));
    add(g, "anholdt", "Du er anholdt eller slået ud", "", 0.0, 3.0, {
        menu(|game, now| {
            if now.at(0.2) {
                game.tell(Setback { arrested: true });
            }
        })
    });
    add(g, "nedtaelling", "Nedtælling i et løb", "Tre tik og start", 0.0, 4.5, {
        asks([(0.2, "tick", None, 0.7, 1.0), (1.2, "tick", None, 0.7, 1.0), (2.2, "tick", None, 0.7, 1.0), (3.2, "notice", None, 0.7, 1.0)])
    });
    add(g, "telefon", "Telefonen ringer", "", 0.0, 2.5, asks([(0.2, "phone", None, 0.7, 1.0)]));

    let g = "Radio";
    let text = "20 sekunder: skift af station, musik, og nyhedernes jingle. Selve nyheden står kun som tekst på skærmen i spillet";
    add(g, "radio-chrome-hours", "Chrome Hours", text, 4.0, 20.0, station(0));
    add(g, "radio-low-tide", "Low Tide", text, 4.0, 20.0, station(1));
    add(g, "radio-rustline", "Rustline", text, 4.0, 20.0, station(2));
    add(g, "radio-sol-y-asfalto", "Sol y Asfalto", text, 4.0, 20.0, station(3));
    add(g, "radio-quiet-hours", "Quiet Hours", text, 4.0, 20.0, station(4));
    add(
        g,
        "radio-vaert",
        "Værten mellem to sange",
        "Fire toner og en mumlende stemme; ordene står som tekst på skærmen",
        6.0,
        16.0,
        host(0),
    );
    add(g, "radio-koersel", "Radioen, mens du kører", "Low Tide i en almindelig bil, 80 km/t: musikken mod motoren", 4.0, 10.0, {
        let tuned = station(1);
        set(move |game| {
            let mut play = tuned(game);
            game.volume(|v| v.vehicles = 0.8);
            Box::new(move |game, now| {
                // Already tuned: the recording begins in the middle.
                play(game, Now { n: now.n + if now.n > -50 { 1000 } else { 50 }, ..now });
                let car = game.studio().ride.map(|(car, _)| car);
                if let Some(car) = car {
                    game.pedals(car, 0.45, false);
                    game.body(car, Vec3::new(2.0, 0.0, 150.0 - 22.0 * now.t), Vec3::NEG_Z * 22.0);
                }
            })
        })
    });
    let g = "Nyt: gademusik, butikker og dyk";
    add(g, "guitar-1", "Gademusikant: rolig morgen", "Hele stykket, fire meter fra dig, og to der lytter", 0.0, 40.0, concert(0));
    add(g, "guitar-2", "Gademusikant: langsom vals", "Hele stykket, fire meter fra dig, og to der lytter", 0.0, 36.0, concert(1));
    add(g, "guitar-3", "Gademusikant: aftenlys", "Hele stykket, fire meter fra dig, og to der lytter", 0.0, 38.0, concert(2));
    add(g, "guitar-forbi", "Du går forbi en gademusikant", "Fra 40 meter væk, forbi, og videre, i byens støj", 8.0, 30.0, {
        let around = air("downtown", PAVEMENT, 14.0, sky(0.0, 3.0), false);
        set(move |game| {
            let mut play = around(game);
            let me = game.0.world_mut().query_filtered::<Entity, With<Player>>().single(game.0.world()).unwrap();
            let musician = game.person(PAVEMENT + Vec3::X * 1.5);
            game.0.world_mut().entity_mut(musician).insert(Pastime::Guitar);
            Box::new(move |game, now| {
                play(game, now);
                game.body(me, PAVEMENT + Vec3::Z * (40.0 - 2.6 * now.t), Vec3::NEG_Z * 2.6);
            })
        })
    });
    for (id, title, kind) in [
        ("rum-diner", "Ind på en diner og ud igen", "Diner"),
        ("rum-bank", "Ind i banken og ud igen", "Bank"),
        ("rum-frisoer", "Ind til frisøren og ud igen", "Barber"),
        ("rum-garage", "Ind i garagen og ud igen", "Garage"),
        ("rum-butik", "Ind i en butik og ud igen", "Market"),
    ] {
        add(g, id, title, "Der kører biler forbi udenfor hele tiden", 8.0, 19.0, shop(kind, 0.0));
    }
    add(g, "rum-regn", "Ind i en butik i kraftig regn", "", 8.0, 19.0, shop("Market", 1.0));
    add(g, "dyk-flaske", "Du dykker med flaske og finder noget", "Ned, vejrtrækning og bobler, et fund, op igen", 1.0, 20.0, {
        set(|game| {
            let me = game.put(BAY);
            game.0.insert_resource(Tank(true));
            Box::new(move |game, now| {
                let y = if (1.0..18.0).contains(&now.t) { -4.0 } else { -1.46 };
                game.body(me, BAY + Vec3::new(0.0, y, now.t), Vec3::Z);
                if now.at(12.0) {
                    game.tell(Pay { amount: 240, why: "a find".into() });
                }
            })
        })
    });
    add(g, "paraply", "En med paraply går forbi i regnen", "Kraftig regn, halvanden meter fra dig", 8.0, 8.0, {
        let around = air("downtown", PAVEMENT, 15.0, sky(1.0, 3.0), false);
        set(move |game| {
            let mut play = around(game);
            let other = game.person(PAVEMENT);
            game.0.world_mut().entity_mut(other).insert(Pastime::Umbrella { colour: 0 });
            Box::new(move |game, now| {
                play(game, now);
                game.body(other, PAVEMENT + Vec3::new(-1.5, 0.0, 1.4 * (4.0 - now.t)), Vec3::NEG_Z * 1.4);
            })
        })
    });
    // Not for the page: numbers only.
    let round = |z: f32| Vec3::new(60.0, 0.0, z);
    let g = "Måling";
    let deep = |tank: bool| {
        set(move |game| {
            let me = game.put(BAY);
            game.studio().still = false;
            game.0.insert_resource(Tank(tank));
            Box::new(move |game, _| game.body(me, BAY - Vec3::Y * 5.0, Vec3::ZERO))
        })
    };
    add(g, "maal-dyb", "", "", 8.0, 9.6, deep(false));
    add(g, "maal-dyb-flaske", "", "", 8.0, 9.6, deep(true));
    let guitar = |far: f32| {
        set(move |game| {
            game.put(PAVEMENT);
            let musician = game.person(PAVEMENT + Vec3::Z * far);
            game.0.world_mut().entity_mut(musician).insert(Pastime::Guitar);
            Box::new(|_, _| {})
        })
    };
    add(g, "maal-guitar-3", "", "", 0.0, 20.0, guitar(3.0));
    add(g, "maal-guitar-15", "", "", 0.0, 20.0, guitar(15.0));
    add(g, "maal-guitar-25", "", "", 0.0, 20.0, guitar(25.0));
    add(g, "maal-guitar-33", "", "", 0.0, 20.0, guitar(33.0));
    add(g, "maal-by", "", "", 8.0, 8.0, air("downtown", PAVEMENT, 14.0, sky(0.0, 3.0), false));
    add(g, "maal-regn", "", "", 8.0, 8.0, air("downtown", PAVEMENT, 15.0, sky(1.0, 3.0), false));
    add(g, "maal-pistol-25-hus", "", "", 0.0, 2.5, shot_at("pistol", Vec3::new(30.0, 0.0, 10.0)));
    add(g, "maal-pistol-250-hus", "", "", 0.0, 2.5, shot_at("pistol", round(243.0)));
    add(g, "maal-riffel-250", "", "", 0.0, 2.5, shot_at("rifle", Vec3::Z * 250.0));
    add(g, "maal-haglgevaer-250", "", "", 0.0, 2.5, shot_at("shotgun", Vec3::Z * 250.0));
    add(g, "maal-sirene-100-hus", "", "", 0.5, 6.0, siren_at(round(80.0), false));
    add(g, "maal-sirene-200-hus", "", "", 0.5, 6.0, siren_at(round(191.0), false));
    add(g, "maal-sirene-300-hus", "", "", 0.5, 6.0, siren_at(round(294.0), false));
    add(g, "maal-sirene-200-i-bil", "", "", 0.5, 6.0, siren_at(round(191.0), true));
    add(g, "maal-eksplosion-250-hus", "", "", 0.0, 4.0, blast_at(round(243.0)));
    add(g, "maal-eksplosion-600-hus", "", "", 0.0, 5.0, blast_at(round(597.0)));
    all
}

// ---- the recorder -------------------------------------------------------------------------------------------------------

/// Everything the bank can hold, made once.
fn shelf() -> HashMap<String, Arc<Clip>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sound");
    let mut files: Vec<String> = table::SOUNDS.iter().flat_map(|s| s.files()).collect();
    files.extend(radio::stations().iter().flat_map(|s| s.tracks.iter().map(|t| format!("radio/{}", t.file))));
    files.sort();
    files.dedup();
    let next = AtomicUsize::new(0);
    let done = Mutex::new(HashMap::new());
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let clip = bank::decode(&AudioSource { bytes: std::fs::read(root.join(file)).unwrap().into() });
                    done.lock().unwrap().insert(file.clone(), Arc::new(clip));
                }
            });
        }
    });
    let mut all = done.into_inner().unwrap();
    for s in table::SOUNDS {
        if let Takes::Made(make) = s.takes {
            all.insert(s.name.into(), Arc::new(Clip::new(make(), 1, synth::RATE)));
        }
    }
    all
}

fn record(take: &Take, shelf: &Arc<HashMap<String, Arc<Clip>>>) -> Vec<f32> {
    let mut game = Game::new();
    // Not muted from here on, but still without a device: the desk below takes what the device would get.
    game.0.world_mut().remove_resource::<Muted>();
    let queue = Queue::default();
    game.0.insert_resource(Output(queue.clone()));
    // What the settings menu gives a new player: volume 8 and radio 7 of 10.
    game.0.insert_resource(Volumes { master: 0.64, music: 0.49, ..default() });
    game.0.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(STEP))).insert_resource(town("downtown"));
    game.look(Vec3::NEG_X);
    game.0.world_mut().resource_mut::<Clock>().dt = STEP;
    let mut studio = game.studio();
    (studio.bank, studio.still) = (Bank::new(false), true);
    studio.bank.shelf = shelf.clone();
    let mut play = (take.set)(&mut game);
    let mut desk = Desk::default();
    let mut out = vec![];
    for n in -((take.before / STEP) as i32)..(take.seconds / STEP) as i32 {
        play(&mut game, Now { n, t: n as f32 * STEP });
        game.0.world_mut().resource_mut::<Clock>().seconds += STEP as f64;
        game.0.update();
        queue.lock().unwrap().drain(..).for_each(|c| desk.obey(c));
        let mut block = [0.0; FRAME * 2];
        desk.render(&mut block);
        if n >= 0 {
            out.extend(block);
        }
    }
    // What goes on is cut softly at both ends.
    let count = out.len() / 2;
    let edge = |i: usize, seconds: f32| (i as f32 / (seconds * desk::RATE as f32)).min(1.0);
    for (i, frame) in out.chunks_exact_mut(2).enumerate() {
        let gain = if take.before > 0.0 { edge(i, 0.03) } else { 1.0 } * edge(count - 1 - i, 0.25);
        frame.iter_mut().for_each(|s| *s *= gain);
    }
    out
}

fn wav(wave: &[f32]) -> Vec<u8> {
    let bytes = wave.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1u16, 2].iter().flat_map(|x| x.to_le_bytes()));
    out.extend([desk::RATE, desk::RATE * 4].iter().flat_map(|x| x.to_le_bytes()));
    out.extend([4u16, 16].iter().flat_map(|x| x.to_le_bytes()));
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(wave.iter().flat_map(|s| ((s * 32767.0).round() as i16).to_le_bytes()));
    out
}

#[test]
fn listening_page() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-results/smoke/listen");
    std::fs::create_dir_all(&folder).unwrap();
    let takes = takes();
    assert_eq!(takes.iter().map(|t| t.id).collect::<HashSet<_>>().len(), takes.len());
    let shelf = Arc::new(shelf());
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(vec![String::new(); takes.len()]);
    let bad = Mutex::new(vec![]);
    std::thread::scope(|threads| {
        for _ in 0..4 {
            threads.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(take) = takes.get(i) else { break };
                    let wave = record(take, &shelf);
                    let peak = wave.iter().fold(0.0f32, |p, s| p.max(s.abs()));
                    if !(0.004..0.999).contains(&peak) && !take.id.starts_with("maal") {
                        bad.lock().unwrap().push((take.id, peak));
                    }
                    std::fs::write(folder.join(format!("{}.wav", take.id)), wav(&wave)).unwrap();
                    let Take { id, group, title, note, .. } = take;
                    let entry = serde_json::json!({ "id": id, "group": group, "title": title, "note": note, "peak": peak });
                    lines.lock().unwrap()[i] = entry.to_string();
                }
            });
        }
    });
    std::fs::write(folder.join("list.json"), format!("[\n{}\n]\n", lines.into_inner().unwrap().join(",\n"))).unwrap();
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "silent or clipped: {bad:?}");
}
