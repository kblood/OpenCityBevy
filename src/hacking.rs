//! The places the Hacking app reaches: the back rooms of the shops that have a safe, put where the rooms stand in the town. The app
//! itself, its connections and what they do are in `oc-hacking`; this module names the places and forwards the phone's choice.

use crate::join::rooms::Rooms;
use bevy::prelude::*;
use oc_economy::backroom::BACKS;
use oc_hacking::{
    cameras::Camera as HackCamera,
    plugin::{Installation, Installed, Open},
    target::{Kind, Target},
};
use oc_missions::wants::{AppOpened, PhoneApp, PhoneApps};

const APP: &str = "hacking";

/// The row on the phone, the opening of the app, and the places once the rooms are built.
pub struct HackingGlue;
impl Plugin for HackingGlue {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (row, forward, install.run_if(resource_exists::<Rooms>)));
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
        let Some(room) = rooms.0.get(k) else { break };
        let place = k as u32 + 1;
        let base = place * 10;
        // The room's own frame: across, height above the floor, and deep. The floor is the room's.
        let world = |across: f32, height: f32, deep: f32| {
            let g = room.at(across, deep);
            Vec3::new(g.x, room.floor + height, g.y)
        };
        let cam = world(back.camera.x, back.camera.y, back.camera.z);
        let label = back.shop.to_string();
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
