//! How loud things really are: scenes through the whole plugin and the real desk, measured and never played.

use super::*;
use crate::radio::Station;
use std::{f32::consts::TAU, path::Path, sync::OnceLock};

/// Six blocks of the desk.
const STEP: f32 = 0.016;
const HERE: Vec3 = Vec3::new(7.0, 0.0, 0.0);

type Wave = Vec<[f32; 2]>;

/// A game with a desk where the sound device would be, in a street between two long rows of houses.
struct Booth {
    game: Game,
    queue: Queue,
    desk: Desk,
}

fn clips() -> &'static HashMap<String, Arc<Clip>> {
    static CLIPS: OnceLock<HashMap<String, Arc<Clip>>> = OnceLock::new();
    CLIPS.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sound");
        let mut all = HashMap::new();
        for sound in table::SOUNDS {
            for file in sound.files() {
                let clip = bank::decode(&AudioSource { bytes: std::fs::read(root.join(&file)).unwrap().into() });
                all.insert(file, Arc::new(clip));
            }
            if let Takes::Made(make) = sound.takes {
                all.insert(sound.name.into(), Arc::new(Clip::new(make(), 1, synth::RATE)));
            }
        }
        all
    })
}

impl Booth {
    /// With a new player's volumes; `change` turns the groups off that are not to be measured.
    fn new(hour: f32, change: impl FnOnce(&mut Volumes)) -> (Booth, Entity) {
        let mut game = Game::new();
        let queue = Queue::default();
        let mut volumes = Volumes { master: 0.64, music: 0.49, ..default() };
        change(&mut volumes);
        let world = game.0.world_mut();
        world.remove_resource::<Muted>();
        world.insert_resource(Output(queue.clone()));
        world.insert_resource(volumes);
        world.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(STEP)));
        world.insert_resource(Clock { dt: STEP, hour, ..default() });
        let house = |x| Obb::new(Vec3::new(x, 8.0, 0.0), Vec3::new(5.0, 16.0, 800.0), 0.0, 0.0, Kind::Solid);
        world.resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(vec![house(-15.0), house(15.0)]));
        let mut studio = world.resource_mut::<Studio>();
        studio.bank = Bank::new(false);
        clips().iter().for_each(|(key, clip)| studio.bank.put(key, clip.clone()));
        let me = game.player();
        game.0.world_mut().get_mut::<Body>(me).unwrap().at = HERE;
        (Booth { game, queue, desk: Desk::default() }, me)
    }

    fn run(&mut self, seconds: f32, mut play: impl FnMut(&mut Game, f32)) -> Wave {
        let mut out = vec![];
        for n in 0..(seconds / STEP) as usize {
            play(&mut self.game, n as f32 * STEP);
            self.game.0.world_mut().resource_mut::<Clock>().seconds += STEP as f64;
            self.game.0.update();
            self.queue.lock().unwrap().drain(..).for_each(|c| self.desk.obey(c));
            let mut block = [0.0; BLOCK * 12];
            self.desk.render(&mut block);
            out.extend(block.chunks_exact(2).map(|f| [f[0], f[1]]));
        }
        out
    }
}

/// Power over every tenth of a second, moved on by a hundredth.
fn power(wave: impl Iterator<Item = f32>) -> Vec<f32> {
    let squares: Vec<f32> = wave.collect();
    let steps: Vec<f32> = squares.chunks_exact(480).map(|c| c.iter().sum::<f32>() / 480.0).collect();
    steps.windows(10).map(|w| w.iter().sum::<f32>() / 10.0).collect()
}
fn decibel(power: f32) -> f32 {
    10.0 * power.max(1e-14).log10()
}
fn level(wave: &[[f32; 2]]) -> Vec<f32> {
    power(wave.iter().map(|[l, r]| (l * l + r * r) / 2.0)).into_iter().map(decibel).collect()
}

