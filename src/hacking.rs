//! The places the Hacking app reaches: the back rooms of the shops that have a safe, put where the rooms stand in the town. The app
//! itself, its connections and what they do are in `oc-hacking`; this module names the places and forwards the phone's choice.

use crate::join::rooms::Rooms;
use bevy::prelude::*;
use oc_contract::{Alarm, AlarmKind, Phase};
use oc_economy::backroom::BACKS;
use oc_hacking::{
    cameras::Camera as HackCamera,
    plugin::{Hacks, Installation, Installed, Open, Summon},
    session::Told,
    target::{Kind, Target},
    world::What,
};
use oc_missions::wants::{AppOpened, PhoneApp, PhoneApps};

const APP: &str = "hacking";

/// The row on the phone, the opening of the app, and the places once the rooms are built.
pub struct HackingGlue;
impl Plugin for HackingGlue {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (row, forward, install.run_if(resource_exists::<Rooms>), screen))
            .add_systems(Update, summon.in_set(Phase::React).run_if(resource_exists::<Hacks>));
    }
}

fn row(mut phone: ResMut<PhoneApps>) {
    if !phone.0.iter().any(|a| a.id == APP) {
        let note = "Cameras, alarms and doors of the places near by".into();
        phone.0.push(PhoneApp { id: APP.into(), name: "Hacking".into(), note, ..default() });
    }
}

fn forward(mut opened: MessageReader<AppOpened>, mut open: MessageWriter<Open>) {
    for a in opened.read() {
        if a.id == APP {
            open.write(Open);
        }
    }
}

fn install(rooms: Res<Rooms>, mut installed: ResMut<Installed>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    installed.0 = places(&rooms);
}

/// The targets of the back rooms, in the order of `BACKS`: a camera over the counter, the back door, the alarm box, and the lights.
/// Ids are the place's number times ten, with 0 for the camera, 1 for the door, 2 for the alarm and 3 for the lights.
pub fn places(rooms: &Rooms) -> Vec<Installation> {
    let mut out = Vec::new();
    for (k, back) in BACKS.iter().enumerate() {
        // By name: the rooms are the street's shops in the street's order, not in the order of `BACKS`.
        let Some(room) = rooms.0.iter().find(|r| r.name == back.shop) else { continue };
        let place = k as u32 + 1;
        let base = place * 10;
        // The room's own frame: across, height above the floor, and deep. The floor is the room's.
        let world = |across: f32, height: f32, deep: f32| {
            let g = room.at(across, deep);
            Vec3::new(g.x, room.floor + height, g.y)
        };
        let cam = world(back.camera.x, back.camera.y, back.camera.z);
        // The name the player reads on the shop's sign, not its id.
        let label = oc_economy::shops::SHOPS.iter().find(|s| s.id == back.shop).map_or(back.shop, |s| s.name).to_string();
        out.push(Installation {
            target: Target::new(base, Kind::Camera, 2, Some(place), [cam.x, cam.z]),
            label: format!("{label} camera"),
            camera: Some(HackCamera::new(
                base,
                Some(place),
                place,
                cam.to_array(),
                if room.out > 0.0 { 0.0 } else { std::f32::consts::PI },
            )),
        });
        let door = world((back.door[0] + back.door[1]) / 2.0, 0.0, back.low.y);
        out.push(Installation {
            target: Target::new(base + 1, Kind::Door, 2, Some(place), [door.x, door.z]),
            label: format!("{label} back door"),
            camera: None,
        });
        let hands = back.alarm.hands;
        let alarm = world(hands.x, hands.y, hands.z);
        // The market is the small shop; the bank and the jeweller have the better alarms.
        let level = if back.shop == "market" { 2 } else { 3 };
        out.push(Installation {
            target: Target::new(base + 2, Kind::Alarm, level, Some(place), [alarm.x, alarm.z]),
            label: format!("{label} alarm box"),
            camera: None,
        });
        let lights = room.at(0.0, room.depth() / 2.0);
        out.push(Installation {
            target: Target::new(base + 3, Kind::Lights, 1, Some(place), [lights.x, lights.y]),
            label: format!("{label} lights"),
            camera: None,
        });
    }
    out
}

/// What the hacks have done to a back room, for the robbery. `k` is the room's index in `BACKS`; its place is `k + 1`.
pub fn alarm_off(hacks: &Hacks, k: usize) -> bool {
    hacks.world.at_place(k as u32 + 1, What::AlarmOff)
}

/// Whether the room's camera is on loop: it keeps nothing of the player.
pub fn looped(hacks: &Hacks, k: usize) -> bool {
    hacks.cameras.iter().any(|c| c.place == Some(k as u32 + 1) && c.looped)
}

