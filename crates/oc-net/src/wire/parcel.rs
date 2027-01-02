//! What the wire itself sends: the words of the protocol, the mirrors, and its own greetings.

use crate::protocol::{Friend, Kept, NetId, Place, ShownPerson, ShownThing, ShownVehicle, Word};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// One thing from one machine to another. `to` has one bit per player; the host delivers and passes on, and writes `from` itself.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Parcel {
    /// Guest to host, first. It stays first in this list and unchanged, so that different versions still understand it.
    Hello {
        protocol: u32,
        name: String,
    },
    /// The answer when the guest cannot come in, in plain words. Second in the list for the same reason.
    Refuse {
        why: String,
    },
    Admit {
        you: u8,
        /// Who is here already, the host among them.
        others: Vec<(u8, String)>,
    },
    Came {
        number: u8,
        name: String,
    },
    Went {
        number: u8,
    },
    /// The sender is leaving.
    Bye,
    /// Guest to host, twice a second: where I am, and the host's last clock reading with how long I held it, for the ping.
    Here {
        at: Vec3,
        yaw: f32,
        /// Which way their camera looks, as a yaw.
        look: f32,
        echo: f64,
        held: f32,
    },
    /// Host to guests, twice a second.
    Roster {
        stamp: f64,
        friends: Vec<Friend>,
    },
    Word {
        to: Option<u8>,
        from: u8,
        what: Word,
    },
    /// A mirror, new or changed, whole.
    Show {
        to: u8,
        from: u8,
        id: NetId,
        kept: Kept,
        place: Place,
        person: Option<ShownPerson>,
        vehicle: Option<ShownVehicle>,
        thing: Option<ShownThing>,
    },
    Gone {
        to: u8,
        from: u8,
        id: NetId,
    },
    /// Many places, packed by [`pack`].
    Places {
        to: u8,
        from: u8,
        bytes: Vec<u8>,
    },
}

// ---- packed places --------------------------------------------------------------------------------------------------------
//
// A `Place` with its `NetId` is over 40 bytes written plainly: 200 of them 15 times a second would be 120 KB/s. Packed it is about
// 14: positions to a centimetre from the batch's anchor, yaw to 1/65536 of a turn, velocity to half a metre a second (it is only
// used to guess ahead), the clock as milliseconds from the batch's.

/// Kept below one network packet, so that a lost packet loses one batch and no more.
const BATCH_BYTES: usize = 1000;
const HEADER: usize = 3 * 4 + 8;
const MOVES: u8 = 1;
const OWN_TIME: u8 = 2;
const SPEED_STEP: f32 = 0.5;

fn centimetres(at: Vec3) -> [i32; 3] {
    [at.x, at.y, at.z].map(|v| (f64::from(v) * 100.0).round() as i32)
}