/// The levels in each third of an octave from 250 to 4000 Hz, where the ear is best.
fn thirds(wave: &[[f32; 2]]) -> Vec<Vec<f32>> {
    let band = |i: usize| {
        let turn = TAU * 250.0 * 2f32.powf(i as f32 / 3.0) / desk::RATE as f32;
        let alpha = turn.sin() / 8.64;
        let (b, a1, a2) = (alpha / (1.0 + alpha), -2.0 * turn.cos() / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha));
        // Two filters in a row for each ear: the last two samples in and out.
        let mut past = [[[0.0f32; 4]; 2]; 2];
        let squares = wave.iter().map(|frame| {
            let mut sum = 0.0;
            for (ear, filters) in past.iter_mut().enumerate() {
                let mut x = frame[ear];
                for p in filters {
                    let y = b * (x - p[1]) - a1 * p[2] - a2 * p[3];
                    *p = [x, p[0], y, p[2]];
                    x = y;
                }
                sum += x * x / 2.0;
            }
            sum
        });
        power(squares).into_iter().map(decibel).collect()
    };
    (0..13).map(band).collect()
}

/// What stands in the way of hearing something: the usual level of a background, or of a quiet room.
fn background(wave: &[[f32; 2]]) -> Vec<f32> {
    let middle = |mut levels: Vec<f32>| {
        levels.sort_by(f32::total_cmp);
        levels[levels.len() / 2].max(-60.0)
    };
    thirds(wave).into_iter().map(middle).collect()
}
/// How far the loudest moment of a sound stands over a background, in the third of an octave where it is clearest. It is just
/// heard round 0 dB.
fn over(wave: &[[f32; 2]], background: &[f32]) -> f32 {
    let loudest = thirds(wave).into_iter().map(|levels| levels.into_iter().fold(f32::MIN, f32::max));
    loudest.zip(background).map(|(l, b)| l - b).fold(f32::MIN, f32::max)
}

/// The city alone, once it has come up.
fn city(hour: f32) -> Vec<f32> {
    let (mut booth, _) = Booth::new(hour, |_| {});
    booth.run(7.0, |_, _| {});
    background(&booth.run(2.0, |_, _| {}))
}
fn alone(volumes: &mut Volumes) {
    volumes.city = 0.0;
}
/// Behind the houses, `far` metres away in all.
fn round_the_corner(far: f32) -> Vec3 {
    HERE + Vec3::new(60.0, 0.0, (far * far - 3600.0f32).sqrt())
}
fn when_first(wave: &[[f32; 2]]) -> f32 {
    wave.iter().position(|f| f[0].abs() + f[1].abs() > 1e-4).map_or(f32::MAX, |i| i as f32 / desk::RATE as f32)
}

#[test]
fn a_city_hears_shots_and_explosions_far_away() {
    let day = city(12.0);
    let pistol = |at: Vec3| {
        let (mut booth, _) = Booth::new(12.0, alone);
        let by = booth.game.person(at);
        booth.game.tell(Fired { by, from: at + Vec3::Y * 1.4, to: at + Vec3::new(0.0, 1.4, 30.0), hit: None });
        booth.run(2.0, |_, _| {})
    };
    let blast = |at: Vec3| {
        let (mut booth, _) = Booth::new(12.0, alone);
        booth.game.tell(Effect { kind: Fx::Blast, at, way: Vec3::Y, size: 1.0 });
        booth.run(4.0, |_, _| {})
    };
    let (near, far) = (pistol(HERE + Vec3::Z * 25.0), pistol(HERE + Vec3::Z * 250.0));
    let hidden = pistol(round_the_corner(250.0));
    let (n, f, h) = (over(&near, &day), over(&far, &day), over(&hidden, &day));
    assert!((1.0..7.0).contains(&f) && (1.0..7.0).contains(&h) && n - f > 7.0, "pistol at 25 m {n}, at 250 m {f}, behind houses {h}");
    assert!((0.72..0.76).contains(&when_first(&far)), "{}", when_first(&far));

    let (near, far, across) = (blast(round_the_corner(70.0)), blast(round_the_corner(250.0)), blast(round_the_corner(600.0)));
    let (n, f, a) = (over(&near, &day), over(&far, &day), over(&across, &day));
    assert!(f > 1.0 && n - f > 4.0 && a < f - 5.0, "explosion at 70 m {n}, at 250 m {f}, at 600 m {a}");
    // Across the whole town it is a rumble below the traffic's hum, but there.
    let rumble = level(&across).into_iter().fold(f32::MIN, f32::max);
    assert!((-48.0..-30.0).contains(&rumble) && when_first(&across) > 1.7, "{rumble}");
}