/// Whether the footage of the room was wiped, and nothing has been filmed there since.
pub fn wiped(hacks: &Hacks, k: usize) -> bool {
    hacks.wiped.contains(&(k as u32 + 1))
}

/// A hack that says the police should come, sends the siren to its place, as a tripped alarm does. Guards and owners are not
/// answered yet: nothing in the game sends a keeper to walk to a spot.
pub fn summon(mut summons: MessageReader<Summon>, mut alarms: MessageWriter<Alarm>) {
    for s in summons.read() {
        if matches!(s.told, Told::Police | Told::Force) {
            alarms.write(Alarm { at: s.at, kind: AlarmKind::Siren, by: None, reach: 60.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_hacking::{
        cameras::Camera as HackCamera,
        target::{Kind, Target},
    };

    /// What the alarm message reader saw, by place.
    #[derive(Resource, Default)]
    struct Heard(Vec<Vec3>);
    fn hear(mut alarms: MessageReader<Alarm>, mut heard: ResMut<Heard>) {
        heard.0.extend(alarms.read().map(|a| a.at));
    }

    #[test]
    fn a_hack_on_the_alarm_is_seen_by_the_robbery_while_it_lasts() {
        let mut hacks = Hacks::default();
        let box_ = Target::new(12, Kind::Alarm, 2, Some(2), [1.0, 1.0]);
        assert!(!alarm_off(&hacks, 1));
        hacks.world.begin(&box_, What::AlarmOff);
        assert!(alarm_off(&hacks, 1), "the second back room (place 2) is quiet");
        assert!(!alarm_off(&hacks, 0), "and only that one");
        hacks.world.tick(200.0);
        assert!(!alarm_off(&hacks, 1), "the alarm rings again once the hack has run out");
    }

    #[test]
    fn a_looped_camera_keeps_nothing_and_a_wiped_one_tells_nothing() {
        let mut hacks = Hacks::default();
        hacks.cameras.push(HackCamera::new(10, Some(1), 1, [0.0, 3.0, 9.0], 0.0));
        assert!(!looped(&hacks, 0));
        hacks.cameras[0].loop_on();
        assert!(looped(&hacks, 0) && !looped(&hacks, 1));
        assert!(!wiped(&hacks, 0));
        hacks.wiped.push(1);
        assert!(wiped(&hacks, 0) && !wiped(&hacks, 1));
    }

    #[test]
    fn a_summon_for_the_police_sends_the_siren_to_its_place() {
        let mut app = App::new();
        app.add_message::<Summon>().add_message::<Alarm>().init_resource::<Heard>().add_systems(Update, (summon, hear).chain());
        let at = Vec3::new(4.0, 1.0, -2.0);
        app.world_mut().write_message(Summon { told: Told::Police, at, target: 12 });
        app.world_mut().write_message(Summon { told: Told::Patrol, at: Vec3::ZERO, target: 13 });
        app.update();
        let heard = &app.world().resource::<Heard>().0;
        assert_eq!(heard, &vec![at], "the police are called to the place; a patrol is not answered yet");
    }
}

/// The output's size for the picture of a watched camera: the window, or the picture a play draws.
fn screen(output: Option<Res<crate::stage::Output>>, mut screen: ResMut<oc_hacking::view::Screen>) {
    if let Some(output) = output
        && screen.0 != output.size
    {
        screen.0 = output.size;
    }
}

/// The places on the real city's rooms: every back room with a safe is one of the street's rooms, and its camera hangs inside it.
#[cfg(test)]
mod city_places {
    use super::*;

    #[test]
    fn each_back_room_is_found_by_name_and_its_camera_is_inside_it() {
        let rooms = Rooms(oc_interiors::rooms());
        let placed = places(&rooms);
        for back in BACKS.iter() {
            let room = rooms.0.iter().find(|r| r.name == back.shop).unwrap_or_else(|| panic!("no room called {}", back.shop));
            let camera = placed
                .iter()
                .find(|i| {
                    i.target.place == Some(BACKS.iter().position(|b| b.shop == back.shop).unwrap() as u32 + 1)
                        && i.target.kind == oc_hacking::target::Kind::Camera
                })
                .unwrap_or_else(|| panic!("no camera in {}", back.shop));
            let [x, z] = camera.target.at;
            assert!(
                x >= room.low.x - 0.5 && x <= room.high.x + 0.5 && z >= room.low.y - 0.5 && z <= room.high.y + 0.5,
                "{}: camera at {x}, {z} is not in its room {:?} {:?}",
                back.shop,
                room.low,
                room.high
            );
        }
    }
}
