//! Makes the files of a listening page: each sound as the game mixes it at its place, through the game's own table, distances
//! and desk. Writes files only: nothing is played and no device is opened.
//!
//! `cargo run --release -p oc-sound --example listen -- <list.json> <folder of recordings> <folder for the WAV files>`
//!
//! The recordings are mono WAV files with 16 bits, one for each table name that has files instead of a synthesis. A lasting
//! sound also gives `<id>-loop.wav`, exactly one round of it, which can be repeated without a seam.

use glam::Vec3;
use oc_sound::{
    desk::{BLOCK, Clip, Command, Desk, OPEN, RATE},
    drive, guns,
    mix::{Ear, Place, hear},
    synth,
    table::{self, Sound, Takes},
    wants::Volumes,
};
use serde::Deserialize;
use std::{error::Error, fs, path::Path, sync::Arc};

type Outcome<T> = Result<T, Box<dyn Error>>;

#[derive(Deserialize)]
#[serde(default)]
struct Row {
    id: String,
    /// A name in the table.
    sound: String,
    /// Metres straight ahead.
    far: f32,
    /// When it is heard, how strong and at what pitch.
    times: Vec<(f32, f32, f32)>,
    /// The player's own shot with this weapon, with everything that sounds with it.
    weapon: Option<String>,
    quiet: bool,
    /// The siren of this model: its pitch goes up and down, once in `round` seconds.
    siren: Option<String>,
    round: f32,
}
impl Default for Row {
    fn default() -> Self {
        let empty = String::new;
        Row { id: empty(), sound: empty(), far: 0.0, times: vec![(0.0, 1.0, 1.0)], weapon: None, quiet: false, siren: None, round: 0.0 }
    }
}

struct Voice {
    clip: Arc<Clip>,
    sound: &'static Sound,
    delay: f32,
    volume: f32,
    pitch: f32,
    cutoff: f32,
}

fn voice(name: &str, recordings: &Path) -> Outcome<Voice> {
    let sound = table::sound(name).ok_or(format!("no sound {name}"))?;
    let clip = match sound.takes {
        Takes::Made(make) => Clip::new(make(), 1, synth::RATE),
        Takes::Files(..) => read(&recordings.join(format!("{name}.wav")))?,
    };
    Ok(Voice { clip: Arc::new(clip), sound, delay: 0.0, volume: 1.0, pitch: 1.0, cutoff: OPEN })
}

/// The tone of a voice, `far` metres ahead.
fn tone(v: &Voice, far: f32, pitch: f32) -> oc_sound::desk::Tone {
    let s = v.sound;
    let place = (s.reach > 0.0).then(|| Place { carry: s.carry, end: s.end, ..Place::new(Vec3::NEG_Z * far, s.near, s.reach) });
    hear(&Ear::default(), place, s.gain * v.volume * Volumes::default().of(s.group), v.pitch * pitch, v.cutoff, 0.0)
}

fn start(id: u32, v: &Voice, far: f32) -> Command {
    let (clip, looped) = (v.clip.clone(), v.sound.looped);
    Command::Start { id, clip, tone: tone(v, far, 1.0), looped, from: 0.0, delay: v.delay, soft: false, always: true }
}

/// A sound that ends by itself, as often as the row says.
fn once(row: &Row, recordings: &Path) -> Outcome<Vec<f32>> {
    let mut voices = vec![];
    if let Some(weapon) = &row.weapon {
        let gun = guns::in_hand(weapon, row.quiet);
        let shot = guns::shot(gun, 0.0, true, 0.5).ok_or("a shot that is not heard")?;
        for (i, name) in [gun.crack, gun.body, gun.mechanism, "echo"].into_iter().enumerate().filter(|(i, _)| shot.gains[*i] > 0.004) {
            let mut v = voice(name, recordings)?;
            (v.volume, v.cutoff) = (shot.gains[i], if i == 3 { shot.echo_cutoff } else { shot.cutoff });
            v.delay = if i == 2 { 0.03 } else { 0.0 };
            voices.push(v);
        }
    } else {
        for &(delay, volume, pitch) in &row.times {
            voices.push(Voice { delay, volume, pitch, ..voice(&row.sound, recordings)? });
        }
    }
    let mut desk = Desk::default();
    let mut long = 0.0f32;
    for (id, v) in (0..).zip(&voices) {
        desk.obey(start(id, v, row.far));
        long = long.max(v.delay + v.clip.seconds() / v.pitch);
    }
    let mut out = vec![0.0; (long * RATE as f32) as usize * 2];
    desk.render(&mut out);
    Ok(out)
}

/// One round of a lasting sound, once it is well under way.
fn round(row: &Row, recordings: &Path) -> Outcome<Vec<f32>> {
    let v = voice(&row.sound, recordings)?;
    let seconds = if row.round > 0.0 { row.round } else { v.clip.seconds() };
    let frames = (seconds as f64 * RATE as f64).round() as usize;
    let mut desk = Desk::default();
    desk.obey(start(0, &v, row.far));
    let mut out = vec![0.0; frames * 4];
    for (n, part) in out.chunks_mut(BLOCK * 2).enumerate() {
        let t = (n * BLOCK) as f64 / RATE as f64;
        let pitch = row.siren.as_ref().map_or(1.0, |model| drive::siren(model, t).1);
        desk.obey(Command::Set { id: 0, tone: tone(&v, row.far, pitch) });
        desk.render(part);
    }
    Ok(out.split_off(frames * 2))
}

fn write(path: &Path, sound: &[f32]) -> Outcome<()> {
    // Straight ahead left and right are the same.
    let data: Vec<u8> = sound.iter().step_by(2).flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).collect();
    let mut file = b"RIFF".to_vec();
    file.extend((36 + data.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((data.len() as u32).to_le_bytes());
    file.extend(data);
    Ok(fs::write(path, file)?)
}

/// A WAV file as `listen/build.py` writes it: a head of 44 bytes, mono, 16 bits.
fn read(path: &Path) -> Outcome<Clip> {
    let file = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if file.len() < 44 || &file[36..40] != b"data" || file[22] != 1 || file[34] != 16 {
        return Err(format!("{} is not a plain mono WAV file", path.display()).into());
    }
    let rate = u32::from_le_bytes([file[24], file[25], file[26], file[27]]);
    let samples = file[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    Ok(Clip { samples, channels: 1, rate })
}

fn main() -> Outcome<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [list, recordings, out] = &args[..] else { return Err("listen <list.json> <recordings> <out>".into()) };
    let (recordings, out) = (Path::new(recordings), Path::new(out));
    let rows: Vec<Row> = serde_json::from_str(&fs::read_to_string(list)?)?;
    fs::create_dir_all(out)?;
    for row in &rows {
        let sound = table::sound(&row.sound).ok_or(format!("no sound {}", row.sound))?;
        let file = |end: &str| out.join(format!("{}{end}.wav", row.id));
        if sound.looped {
            let one = round(row, recordings)?;
            write(&file("-loop"), &one)?;
            // At least six seconds to listen to.
            let times = (6.0 * RATE as f32 * 2.0 / one.len() as f32).ceil() as usize;
            write(&file(""), &one.repeat(times.max(1)))?;
        } else {
            write(&file(""), &once(row, recordings)?)?;
        }
    }
    println!("{} sounds", rows.len());
    Ok(())
}
