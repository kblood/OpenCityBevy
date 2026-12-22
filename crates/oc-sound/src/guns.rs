//! A gunshot in layers, as heard at a distance: the crack, the body, the mechanism and the echo of the street. From the
//! GameSystems weapons kit. Distances count in the weapon's loudness radius.

use crate::mix::{SPEED_OF_SOUND, edge};

#[derive(Debug)]
pub struct Gun {
    /// Names in the sound table.
    pub crack: &'static str,
    pub body: &'static str,
    pub mechanism: &'static str,
    /// Metres.
    pub loudness: f32,
    pub gains: [f32; 4],
    pub pitch_jitter: f32,
    pub gain_jitter: f32,
    /// The low-pass of a very far shot, hertz.
    pub dull: f32,
}

pub const PISTOL: Gun = Gun {
    crack: "crack_pistol",
    body: "body_pistol",
    mechanism: "slide",
    loudness: 35.0,
    gains: [1.0, 0.75, 0.32, 0.55],
    pitch_jitter: 0.04,
    gain_jitter: 0.08,
    dull: 1400.0,
};
pub const SHOTGUN: Gun = Gun {
    crack: "crack_shotgun",
    body: "body_shotgun",
    mechanism: "pump",
    loudness: 50.0,
    gains: [0.9, 1.0, 0.45, 0.75],
    pitch_jitter: 0.03,
    gain_jitter: 0.06,
    dull: 900.0,
};
pub const RIFLE: Gun = Gun {
    crack: "crack_rifle",
    body: "body_rifle",
    mechanism: "carrier",
    loudness: 46.0,
    gains: [1.0, 0.85, 0.25, 0.65],
    pitch_jitter: 0.04,
    gain_jitter: 0.08,
    dull: 1600.0,
};
/// On the vehicles and the helicopter of the army.
pub const HEAVY: Gun = Gun {
    crack: "crack_heavy",
    body: "body_heavy",
    mechanism: "carrier",
    loudness: 70.0,
    gains: [1.0, 1.0, 0.3, 0.8],
    pitch_jitter: 0.03,
    gain_jitter: 0.06,
    dull: 700.0,
};

/// Any gun through a silencer: a cough and its own mechanism.
pub const SILENCED: Gun = Gun {
    crack: "crack_pistol",
    body: "body_pistol",
    mechanism: "slide",
    loudness: 9.0,
    gains: [0.12, 0.34, 0.5, 0.05],
    pitch_jitter: 0.05,
    gain_jitter: 0.1,
    dull: 900.0,
};
/// A snap of the wires, no powder.
pub const STUNNER: Gun = Gun {
    crack: "crack_pistol",
    body: "body_pistol",
    mechanism: "carrier",
    loudness: 7.0,
    gains: [0.3, 0.08, 0.6, 0.02],
    pitch_jitter: 0.06,
    gain_jitter: 0.1,
    dull: 1800.0,
};
/// A string let go: a knock and a thrum, and nothing burns.
pub const STRING: Gun = Gun {
    crack: "crossbow",
    body: "crossbow",
    mechanism: "slide",
    loudness: 9.0,
    gains: [0.75, 0.2, 0.15, 0.03],
    pitch_jitter: 0.05,
    gain_jitter: 0.08,
    dull: 1500.0,
};
/// A flare on its way: more hiss than bang.
pub const BEACON: Gun = Gun {
    crack: "crack_shotgun",
    body: "body_pistol",
    mechanism: "slide",
    loudness: 24.0,
    gains: [0.3, 0.7, 0.4, 0.35],
    pitch_jitter: 0.05,
    gain_jitter: 0.08,
    dull: 900.0,
};
/// One long shot, sharper and farther than the rifle's.
pub const MARKSMAN: Gun = Gun { loudness: 70.0, gains: [1.0, 1.0, 0.4, 0.85], ..RIFLE };
/// A deep thump, heard over half the city.
pub const LAUNCHER: Gun =
    Gun { crack: "crack_shotgun", body: "body_heavy", mechanism: "pump", loudness: 100.0, gains: [0.6, 1.0, 0.45, 0.9], ..HEAVY };

/// The gun of a weapon id, as somebody has it in hand. `quiet`: what it fires is not heard as far as shots usually are.
pub fn in_hand(weapon: &str, quiet: bool) -> &'static Gun {
    match weapon {
        "taser" => &STUNNER,
        "flaregun" => &BEACON,
        "launcher" => &LAUNCHER,
        "crossbow" => &STRING,
        "marksman" if !quiet => &MARKSMAN,
        "sawnoff" => &SHOTGUN,
        "revolver" => &REVOLVER,
        _ if quiet => &SILENCED,
        _ => gun(weapon),
    }
}
/// Heavier than the pistol, and nothing slides.
pub const REVOLVER: Gun = Gun { loudness: 44.0, gains: [1.0, 1.0, 0.0, 0.65], dull: 1100.0, ..PISTOL };