#[test]
fn a_siren_is_noticed_two_or_three_blocks_away() {
    let day = city(12.0);
    let siren = |at: Vec3| {
        let (mut booth, _) = Booth::new(12.0, alone);
        let car = booth.game.car("police_saloon", at);
        booth.game.0.world_mut().get_mut::<Vehicle>(car).unwrap().siren = true;
        booth.run(3.0, |_, _| {})
    };
    let [near, two, three] = [HERE + Vec3::Z * 50.0, round_the_corner(200.0), round_the_corner(300.0)].map(|at| over(&siren(at), &day));
    assert!(two > 6.0 && three > 3.0 && near - two > 6.0 && two > three, "{near} at 50 m, {two} at 200 m, {three} at 300 m");
    assert!(siren(round_the_corner(490.0)).iter().all(|f| *f == [0.0; 2]));
}

#[test]
fn own_steps_are_just_heard_in_a_quiet_street_and_drown_in_traffic() {
    // A car that stays five metres away at 50 km/h: traffic that never ends.
    let traffic = |booth: &mut Booth| {
        let car = booth.game.car("linden_saloon", HERE - Vec3::X * 5.0);
        booth.game.0.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Civilian;
        booth.game.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 14.0;
    };
    let walk = |speed: f32, busy: bool| {
        let (mut booth, me) = Booth::new(3.0, |v| (v.city, v.vehicles) = (0.0, 0.0));
        booth.game.0.world_mut().get_mut::<Body>(me).unwrap().velocity = Vec3::Z * speed;
        if busy {
            traffic(&mut booth);
        }
        booth.run(2.0, |_, _| {});
        booth.run(3.0, |_, _| {})
    };
    let night = city(3.0);
    let street = {
        let (mut booth, _) = Booth::new(12.0, |_| {});
        traffic(&mut booth);
        booth.run(7.0, |_, _| {});
        background(&booth.run(2.0, |_, _| {}))
    };
    let (quiet, run) = (over(&walk(1.8, false), &night), over(&walk(5.5, false), &night));
    let (busy, busy_run) = (over(&walk(1.8, true), &street), over(&walk(5.5, true), &street));
    assert!((4.0..11.0).contains(&quiet) && run > quiet, "{quiet} walking, {run} running at night");
    assert!(busy < -3.0 && busy_run < 1.0, "{busy} walking, {busy_run} running in traffic");
}

/// A radio in a parked car whose songs are one steady tone, so that every change of level is the radio's own doing. The host is a
/// second tone, and the music under the words a soft one.
fn listen(wall: impl Fn(&Station) -> f64, seconds: f32, news: Option<&str>) -> (Wave, f32, f64) {
    let (mut booth, me) = Booth::new(12.0, |v| (v.city, v.vehicles) = (0.0, 0.0));
    let car = booth.game.car("mote_hatch", HERE);
    booth.game.enter(me, car);
    booth.game.0.update();
    let name = booth.game.0.world().resource::<RadioNow>().station.clone();
    let station = radio::stations().into_iter().find(|s| s.name == name).unwrap();
    let start = wall(&station);
    let tone = |loud: f32, seconds: usize| {
        let wave = (0..8000 * seconds).map(move |i| (TAU * (i as f32 * 0.0625).fract()).sin() * loud);
        Arc::new(Clip::new(wave, 1, 8000))
    };
    let (song, bed) = (tone(0.3, 125), tone(0.08, 16));
    // The strip of a host is read at its own rate.
    let strip = (0..hosts::rate() as usize * 260).map(|i| (TAU * (i as f32 * 0.02).fract()).sin() * 0.3);
    let strip = Arc::new(Clip::new(strip, 1, hosts::rate()));
    let next = station.on_air(start + station.on_air(start).left + 0.01);
    let feed = |game: &mut Game, t: f32| {
        let mut studio = game.0.world_mut().resource_mut::<Studio>();
        studio.wall = Some(start + t as f64);
        for track in &station.tracks {
            studio.bank.put(&format!("radio/{}", track.file), song.clone());
        }
        studio.bank.put(&format!("radio/{}", station.bed), bed.clone());
        studio.bank.put(&format!("radio/{}", hosts::host(&station.id).unwrap().file), strip.clone());
    };
    // The hiss of tuning in.
    booth.run(2.0, |game, _| feed(game, 0.0));
    if let Some(text) = news {
        booth.game.tell(RadioNews { station: station.id.clone(), text: text.into() });
    }
    let mut shown = f32::MAX;
    let wave = booth.run(seconds, |game, t| {
        feed(game, t);
        if !game.0.world().resource::<Said>().0.is_empty() {
            shown = shown.min(t);
        }
    });
    (wave, shown, next.left)
}

