# python names.py [lane ...] : gives the sounds of port/sound-3 to leisure, beachlife, transit and wilds. Run it at the top of a tree
# that holds the lanes, by default all four. Every change goes by the text it replaces, not by line numbers: if a text is not there
# exactly as often as expected nothing at all is written, and it says which ones. Then `cargo fmt`.
import pathlib, sys

GAMES = 'crates/oc-leisure/src/plugin/games.rs'
SHOW = 'crates/oc-citylife/src/plugin/show.rs'
BUSES, TRAMS, FERRIES = ('crates/oc-transit/src/plugin/%s.rs' % n for n in ('buses', 'trams', 'ferries'))
EDITS = {
 'leisure': [
  (GAMES, 'out.play("whoosh", hand, 0.5, 1.3)', 'out.play("cast", hand, 1.0, 1.0)', 1),
  (GAMES, 'out.play("drip", p, 0.8, 0.8)', 'out.play("plop", p, 1.0, 1.0)', 1),
  (GAMES, 'out.play("drip", p, 0.35, 1.2)', 'out.play("plop", p, 0.4, 1.25)', 1),
  (GAMES, 'out.play("plunge", place, 0.6, 1.5)', 'out.play("plop", p, 1.0, 0.85)', 1),
  (GAMES, 'out.play("safe_dial", place, 0.22, 1.0 + 0.6 * f.tension)', 'out.play("reel", place, 0.6, 1.0 + 0.6 * f.tension)', 1),
  (GAMES, 'hoops::News::Knock(p) => out.play("metal_light", p + floor, 0.5, 0.8)', 'hoops::News::Knock(p) => out.play("rim", p + floor, 0.8, 1.0)', 1),
  (GAMES, 'hoops::News::Floor(p) => out.play("step_wood", p + floor, 0.8, 0.6)', 'hoops::News::Floor(p) => out.play("ball", p + floor, 0.9, 1.0)', 1),
  # In the net, where the ball is, and brighter when it touched nothing.
  (GAMES, 'out.tell("menu-yes", 0.5, if clean { 1.2 } else { 1.0 })', 'out.play("net", RIM + floor, 1.0, if clean { 1.1 } else { 1.0 })', 1),
  (GAMES, 'out.play("stone", now.body.at, 0.3 + 0.4 * power, 1.7)', 'out.play("putt", now.body.at, 0.5 + 0.5 * power, 1.0)', 1),
  (GAMES, 'out.tell("chime", 0.5, 1.0);\n                word = Some(match (strokes,', 'out.tell("cup", 0.8, 1.0);\n                word = Some(match (strokes,', 1),
  (GAMES, 'out.play("crack_pistol", now.body.at + Vec3::Y * 1.4, 0.22, 1.9)', 'out.play("air_rifle", now.body.at + Vec3::Y * 1.4, 1.0, 1.0)', 1),
  (GAMES, 'out.play("metal_light", p + floor, 0.9, 1.0 + points as f32 * 0.04)', 'out.play("plate", p + floor, 1.0, 0.9 + points as f32 * 0.02)', 1),
  (GAMES, 'arcade::News::Saved(_) => out.tell("chime", 0.35, 1.2)', 'arcade::News::Saved(_) => out.tell("arcade_good", 0.8, 1.0)', 1),
  (GAMES, 'arcade::News::Ghost => out.tell("menu-denied", 0.5, 0.7)', 'arcade::News::Ghost => out.tell("arcade_bad", 0.8, 1.0)', 1),
  (GAMES, 'arcade::News::Wreck => out.tell("glass_small", 0.6, 0.7)', 'arcade::News::Wreck => out.tell("arcade_crash", 0.9, 1.0)', 1),
  (GAMES, 'arcade::News::Level(_) => out.tell("menu-yes", 0.6, 1.3)', 'arcade::News::Level(_) => out.tell("arcade_level", 0.9, 1.0)', 1),
 ],
 'beachlife': [
  (SHOW, 'name: "drip".into(), at: Some(at.translation), volume: 0.8, pitch: 0.55', 'name: "volley".into(), at: Some(at.translation), volume: 1.0, pitch: 1.0', 1),
  (SHOW, 'name: "whoosh".into(), at: Some(foot), volume: 0.7, pitch: 0.8', 'name: "rocket".into(), at: Some(foot), volume: 1.0, pitch: 1.0', 1),
  # The big ones are deeper.
  (SHOW, 'name: "blast".into(), at: Some(s.to), volume: 0.35 * s.size.min(1.5), pitch: 1.5',
         'name: "firework".into(), at: Some(s.to), volume: (0.7 * s.size).min(1.0), pitch: 1.15 - 0.15 * s.size', 1),
  ('src/join/citylife.rs', '(postures, shells).after(Shown)', '(postures, shells, wheel).after(Shown)', 1),
  ('src/join/citylife.rs', 'fn clothes(mut commands: Commands,', '''/// The big wheel is heard while it turns.
fn wheel(mut commands: Commands, things: Query<(Entity, &Thing, Ref<Transform>, Has<Hum>)>) {
    for (e, _, at, hums) in things.iter().filter(|t| t.1.0 == Gear::Rim) {
        let turns = at.is_changed() && !at.is_added();
        if turns && !hums {
            commands.entity(e).try_insert(Hum { sound: "big_wheel", volume: 1.0, pitch: 1.0 });
        } else if hums && !turns {
            commands.entity(e).try_remove::<Hum>();
        }
    }
}

fn clothes(mut commands: Commands,''', 1),
 ],
 'transit': [
  (BUSES, 'out.sound("door", Some(body.at), 0.7, 0.75)', 'out.sound("bus_door", Some(body.at), 1.0, 1.0)', 2),
  (BUSES, 'out.sound("chime", None, 0.4, 1.0)', 'out.sound("bus_bell", None, 1.0, 1.0)', 2),
  (TRAMS, 'out.sound("door", None, 0.5, 1.2)', 'out.sound("tram_door", None, 1.0, 1.0)', 1),
  # It leaves: its doors close.
  (TRAMS, 'left < clock.dt * 1.5 {\n                out.sound("chime", None, 0.4, 1.2)', 'left < clock.dt * 1.5 {\n                out.sound("tram_door", None, 1.0, 1.0)', 1),
  (FERRIES, '    f.trip.pass(clock.dt, f.boat.is_some());\n', '    let lay = f.trip.lies();\n    f.trip.pass(clock.dt, f.boat.is_some());\n', 1),
  (FERRIES, '    let to = &LANDINGS[f.trip.to()];\n    if at.distance(to.berth)', '    if lay {\n        out.sound("ferry_horn", Some(body.at), 1.0, 1.0);\n    }\n    let to = &LANDINGS[f.trip.to()];\n    if at.distance(to.berth)', 1),
  ('src/join/transit.rs', 'use oc_missions::wants::MapMark;\n', 'use oc_missions::wants::MapMark;\nuse oc_sound::wants::Hum;\n', 1),
  ('src/join/transit.rs', 'mut cabins: Query<(&Cabin, &mut Transform)>', 'mut cabins: Query<(&Cabin, &mut Transform, &mut Hum)>', 1),
  ('src/join/transit.rs', '            commands.spawn((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Cabin(i), place(i), Visibility::Visible));\n',
   '            let hum = Hum { sound: "tram", volume: 0.0, pitch: 1.0 };\n            commands.spawn((drawn.clone(), MeshTag::new(TAG_TINT | 0xff_ffff), Cabin(i), place(i), hum, Visibility::Visible));\n', 1),
  ('src/join/transit.rs', '    for (cabin, mut at) in &mut cabins {\n        at.set_if_neq(place(cabin.0));\n',
   '    for (cabin, mut at, mut hum) in &mut cabins {\n        at.set_if_neq(place(cabin.0));\n        // Silent at a station, and higher the faster it goes; 14 metres a second is all it does.\n'
   '        let pace = (tram::car(cabin.0, hang.clock).speed.abs() / 14.0).min(1.0);\n        (hum.volume, hum.pitch) = (pace.sqrt(), 0.8 + 0.25 * pace);\n', 1),
 ],
 'wilds': [
  ('src/join/wilds.rs', '((build, show).chain().run_if(drawn), turn_light)', '((build, show).chain().run_if(drawn), turn_light, frogs)', 1),
  ('src/join/wilds.rs', 'use oc_sky::wants::{Beacons, Light};\n', 'use oc_sky::wants::{Beacons, Light};\nuse oc_sound::wants::Hum;\n', 1),
  ('src/join/wilds.rs', '/// On a piece of the country: from where to where it is seen.\n', '''/// Frogs in the shallow water among the reeds, at most one lot of them in each square of 80 metres.
#[derive(Component)]
struct Frogs;

fn frog_places() -> impl Iterator<Item = Vec2> {
    use oc_city::outland::{MARSH, lay, marsh};
    let across = |low: f32, high: f32| (0..((high - low) / 80.0) as i32).map(move |i| low + 80.0 * i as f32);
    let squares = across(MARSH.0.x, MARSH.1.x).flat_map(move |x| across(MARSH.0.y, MARSH.1.y).map(move |z| Vec2::new(x, z)));
    let wet = |p: &Vec2| marsh(*p) && (-2.5..-2.05).contains(&lay(*p));
    squares.filter_map(move |s| (0..64).map(|i| s + Vec2::new((i * 3 % 8) as f32, (i / 8) as f32) * 10.0 + 5.0).find(wet))
}

/// They call from dusk to dawn.
fn frogs(mut commands: Commands, clock: Res<Clock>, all: Query<(Entity, Has<Hum>), With<Frogs>>, mut made: Local<bool>) {
    if !std::mem::replace(&mut *made, true) {
        for p in frog_places() {
            commands.spawn((Frogs, Transform::from_xyz(p.x, oc_city::outland::SEA, p.y)));
        }
        return;
    }
    let night = !(5.0..20.5).contains(&clock.hour);
    for (i, (e, calls)) in all.iter().enumerate() {
        if night && !calls {
            // No two lots of them sound quite the same.
            commands.entity(e).try_insert(Hum { sound: "frogs", volume: 1.0, pitch: 0.92 + 0.04 * (i % 5) as f32 });
        } else if calls && !night {
            commands.entity(e).try_remove::<Hum>();
        }
    }
}

/// On a piece of the country: from where to where it is seen.
''', 1),
  ('src/join/wilds.rs', 'mod tests {\n    use super::*;\n', '''mod tests {
    use super::*;

    #[test]
    fn frogs_sit_all_over_the_wetland() {
        let places: Vec<Vec2> = frog_places().collect();
        assert!((8..40).contains(&places.len()), "{places:?}");
        assert!(places.iter().all(|p| oc_city::outland::lay(*p) < oc_city::outland::SEA));
    }
''', 1),
 ],
}

lanes = sys.argv[1:] or list(EDITS)
text, wrong = {}, []
for lane in lanes:
    for name, old, new, count in EDITS[lane]:
        path = pathlib.Path(name)
        if name not in text:
            text[name] = path.read_bytes().decode('utf-8') if path.exists() else ''
        crlf = '\r\n' in text[name]
        here = text[name].replace('\r\n', '\n') if crlf else text[name]
        found = here.count(old)
        if found != count:
            wrong.append(f'{lane}: {name}: {found} instead of {count}: {old[:100]!r}' + (' (done already)' if new in here else ''))
        here = here.replace(old, new)
        text[name] = here.replace('\n', '\r\n') if crlf else here
if wrong:
    sys.exit('Nothing written.\n' + '\n'.join(wrong))
for name, now in text.items():
    pathlib.Path(name).write_bytes(now.encode('utf-8'))
print(f'{", ".join(lanes)}: {sum(len(EDITS[l]) for l in lanes)} changes in {len(text)} files')