/// The gun of a weapon id: our three by name, others by their class. The small machine gun is a fast pistol. Somebody at the gun
/// of an army vehicle is known by its model.
pub fn gun(weapon: &str) -> &'static Gun {
    let is = |words: &[&str]| words.iter().any(|w| weapon.contains(w));
    if is(&["brant", "shotgun"]) {
        &SHOTGUN
    } else if is(&["heavy", "mounted", "army_"]) {
        &HEAVY
    } else if is(&["corvid", "rifle", "carbine"]) {
        &RIFLE
    } else {
        &PISTOL
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Shot {
    /// Seconds until it is heard.
    pub delay: f32,
    /// Crack, body, mechanism, echo.
    pub gains: [f32; 4],
    /// Low-pass of the first three, hertz.
    pub cutoff: f32,
    pub echo_cutoff: f32,
    pub echo_pitch: f32,
}

/// How much a wall takes from the echo, compared with the shot itself: an echo comes round the corner.
pub const ECHO_WALL: f32 = 0.4;

/// `None` when out of earshot. `own` is the listener's own gun; `street` is how much stands around to echo, 0 to 1.
pub fn shot(gun: &Gun, distance: f32, own: bool, street: f32) -> Option<Shot> {
    let l = gun.loudness;
    let d = if own { 0.0 } else { distance };
    let audible = l * 12.0;
    if d >= audible {
        return None;
    }
    let edge = edge(d, audible);
    let dry = edge / (1.0 + d / (l * 0.2));
    let wet = edge / (1.0 + d / (l * 2.3));
    // 0 near by, 1 far away, where the city's roll is most of what is left: a pistol from 50 to 140 metres.
    let away = ((d - l * 1.5) / (l * 2.5)).clamp(0.0, 1.0);
    // From afar it is the whole district that answers, not only the walls round the gun.
    let street = street + (0.6 - street) * away;
    let cutoff = (20_000.0 * (-d / (l * 2.2)).exp()).max(gun.dull);
    let mechanism = if own { 1.0 } else { 0.7 * (1.0 - d / 14.0).max(0.0) };
    Some(Shot {
        delay: d / SPEED_OF_SOUND,
        gains: [
            gun.gains[0] * dry * (1.0 + away),
            gun.gains[1] * dry * (1.0 - 0.75 * away),
            gun.gains[2] * mechanism,
            // Open ground still gives a little back.
            gun.gains[3] * wet * (1.0 + 0.35 * away) * (0.35 + 0.65 * street),
        ],
        cutoff,
        echo_cutoff: (cutoff * 0.55).clamp(gun.dull * 0.9, 7000.0),
        echo_pitch: 1.0 - 0.08 * away,
    })
}

/// A take other than the last one, so that two shots in a row never sound the same. `chance` is 0 to 1.
pub fn pick_take(takes: usize, last: Option<usize>, chance: f32) -> usize {
    match last {
        _ if takes <= 1 => 0,
        None => ((chance * takes as f32) as usize).min(takes - 1),
        Some(last) => {
            let next = ((chance * (takes - 1) as f32) as usize).min(takes - 2);
            if next >= last { next + 1 } else { next }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_silencer_takes_most_of_it() {
        let plain = shot(in_hand("rifle", false), 40.0, false, 0.6).unwrap();
        let quiet = shot(in_hand("rifle", true), 40.0, false, 0.6).unwrap();
        assert!(quiet.gains.iter().sum::<f32>() < plain.gains.iter().sum::<f32>() * 0.2);
        assert!(shot(in_hand("launcher", false), 1000.0, false, 0.6).is_some() && shot(in_hand("taser", true), 90.0, false, 0.6).is_none());
    }

    #[test]
    fn a_shot_changes_with_distance() {
        let own = shot(&PISTOL, 3.0, true, 1.0).unwrap();
        assert_eq!((own.delay, own.gains), (0.0, PISTOL.gains));
        let near = shot(&PISTOL, 20.0, false, 1.0).unwrap();
        let far = shot(&PISTOL, 250.0, false, 1.0).unwrap();
        // The echo carries further than the crack, and a far shot is late and dull.
        assert!(near.gains[3] > near.gains[0] && near.gains[0] < own.gains[0]);
        assert!(far.gains[2] == 0.0 && far.cutoff == PISTOL.dull && far.echo_cutoff < 1300.0 && (far.delay - 0.729).abs() < 0.01);
        assert!(shot(&PISTOL, 421.0, false, 1.0).is_none());
        assert!(shot(&PISTOL, 100.0, false, 0.0).unwrap().gains[3] < shot(&PISTOL, 100.0, false, 1.0).unwrap().gains[3]);
        // No step on the way out, and never louder further away.
        for gun in [&PISTOL, &SHOTGUN, &RIFLE, &HEAVY] {
            let heard: Vec<f32> =
                (0..850).map(|d| shot(gun, d as f32, false, 1.0).map_or(0.0, |s| s.gains[0] + s.gains[1] + s.gains[3])).collect();
            assert!(heard.windows(2).all(|w| w[1] <= w[0] && w[1] > w[0] * 0.8 - 0.01), "{}", gun.crack);
        }
        for i in 0..100 {
            assert_ne!(pick_take(3, Some(1), i as f32 / 100.0), 1);
        }
    }
}