#[test]
fn news_only_duck_the_music_and_only_while_they_are_shown() {
    let calm = |s: &Station| (0..9000).map(|i| 1.798e9 + i as f64).find(|t| !s.on_air(*t).talk && s.on_air(*t).left > 60.0).unwrap();
    let (wave, shown, _) = listen(calm, 12.0, Some("The diner got a letter today."));
    let levels = level(&wave);
    let at = |t: f32| levels[(t * 100.0) as usize];
    let normal = at(shown - 0.3);
    // The jingle is over after 1.6 s, and the words are gone after 4.
    let under = at(shown + 2.5) - normal;
    assert!((-11.0..-7.0).contains(&under), "{under} dB under the news");
    let back = at(shown + 5.2) - normal;
    assert!(back.abs() < 0.3, "{back} dB after them");
    assert!(levels.iter().skip(10).all(|l| *l > normal - 11.0));
}

#[test]
fn the_host_speaks_over_soft_music_and_then_the_next_song_starts() {
    // Three seconds before the end of a song.
    let end = |s: &Station| {
        let now = (0..9000).map(|i| 1.798e9 + i as f64).find(|t| !s.on_air(*t).talk && s.on_air(*t).left > 5.0).unwrap();
        now + s.on_air(now).left - 3.0
    };
    let (wave, shown, pause) = listen(end, 22.0, None);
    // The first words come a second into the break.
    assert!((14.0..16.0).contains(&pause) && (3.7..4.4).contains(&shown), "{pause} {shown}");
    let levels = level(&wave);
    let (song, over) = (levels[100], 3.0 + pause as f32);
    let part = |from: f32, to: f32| &levels[(from * 100.0) as usize..(to * 100.0) as usize];
    let (mut silent, mut longest) = (0, 0);
    for l in part(0.2, over + 2.0) {
        silent = if *l < song - 25.0 { silent + 1 } else { 0 };
        longest = longest.max(silent);
    }
    assert!(longest < 20, "{longest} hundredths of a second with next to nothing");
    // The host is as loud as the songs, and is heard for a good part of the break.
    let spoken = part(3.7, over).iter().filter(|l| (**l - song).abs() < 3.0).count() as f32 / 100.0;
    assert!(spoken > pause as f32 * 0.4, "{spoken} s of words");
    let next = levels[((over + 0.7) * 100.0) as usize];
    assert!((next - song).abs() < 0.5, "the next song: {next} dB, the last: {song} dB");
}