/// Packs places into as few batches as fit.
pub fn pack(places: &[(NetId, Place)]) -> Vec<Vec<u8>> {
    let mut batches = Vec::new();
    let mut batch: Vec<u8> = Vec::new();
    let mut anchor = [0i32; 3];
    let mut when = 0.0f64;
    for (id, place) in places {
        let at = centimetres(place.at);
        let near = |anchor: [i32; 3], when: f64| {
            (0..3).all(|i| i16::try_from(at[i].saturating_sub(anchor[i])).is_ok())
                && ((place.when - when) * 1000.0).abs() <= f64::from(i16::MAX)
        };
        if batch.is_empty() || batch.len() >= BATCH_BYTES || !near(anchor, when) {
            if !batch.is_empty() {
                batches.push(std::mem::take(&mut batch));
            }
            (anchor, when) = (at, place.when);
            batch.reserve(BATCH_BYTES + 32);
            anchor.iter().for_each(|v| batch.extend(v.to_le_bytes()));
            batch.extend(when.to_le_bytes());
        }
        let mut number = (u64::from(id.count) << 2) | u64::from(id.maker & 3);
        while number >= 0x80 {
            batch.push(number as u8 | 0x80);
            number >>= 7;
        }
        batch.push(number as u8);
        let speed = [place.velocity.x, place.velocity.y, place.velocity.z].map(|v| (v / SPEED_STEP).round().clamp(-127.0, 127.0) as i8);
        let late = ((place.when - when) * 1000.0).round() as i16;
        let flags = if speed != [0; 3] { MOVES } else { 0 } | if late != 0 { OWN_TIME } else { 0 };
        batch.push(flags);
        for i in 0..3 {
            batch.extend(((at[i] - anchor[i]) as i16).to_le_bytes());
        }
        let turn = place.yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU;
        batch.extend((((turn * 65536.0).round() as u32 & 0xffff) as u16).to_le_bytes());
        if flags & MOVES != 0 {
            batch.extend(speed.map(|v| v as u8));
        }
        if flags & OWN_TIME != 0 {
            batch.extend(late.to_le_bytes());
        }
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    batches
}

fn take<const N: usize>(bytes: &mut &[u8]) -> Option<[u8; N]> {
    let (head, rest) = bytes.split_first_chunk::<N>()?;
    *bytes = rest;
    Some(*head)
}

/// The places of one batch. Broken bytes end the list.
pub fn unpack(mut bytes: &[u8]) -> Vec<(NetId, Place)> {
    let mut places = Vec::new();
    let read = |bytes: &mut &[u8], anchor: [i32; 3], when: f64| -> Option<(NetId, Place)> {
        let mut number = 0u64;
        for shift in (0..42).step_by(7) {
            let [byte] = take(bytes)?;
            number |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                break;
            }
        }
        let id = NetId { maker: (number & 3) as u8, count: (number >> 2) as u32 };
        let [flags] = take(bytes)?;
        let mut at = [0.0f32; 3];
        for i in 0..3 {
            let step = i32::from(i16::from_le_bytes(take(bytes)?));
            at[i] = (f64::from(anchor[i].saturating_add(step)) / 100.0) as f32;
        }
        let turn = u16::from_le_bytes(take(bytes)?);
        let speed: [u8; 3] = if flags & MOVES != 0 { take(bytes)? } else { [0; 3] };
        let late = if flags & OWN_TIME != 0 { i16::from_le_bytes(take(bytes)?) } else { 0 };
        let [x, y, z] = speed.map(|v| f32::from(v as i8) * SPEED_STEP);
        let place = Place {
            at: Vec3::from_array(at),
            yaw: f32::from(turn) / 65536.0 * std::f32::consts::TAU,
            velocity: Vec3::new(x, y, z),
            when: when + f64::from(late) / 1000.0,
        };
        Some((id, place))
    };
    if bytes.len() < HEADER {
        return places;
    }
    let mut anchor = [0i32; 3];
    for v in &mut anchor {
        let Some(b) = take(&mut bytes) else {
            return places;
        };
        *v = i32::from_le_bytes(b);
    }
    let Some(when) = take(&mut bytes).map(f64::from_le_bytes) else {
        return places;
    };
    while !bytes.is_empty() {
        let Some(place) = read(&mut bytes, anchor, when) else {
            break;
        };
        places.push(place);
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_come_back_nearly_the_same() {
        let places: Vec<(NetId, Place)> = (0..300u32)
            .map(|i| {
                let id = NetId { maker: (i % 4) as u8, count: i * 977 };
                let place = Place {
                    // Both towns, so that more than one anchor is needed.
                    at: Vec3::new(i as f32 * 9.137, 3.5, -(i as f32) * 2.01),
                    yaw: i as f32 * 0.7 - 40.0,
                    velocity: Vec3::new((i % 3) as f32 * 13.9, 0.0, -1.4),
                    when: 5000.0 + f64::from(i % 5) * 0.016,
                };
                (id, place)
            })
            .collect();
        let batches = pack(&places);
        assert!(batches.len() > 2 && batches.iter().all(|b| b.len() < 1100));
        let back: Vec<_> = batches.iter().flat_map(|b| unpack(b)).collect();
        assert_eq!(back.len(), places.len());
        for ((id, a), (other, b)) in places.iter().zip(&back) {
            assert_eq!(id, other);
            assert!(a.at.distance(b.at) < 0.01, "{a:?} {b:?}");
            let turned = (a.yaw - b.yaw).rem_euclid(std::f32::consts::TAU);
            assert!(turned.min(std::f32::consts::TAU - turned) < 0.001);
            assert!(a.velocity.distance(b.velocity) <= 0.45);
            assert!((a.when - b.when).abs() < 0.001);
        }
        let bytes: usize = batches.iter().map(Vec::len).sum();
        // The worst case: long numbers, all moving, most with a time of their own.
        assert!(bytes < 300 * 18, "{bytes}");
    }

    #[test]
    fn broken_bytes_do_no_harm() {
        assert!(unpack(&[1, 2, 3]).is_empty());
        let one = NetId { maker: 1, count: 1 };
        let mut batch = pack(&[(one, Place::default())]).remove(0);
        batch.pop();
        assert!(unpack(&batch).is_empty());
    }
}