#[test]
fn boats_army_and_helicopters_fit_in_beside_the_cars() {
    // The engine alone, eight metres away unless it flies.
    let engine = |model: &str, at: Vec3, speed: f32, hum: Option<Hum>, siren: bool| {
        let (mut booth, _) = Booth::new(12.0, alone);
        let car = booth.game.car(model, at);
        let world = booth.game.0.world_mut();
        world.get_mut::<Body>(car).unwrap().velocity = Vec3::Z * speed;
        let mut vehicle = world.get_mut::<Vehicle>(car).unwrap();
        (vehicle.keeper, vehicle.siren) = (Keeper::Police, siren);
        if let Some(hum) = hum {
            world.entity_mut(car).insert(hum);
        }
        booth.run(1.0, |_, _| {});
        booth.run(2.6, |_, _| {})
    };
    let loud = |wave: &Wave| {
        let mut levels = level(wave);
        levels.sort_by(f32::total_cmp);
        levels[levels.len() / 2]
    };
    let beside = HERE - Vec3::X * 8.0;
    let car = loud(&engine("linden_saloon", beside, 14.0, None, false));
    let mut heard: Vec<(&str, f32, std::ops::Range<f32>)> = vec![];
    for (model, speed, fits) in [("army_truck", 12.0, 0.0..9.0), ("army_scout", 14.0, 0.0..9.0), ("army_tracked", 9.0, 4.0..14.0)] {
        heard.push((model, loud(&engine(model, beside, speed, None, false)) - car, fits));
    }
    // As the water crate asks for them, at four fifths of their throttle.
    for (model, sound, volume, pitch, fits) in [
        ("skerry_speedboat", "outboard", 0.81, 1.03, 0.0..11.0),
        ("gannet_jetski", "jetski", 0.76, 1.14, 0.0..11.0),
        ("reed_airboat", "airboat", 0.88, 1.09, 0.0..13.0),
        ("harbour_patrol", "diesel", 0.92, 1.18, 0.0..11.0),
        ("cormorant_trawler", "diesel", 0.92, 0.68, 0.0..11.0),
        ("tern_sloop", "sail", 0.8, 1.0, -14.0..3.0),
    ] {
        let wave = engine(model, beside + Vec3::Y, 8.0, Some(Hum { sound, volume, pitch }), false);
        heard.push((model, loud(&wave) - car, fits));
    }
    // Rowing is a stroke every 2.4 seconds and next to nothing in between, so the strokes are what must be heard.
    let rowing = engine("otter_rowboat", beside + Vec3::Y, 2.0, Some(Hum { sound: "oars", volume: 0.65, pitch: 1.0 }), false);
    let stroke = level(&rowing).into_iter().fold(f32::MIN, f32::max) - car;
    heard.push(("otter_rowboat", stroke, -8.0..4.0));
    let rotor = |pitch: f32| Some(Hum { sound: "rotor", volume: 1.0, pitch });
    for (model, pitch) in [("kestrel_heli", 1.0), ("army_heli", 0.9)] {
        heard.push((model, loud(&engine(model, HERE + Vec3::Y * 40.0, 0.0, rotor(pitch), false)) - car, 0.0..10.0));
    }
    assert!(heard.iter().all(|(_, over, fits)| fits.contains(over)), "dB over a car: {heard:?}");
    // A siren is louder than all of them.
    let siren = loud(&engine("police_saloon", beside, 14.0, None, true)) - car;
    assert!(heard.iter().all(|(_, over, _)| *over < siren), "{siren} dB, {heard:?}");

    // Three blocks away one hears that it comes, and it does not drown the street.
    let day = city(12.0);
    let clear = over(&rowing, &day);
    assert!((5.0..25.0).contains(&clear), "strokes {clear} dB over the city");
    let far = [1.0, 0.9].map(|pitch| over(&engine("kestrel_heli", HERE + Vec3::new(0.0, 60.0, 294.0), 0.0, rotor(pitch), false), &day));
    assert!(far.iter().all(|f| (0.0..9.0).contains(f)), "{far:?} at 300 m");
}

#[test]
fn a_guitar_is_heard_from_across_the_street_and_no_further() {
    let (day, evening) = (city(12.0), city(22.0));
    let guitar = |far: f32, change: fn(&mut Volumes)| {
        let (mut booth, _) = Booth::new(12.0, change);
        let musician = booth.game.person(HERE + Vec3::Z * far);
        booth.game.0.world_mut().entity_mut(musician).insert(Pastime::Guitar);
        booth.run(10.0, |_, _| {})
    };
    let [near, across, far] = [3.0, 25.0, 33.0].map(|far| guitar(far, alone));
    let clear = [&near, &across, &far].map(|wave| (over(wave, &day), over(wave, &evening)));
    assert!((14.0..32.0).contains(&clear[0].0) && (1.0..12.0).contains(&clear[1].0) && clear[2].0 < 0.0, "over day and evening: {clear:?}");
    // It is a guitar in the street, not a concert: no louder than a car that passes.
    let loudest = level(&near).into_iter().fold(f32::MIN, f32::max);
    assert!((-34.0..-18.0).contains(&loudest), "{loudest} dB at 3 m");
}

#[test]
fn rooms_and_water_keep_the_street_out() {
    let middle = |wave: &Wave| {
        let mut levels = level(wave);
        levels.sort_by(f32::total_cmp);
        levels[levels.len() / 2]
    };
    // A car passes for ever, four metres outside the wall; what is heard when the player is in a room, or is not.
    let street = |kind: Option<&str>, change: fn(&mut Volumes)| {
        let (mut booth, _) = Booth::new(12.0, change);
        let car = booth.game.car("linden_saloon", HERE - Vec3::X * 8.0);
        booth.game.0.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Civilian;
        booth.game.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 14.0;
        if let Some(kind) = kind {
            let half = Vec3::new(4.0, 3.4, 4.0);
            booth.game.0.insert_resource(Inside { kind: Room::of(kind), low: HERE - half.with_y(-0.1), high: HERE + half });
        }
        booth.run(7.0, |_, _| {});
        booth.run(4.0, |_, _| {})
    };
    let outside = middle(&street(None, |_| {}));
    for kind in ["Diner", "Bank", "Barber", "Garage", "Pawn"] {
        let inside = middle(&street(Some(kind), |_| {}));
        assert!((6.0..20.0).contains(&(outside - inside)), "{outside} dB outside, {inside} in the {kind}");
        // With the traffic gone one hears the room itself, softly.
        let tone = street(Some(kind), |v| v.vehicles = 0.0);
        let (quiet, clear) = (middle(&tone), over(&tone, &[-60.0; 13]));
        assert!((-52.0..-34.0).contains(&quiet) && clear > 6.0, "{kind}: {quiet} dB, {clear} over silence");
    }

    let dive = |tank: bool| {
        let (mut booth, me) = Booth::new(12.0, |_| {});
        booth.game.0.world_mut().get_mut::<Body>(me).unwrap().at = Vec3::new(700.0, -7.0, 0.0);
        booth.game.0.insert_resource(Tank(tank));
        booth.run(7.0, |_, _| {});
        booth.run(4.8, |_, _| {})
    };
    let (still, tank) = (dive(false), dive(true));
    let clear = over(&tank, &background(&still));
    assert!((8.0..28.0).contains(&clear), "breath {clear} dB over the deep");
    let loudest = level(&tank).into_iter().fold(f32::MIN, f32::max);
    assert!((-38.0..-20.0).contains(&loudest), "breath {loudest} dB");

    // The same speedboat fifteen metres away, heard with the head over the water and under it.
    let boat = |feet: f32, change: fn(&mut Volumes)| {
        let (mut booth, me) = Booth::new(12.0, change);
        let boat = booth.game.car("skerry_speedboat", Vec3::new(715.0, -2.0, 0.0));
        let world = booth.game.0.world_mut();
        world.entity_mut(boat).insert(Hum { sound: "outboard", volume: 0.8, pitch: 1.0 });
        world.get_mut::<Body>(me).unwrap().at = Vec3::new(700.0, feet, 0.0);
        booth.run(7.0, |_, _| {});
        middle(&booth.run(4.0, |_, _| {}))
    };
    // What comes from outside, without the swimmer's own water; then everything.
    let kept_out = boat(-3.46, |v| v.effects = 0.0) - boat(-7.0, |v| v.effects = 0.0);
    let quieter = boat(-3.46, |_| {}) - boat(-7.0, |_| {});
    assert!((10.0..40.0).contains(&kept_out) && quieter > 3.0, "the water keeps out {kept_out} dB; {quieter} dB quieter in all");
}

#[test]
fn a_cannon_flashes_before_it_is_heard() {
    let (mut booth, _) = Booth::new(12.0, alone);
    booth.game.tell(PlaySound { name: "cannon".into(), at: Some(HERE + Vec3::Z * 200.0), volume: 1.0, pitch: 1.0 });
    let heard = when_first(&booth.run(1.0, |_, _| {}));
    assert!((0.56..0.62).contains(&heard), "{heard}");
}

#[test]
fn everything_at_once_does_not_clip() {
    let (mut booth, me) = Booth::new(17.0, |_| {});
    for i in 0..6 {
        let car = booth.game.car("linden_saloon", HERE + Vec3::new(-5.0, 0.0, i as f32 * 7.0 - 20.0));
        let mut vehicle = booth.game.0.world_mut().get_mut::<Vehicle>(car).unwrap();
        (vehicle.keeper, vehicle.siren, vehicle.horn) = (Keeper::Police, i < 2, i == 3);
        booth.game.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 14.0;
    }
    // Five stars: the army and both helicopters.
    for (model, z) in [("army_tracked", 9.0), ("army_scout", -9.0)] {
        let car = booth.game.car(model, HERE + Vec3::new(-7.0, 0.0, z));
        booth.game.0.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Police;
        booth.game.0.world_mut().get_mut::<Body>(car).unwrap().velocity = Vec3::Z * 9.0;
    }
    for x in [-20.0, 20.0] {
        let body = Body { at: HERE + Vec3::new(x, 35.0, 0.0), ..default() };
        booth.game.0.world_mut().spawn((body, Hum { sound: "rotor", volume: 1.0, pitch: 1.0 }));
    }
    booth.game.0.world_mut().resource_mut::<Held>().weapon = "shotgun".into();
    let wave = booth.run(6.0, |game, t| {
        let n = (t / STEP).round() as i32;
        if n % 20 == 0 {
            game.tell(Fired { by: me, from: HERE + Vec3::Y, to: HERE + Vec3::new(-17.0, 1.5, 30.0), hit: None });
        }
        if n % 125 == 0 {
            let far = [10.0, 250.0, 500.0][n as usize / 125 % 3];
            game.tell(Effect { kind: Fx::Blast, at: HERE + Vec3::Z * far, way: Vec3::Y, size: 1.0 });
            game.tell(PlaySound { name: "cannon".into(), at: Some(HERE - Vec3::Z * 20.0), volume: 1.0, pitch: 1.0 });
        }
    });
    let peak = wave.iter().flatten().fold(0.0f32, |p, s| p.max(s.abs()));
    assert!((0.5..0.9995).contains(&peak), "{peak}");
}

/// How far each sound stands over the city at noon, `far` metres down the street.
fn over_noon(list: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> {
    static NOON: OnceLock<Vec<f32>> = OnceLock::new();
    let noon = NOON.get_or_init(|| city(12.0));
    let one = |&(name, far): &(&'static str, f32)| {
        let (mut booth, _) = Booth::new(12.0, alone);
        let at = HERE + Vec3::Z * far;
        if table::sound(name).unwrap().looped {
            booth.game.0.world_mut().spawn((Transform::from_translation(at), Hum { sound: name, volume: 1.0, pitch: 1.0 }));
        } else {
            booth.game.tell(PlaySound { name: name.into(), at: Some(at), volume: 1.0, pitch: 1.0 });
        }
        // A meal begins anywhere in its nine seconds, and the forks rest for up to 2.3 of them.
        let listens = if name == "meal" { 2.6 } else { 1.3 };
        // What comes from far away needs its time.
        (name, over(&booth.run(listens + far / mix::SPEED_OF_SOUND, |_, _| {}), noon))
    };
    list.iter().map(one).collect()
}

/// Clear where one stands when it happens, and nothing that hurts.
const CLEAR: std::ops::Range<f32> = 3.0..38.0;

#[test]
fn weapons_rescue_and_the_table_are_heard_where_one_stands() {
    let heard = over_noon(&[
        ("flare", 6.0),
        ("fuse", 6.0),
        ("hose", 12.0),
        ("clang", 8.0),
        ("winch", 10.0),
        ("medkit", 1.5),
        ("pickup", 1.0),
        ("cuffs", 1.5),
        ("rustle", 1.5),
        ("camera_shutter", 0.0),
        ("meal", 1.5),
    ]);
    assert!(heard.iter().all(|(_, over)| CLEAR.contains(over)), "{heard:?}");
}

#[test]
fn games_are_heard_where_one_stands() {
    let heard = over_noon(&[
        ("cast", 1.0),
        ("plop", 12.0),
        ("reel", 1.0),
        ("ball", 6.0),
        ("rim", 6.0),
        ("net", 5.0),
        ("putt", 1.0),
        ("cup", 5.0),
        ("air_rifle", 1.0),
        ("plate", 20.0),
        ("arcade_good", 0.5),
        ("arcade_bad", 0.5),
        ("arcade_level", 0.5),
        ("arcade_crash", 0.5),
    ]);
    assert!(heard.iter().all(|(_, over)| CLEAR.contains(over)), "{heard:?}");
}

#[test]
fn the_beach_the_buses_and_the_reeds_are_heard_where_one_stands() {
    let heard = over_noon(&[
        ("volley", 10.0),
        ("rocket", 60.0),
        ("firework", 120.0),
        ("big_wheel", 12.0),
        ("bus_door", 6.0),
        ("bus_bell", 2.0),
        ("tram", 15.0),
        ("tram_door", 5.0),
        ("ferry_horn", 60.0),
        ("frogs", 12.0),
    ]);
    assert!(heard.iter().all(|(_, over)| CLEAR.contains(over)), "{heard:?}");
    // A firework is seen first and heard later, and it is still there on the other side of the bay.
    let far = over_noon(&[("firework", 400.0)])[0].1;
    assert!(far > 0.0 && far < heard[2].1, "{far} at 400 m");
}

#[test]
fn a_silencer_a_stun_gun_and_a_flare_gun_are_not_a_pistol() {
    let day = city(12.0);
    let own = |weapon: &str, quiet: bool| {
        let (mut booth, me) = Booth::new(12.0, alone);
        booth.game.0.world_mut().resource_mut::<Held>().weapon = weapon.into();
        if quiet {
            booth.game.0.world_mut().entity_mut(me).insert(Muffled(9.0));
        }
        booth.game.tell(Fired { by: me, from: HERE + Vec3::Y, to: HERE + Vec3::Z * 300.0, hit: None });
        over(&booth.run(1.0, |_, _| {}), &day)
    };
    let (pistol, silenced) = (own("pistol", false), own("pistol", true));
    let (stun, flare) = (own("taser", false), own("flaregun", false));
    assert!(silenced > 6.0 && pistol - silenced > 6.0, "pistol {pistol}, silenced {silenced}");
    assert!(stun > 6.0 && stun < pistol && flare > 6.0 && flare < pistol, "pistol {pistol}, stun gun {stun}, flare {flare}");
}

#[test]
fn an_ambulance_and_a_fire_engine_are_noticed_two_blocks_away() {
    let day = city(12.0);
    let siren = |model: &str, at: Vec3| {
        let (mut booth, _) = Booth::new(12.0, alone);
        let car = booth.game.car(model, at);
        booth.game.0.world_mut().get_mut::<Vehicle>(car).unwrap().siren = true;
        over(&booth.run(2.0, |_, _| {}), &day)
    };
    for model in ["ambulance_van", "fire_engine"] {
        let (near, two) = (siren(model, HERE + Vec3::Z * 50.0), siren(model, round_the_corner(200.0)));
        assert!(two > 4.0 && near - two > 6.0, "{model}: {near} at 50 m, {two} at 200 m");
    }
    // The beeper of a tow truck stays in its street.
    let (near, two) = (siren("tow_truck", HERE + Vec3::Z * 12.0), siren("tow_truck", round_the_corner(200.0)));
    assert!(near > 3.0 && two < -20.0, "{near} at 12 m, {two} at 200 m");
}

#[test]
fn an_order_is_understood_across_the_street_and_dull_from_inside() {
    let order = |indoors: bool| {
        let (mut booth, _) = Booth::new(12.0, |v| (v.music, v.effects, v.vehicles, v.city) = (0.0, 0.0, 0.0, 0.0));
        let file = "voices/police_m_loud.ogg";
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/sound").join(file);
        let strip = bank::decode(&AudioSource { bytes: std::fs::read(path).unwrap().into() });
        let world = booth.game.0.world_mut();
        world.resource_mut::<Studio>().bank.put(file, Arc::new(strip));
        let looks = crate::wants::Speaks { woman: false, old: false, build: 0.4, size: 1.0 };
        let person = Person { role: Role::Officer, seed: 3 };
        world.spawn((Body { at: HERE + Vec3::Z * 20.0, ..default() }, person, Act::Move, Owner("police"), looks));
        if indoors {
            world.insert_resource(Inside { kind: Room::Shop, low: HERE - Vec3::splat(4.0), high: HERE + Vec3::splat(4.0) });
        }
        let mut said = false;
        let wave = booth.run(5.0, |game, t| {
            // The room needs a moment.
            if t > 2.0 && !std::mem::replace(&mut said, true) {
                let text = "Drop the weapon!".into();
                game.tell(Say { who: "Officer".into(), text, seconds: 2.0, kind: Spoken::Warning });
            }
        });
        let (before, after) = wave.split_at(wave.len() * 2 / 5);
        let loudest = |wave: &[[f32; 2]]| level(wave).into_iter().fold(-140.0, f32::max);
        assert!(loudest(before) < -90.0, "nobody has spoken yet: {}", loudest(before));
        loudest(after)
    };
    let (street, inside) = (order(false), order(true));
    assert!((-32.0..-12.0).contains(&street), "{street} dB");
    assert!(inside < street - 5.0 && inside > -50.0, "{inside} dB inside, {street} dB outside");
}
