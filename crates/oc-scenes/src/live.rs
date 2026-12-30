//! Run-time framing for people nobody placed with a film.
//!
//! Plain rules, no world types: the caller hands in the people (`None` = not
//! here any more), a `solid` test (`true` = blocked), and the talk state. The
//! director picks one shot, follows a walker by easing the camera, and cuts only
//! when the timing allows it. See docs/SEQUENCES.md, "Run-time framing".

use glam::Vec3;

/// A voluntary cut is not made sooner than this after the last cut.
pub const CUT_AFTER: f32 = 2.5;
/// Clearance the camera needs on each side (a wall right behind it fails).
pub const LENS_ROOM: f32 = 0.25;
/// How fast the camera eases after a walker (per second, fraction of the gap).
pub const FOLLOW_RATE: f32 = 2.0;
/// Eye height above the subject's aim point.
const EYE_LIFT: f32 = 0.3;
/// Normalised frame edge: a subject must sit inside |x|, |y| <= this.
const FRAME: f32 = 0.8;
/// Minimum distance from the sight line for anyone who is not a subject.
const BODY: f32 = 0.45;
/// Minimum distance from the lens to anyone who is not a subject.
const NEAR: f32 = 0.9;

/// Candidate rotations around the subject, in degrees; the front comes first.
const SWINGS: [f32; 10] = [0.0, 30.0, -30.0, 60.0, -60.0, 90.0, -90.0, 135.0, -135.0, 180.0];
/// Candidate horizontal field-of-view widths, in degrees.
const FOVS: [f32; 5] = [40.0, 30.0, 50.0, 25.0, 60.0];

/// Someone who is here. `at` is the feet, `yaw` the way they face (radians).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person {
    pub at: Vec3,
    pub height: f32,
    pub yaw: f32,
}

/// What the shot is of.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Close(usize),
    Medium(usize),
    /// Always sorted (lower index first).
    Two(usize, usize),
    /// Over `over`'s shoulder, looking at `of`.
    Over {
        of: usize,
        over: usize,
    },
    Wide(Vec<usize>),
}

impl Pick {
    /// The people who must be in the picture.
    pub fn subjects(&self) -> Vec<usize> {
        match self {
            Pick::Close(i) | Pick::Medium(i) => vec![*i],
            Pick::Two(a, b) => vec![*a, *b],
            Pick::Over { of, .. } => vec![*of],
            Pick::Wide(list) => list.clone(),
        }
    }

    /// People who may stand near the sight line without blocking it.
    fn exempt(&self) -> Vec<usize> {
        match self {
            Pick::Over { of, over } => vec![*of, *over],
            other => other.subjects(),
        }
    }
}

/// One shot as placed. `offset` is eye minus look at placement; a walker is
/// followed by keeping that offset. `side` is the side of a two-shot's line.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub pick: Pick,
    pub eye: Vec3,
    pub look: Vec3,
    /// Horizontal field of view in degrees.
    pub fov: f32,
    pub offset: Vec3,
    pub side: f32,
}

/// Who is talking now, to whom, and whether a line is still playing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Talk {
    pub speaker: usize,
    pub to: Option<usize>,
    /// A line is playing: no cut mid-word.
    pub mid_line: bool,
    /// The speaker is between sentences: a cut may come here even in a line.
    pub pause: bool,
}

/// Two-shot range: a pair further apart than this is not framed together.
const TWO_RANGE: f32 = 6.0;

/// The head-and-shoulders aim point of a person.
pub fn aim(p: &Person) -> Vec3 {
    p.at + Vec3::Y * p.height * 0.85
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn facing(p: &Person) -> Vec3 {
    Vec3::new(p.yaw.sin(), 0.0, p.yaw.cos())
}

fn rotate(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(v.x * c + v.z * s, v.y, -v.x * s + v.z * c)
}

fn person(people: &[Option<Person>], i: usize) -> Result<Person, String> {
    people.get(i).copied().flatten().ok_or_else(|| format!("subject {i} is gone"))
}

/// Mean aim point of the subjects, or an error when one of them is gone.
fn look_at(people: &[Option<Person>], subjects: &[usize]) -> Result<Vec3, String> {
    let mut sum = Vec3::ZERO;
    for &i in subjects {
        sum += aim(&person(people, i)?);
    }
    Ok(sum / subjects.len() as f32)
}

/// Where a point lands on the frame: `None` if behind the lens, else the
/// normalised (x, y) where the frame edge is 1.0 (aspect 16:9).
pub fn in_picture(eye: Vec3, look: Vec3, fov: f32, p: Vec3) -> Option<(f32, f32)> {
    let forward = (look - eye).normalize_or_zero();
    if forward == Vec3::ZERO {
        return None;
    }
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let right = if right == Vec3::ZERO { Vec3::X } else { right };
    let up = right.cross(forward);
    let d = p - eye;
    let z = d.dot(forward);
    if z <= 0.01 {
        return None;
    }
    let half = (fov.to_radians() * 0.5).tan();
    let x = d.dot(right) / z / half;
    let y = d.dot(up) / z / (half * 9.0 / 16.0);
    Some((x, y))
}

fn segment_distance(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    let t = if len2 < 1e-9 { 0.0 } else { ((p - a).dot(ab) / len2).clamp(0.0, 1.0) };
    (p - (a + ab * t)).length()
}

/// Checks a placed shot against the people now. `Err` names the first rule broken.
pub fn check(people: &[Option<Person>], shot: &Shot, solid: &dyn Fn(Vec3) -> bool) -> Result<(), String> {
    let eye = shot.eye;
    let look = shot.look;
    // A wall right behind the lens: the camera needs room on every side.
    let room = [Vec3::ZERO, Vec3::X * LENS_ROOM, Vec3::NEG_X * LENS_ROOM, Vec3::Z * LENS_ROOM, Vec3::NEG_Z * LENS_ROOM];
    if room.iter().any(|d| solid(eye + *d)) {
        return Err("a wall is too close to the camera".into());
    }
    // A wall between the lens and the subject.
    for k in 1..8 {
        if solid(eye.lerp(look, k as f32 / 8.0)) {
            return Err("a wall is between the camera and the subject".into());
        }
    }
    let subjects = shot.pick.subjects();
    for &s in &subjects {
        let p = person(people, s)?;
        match in_picture(eye, look, shot.fov, aim(&p)) {
            Some((x, y)) if x.abs() <= FRAME && y.abs() <= FRAME => {}
            _ => return Err(format!("subject {s} is out of frame")),
        }
    }
    let exempt = shot.pick.exempt();
    for (i, slot) in people.iter().enumerate() {
        if exempt.contains(&i) {
            continue;
        }
        let Some(p) = slot else { continue };
        let a = aim(p);
        if (a - eye).length() < NEAR {
            return Err(format!("person {i} is too close to the lens"));
        }
        if segment_distance(a, eye, look) < BODY {
            return Err(format!("person {i} stands between the camera and the subject"));
        }
    }
    Ok(())
}

/// Candidate eye positions for a pick, in order of preference.
fn candidates(people: &[Option<Person>], pick: &Pick, prefer: f32) -> Result<Vec<(Vec3, Vec3, f32)>, String> {
    // (eye, look, side)
    let mut out = Vec::new();
    let sides: Vec<f32> = if prefer < 0.0 { vec![-1.0, 1.0] } else { vec![1.0, -1.0] };
    match pick {
        Pick::Close(i) | Pick::Medium(i) => {
            let p = person(people, *i)?;
            let look = aim(&p);
            let base = facing(&p);
            let dists: &[f32] = if matches!(pick, Pick::Close(_)) { &[1.3, 1.7] } else { &[2.2, 2.8, 3.5] };
            for &d in dists {
                for &s in &SWINGS {
                    let dir = rotate(base, s);
                    out.push((look + dir * d + Vec3::Y * EYE_LIFT, look, 0.0));
                }
            }
        }
        Pick::Two(a, b) => {
            let pa = person(people, *a)?;
            let pb = person(people, *b)?;
            let line = flat(pb.at - pa.at).normalize_or_zero();
            let perp = Vec3::new(-line.z, 0.0, line.x);
            let look = (aim(&pa) + aim(&pb)) * 0.5;
            for &side in &sides {
                for &d in &[3.6, 4.6, 5.6] {
                    for &s in &SWINGS {
                        let dir = rotate(perp * side, s);
                        out.push((look + dir * d + Vec3::Y * EYE_LIFT, look, side));
                    }
                }
            }
        }
        Pick::Over { of, over } => {
            let po = person(people, *of)?;
            let pv = person(people, *over)?;
            let look = aim(&po);
            let away = flat(pv.at - po.at).normalize_or_zero();
            for &d in &[1.6, 2.2] {
                for &s in &SWINGS {
                    let dir = rotate(away, s * 0.5);
                    out.push((aim(&pv) + dir * d + Vec3::Y * 0.3, look, 0.0));
                }
            }
        }
        Pick::Wide(list) => {
            let look = look_at(people, list)?;
            let mut spread = 0.0_f32;
            for &i in list {
                spread = spread.max(flat(aim(&person(people, i)?) - look).length());
            }
            let base = list.first().map(|&i| person(people, i).map(|p| facing(&p))).transpose()?.unwrap_or(Vec3::Z);
            let extra = spread * 2.0;
            for &d in &[6.5 + extra, 8.5 + extra, 10.5 + extra] {
                for &s in &SWINGS {
                    let dir = rotate(base, s);
                    out.push((look + dir * d + Vec3::Y * EYE_LIFT, look, 0.0));
                }
            }
        }
    }
    Ok(out)
}

/// Places one shot for a pick. `prefer` is the side of a two-shot to try first
/// (`0.0` for none). The first candidate that passes every rule wins.
pub fn place(people: &[Option<Person>], pick: &Pick, solid: &dyn Fn(Vec3) -> bool, prefer: f32) -> Result<Shot, String> {
    let subjects = pick.subjects();
    let _ = look_at(people, &subjects)?;
    let mut last = String::from("no candidate");
    for (eye, look, side) in candidates(people, pick, prefer)? {
        for &fov in &FOVS {
            let shot = Shot { pick: pick.clone(), eye, look, fov, offset: eye - look, side };
            match check(people, &shot, solid) {
                Ok(()) => return Ok(shot),
                Err(e) => last = e,
            }
        }
    }
    Err(format!("no place for {pick:?}: {last}"))
}

/// The framings in order of preference for who is here and who talks.
pub fn options(people: &[Option<Person>], talk: Option<Talk>) -> Vec<Pick> {
    let present: Vec<usize> = people.iter().enumerate().filter_map(|(i, p)| p.map(|_| i)).collect();
    match present.len() {
        0 => Vec::new(),
        1 => vec![Pick::Medium(present[0]), Pick::Wide(present)],
        2 => {
            let (a, b) = (present[0], present[1]);
            if let Some(t) = talk {
                if present.contains(&t.speaker) {
                    if let Some(to) = t.to.filter(|to| present.contains(to) && *to != t.speaker) {
                        let apart = match (person(people, a), person(people, b)) {
                            (Ok(pa), Ok(pb)) => (pa.at - pb.at).length(),
                            _ => f32::MAX,
                        };
                        if apart <= TWO_RANGE {
                            let (lo, hi) = (t.speaker.min(to), t.speaker.max(to));
                            return vec![Pick::Two(lo, hi), Pick::Over { of: t.speaker, over: to }, Pick::Medium(t.speaker)];
                        }
                    }
                    return vec![Pick::Medium(t.speaker), Pick::Wide(present)];
                }
            }
            vec![Pick::Two(a, b), Pick::Medium(a), Pick::Medium(b)]
        }
        _ => vec![Pick::Wide(present)],
    }
}

/// Eases the camera after its subjects, keeping its offset. `None` if the move
/// would cross a solid or the new shot breaks a rule (the caller then cuts).
pub fn track(shot: &Shot, people: &[Option<Person>], solid: &dyn Fn(Vec3) -> bool, dt: f32) -> Option<Shot> {
    let look = look_at(people, &shot.pick.subjects()).ok()?;
    let ideal = look + shot.offset;
    let k = (dt * FOLLOW_RATE).clamp(0.0, 1.0);
    let eye = shot.eye.lerp(ideal, k);
    for step in 1..=4 {
        if solid(shot.eye.lerp(eye, step as f32 / 4.0)) {
            return None;
        }
    }
    let next = Shot { eye, look, ..shot.clone() };
    check(people, &next, solid).ok()?;
    Some(next)
}

/// A listener's face comes in during a line this long (seconds).
pub const LONG_LINE: f32 = 4.0;
/// How long a listener's reaction lasts (seconds).
const REACTION: f32 = 2.0;
/// The speaker's shot is chosen again this often while the line runs.
const SPEAKER_SHOT: f32 = 3.0;

/// The establishing shot for whoever is here: a two-shot if the pair is near,
/// else a wide; one person gets a medium.
fn establish(people: &[Option<Person>], present: &[usize]) -> Result<Pick, String> {
    match present {
        [a, b] => {
            let apart = (person(people, *a)?.at - person(people, *b)?.at).length();
            if apart <= TWO_RANGE { Ok(Pick::Two(*a, *b)) } else { Ok(Pick::Wide(present.to_vec())) }
        }
        [a] => Ok(Pick::Medium(*a)),
        _ => Ok(Pick::Wide(present.to_vec())),
    }
}

/// The director: one shot at a time. It opens a talk on an establishing shot,
/// then changes on each line (over the speaker's shoulder, close on the speaker,
/// medium of the speaker), gives the listener a short reaction in a long line,
/// and goes wide again when somebody comes or goes. Choices come from a seeded
/// generator, so one scene and one seed give one film. Cuts keep to `CUT_AFTER`
/// and to the end of a line, and a shot that no longer fits is replaced at once.
#[derive(Clone, Debug)]
pub struct Director {
    pub shot: Option<Shot>,
    /// Seconds since the last cut.
    pub since: f32,
    /// Every placement so far, the first included.
    pub cuts: u32,
    rng: u64,
    present: Vec<usize>,
    speaker: Option<usize>,
    line_time: f32,
    reactions: u32,
    opened: bool,
    want: Option<Pick>,
    replan_at: f32,
}

impl Default for Director {
    fn default() -> Self {
        Self::with_seed(0x5EED)
    }
}

impl Director {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_seed(seed: u64) -> Self {
        Self {
            shot: None,
            since: 0.0,
            cuts: 0,
            rng: seed,
            present: Vec::new(),
            speaker: None,
            line_time: 0.0,
            reactions: 0,
            opened: false,
            want: None,
            replan_at: f32::INFINITY,
        }
    }

    /// splitmix64: a small, seedable generator with no dependencies.
    fn next_u64(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Chooses what to show next. Called at events: a change of people, a
    /// change of speaker, and the timers below.
    fn plan(&mut self, people: &[Option<Person>], present: &[usize]) -> Result<Pick, String> {
        self.replan_at = f32::INFINITY;
        if !self.opened {
            self.opened = true;
            return establish(people, present);
        }
        let Some(sp) = self.speaker else {
            return establish(people, present);
        };
        match present.len() {
            1 => Ok(Pick::Medium(sp)),
            2 => self.speaker_shot(sp, present),
            _ => Ok(Pick::Wide(present.to_vec())),
        }
    }

    fn speaker_shot(&mut self, sp: usize, present: &[usize]) -> Result<Pick, String> {
        let other = present.iter().copied().find(|&i| i != sp).unwrap_or(sp);
        if self.reactions == 0 && self.line_time >= LONG_LINE && other != sp {
            self.reactions = 1;
            self.replan_at = self.line_time + REACTION;
            return Ok(Pick::Close(other));
        }
        let mut kinds = vec![Pick::Over { of: sp, over: other }, Pick::Close(sp), Pick::Medium(sp)];
        let cur = self.shot.as_ref().map(|s| s.pick.clone());
        kinds.retain(|k| cur.as_ref() != Some(k));
        self.replan_at = self.line_time + SPEAKER_SHOT;
        let i = (self.next_u64() % kinds.len() as u64) as usize;
        Ok(kinds.swap_remove(i))
    }

    /// Advances by `dt`. Returns `Ok(true)` when the shot was replaced.
    pub fn step(&mut self, dt: f32, people: &[Option<Person>], talk: Option<Talk>, solid: &dyn Fn(Vec3) -> bool) -> Result<bool, String> {
        self.since += dt;
        let present: Vec<usize> = people.iter().enumerate().filter_map(|(i, p)| p.map(|_| i)).collect();
        if present.is_empty() {
            return Ok(false);
        }
        if present != self.present {
            self.present = present.clone();
            self.opened = false;
            self.want = None;
        }
        let speaker = talk.map(|t| t.speaker).filter(|s| present.contains(s));
        if speaker != self.speaker {
            self.speaker = speaker;
            self.line_time = 0.0;
            self.reactions = 0;
            self.want = None;
        }
        self.line_time += dt;
        if self.want.is_none() || self.line_time >= self.replan_at {
            let pick = self.plan(people, &present)?;
            self.want = Some(pick);
        }
        let wanted = self.want.clone().unwrap_or(Pick::Wide(present.clone()));
        if let Some(cur) = self.shot.clone() {
            let fits = check(people, &cur, solid).is_ok();
            if cur.pick == wanted {
                if let Some(next) = track(&cur, people, solid, dt) {
                    self.shot = Some(next);
                    return Ok(false);
                }
            } else if fits {
                let blocked = talk.is_some_and(|t| t.mid_line && !t.pause);
                if blocked || self.since < CUT_AFTER {
                    return Ok(false);
                }
            }
        }
        let cur_pick = self.shot.as_ref().map(|s| s.pick.clone());
        let mut tries = vec![wanted];
        tries.extend(options(people, talk).into_iter().filter(|p| cur_pick.as_ref() != Some(p)));
        let prefer = self.shot.as_ref().map_or(0.0, |s| s.side);
        let mut last = String::from("nobody to frame");
        for pick in &tries {
            match place(people, pick, solid, prefer) {
                Ok(shot) => {
                    self.shot = Some(shot);
                    self.since = 0.0;
                    self.cuts += 1;
                    return Ok(true);
                }
                Err(e) => last = e,
            }
        }
        Err(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, z: f32, yaw: f32) -> Option<Person> {
        Some(Person { at: Vec3::new(x, 0.0, z), height: 1.7, yaw })
    }

    fn open(_: Vec3) -> bool {
        false
    }

    fn kind(p: &Pick) -> &'static str {
        match p {
            Pick::Close(_) => "close",
            Pick::Medium(_) => "medium",
            Pick::Two(..) => "two",
            Pick::Over { .. } => "over",
            Pick::Wide(_) => "wide",
        }
    }

    /// Ten lines between two people 2 m apart; the speaker alternates. Returns
    /// each cut with its time. Every step must keep the shot inside the rules.
    fn film_the_talk(seed: u64) -> Vec<(f32, Pick)> {
        let lines = [(0, 2.0), (1, 3.0), (0, 6.0), (1, 2.0), (0, 2.5), (1, 5.0), (0, 2.0), (1, 3.0), (0, 2.0), (1, 4.0)];
        let people = vec![at(-1.0, 0.0, 0.0), at(1.0, 0.0, 0.0)];
        let mut d = Director::with_seed(seed);
        let mut cuts = Vec::new();
        let mut t = 0.0_f32;
        for (speaker, secs) in lines {
            let steps = (secs / 0.1_f32).round() as usize;
            for k in 0..steps + 4 {
                let in_line = k < steps;
                let talk = Talk {
                    speaker,
                    to: Some(1 - speaker),
                    mid_line: in_line && k + 1 < steps,
                    // A sentence break every two seconds, and the gap after a line.
                    pause: !in_line || (k > 0 && k % 20 == 0),
                };
                if d.step(0.1, &people, Some(talk), &open).unwrap() {
                    cuts.push((t, d.shot.clone().unwrap().pick));
                }
                let shot = d.shot.as_ref().expect("a shot");
                check(&people, shot, &open).unwrap_or_else(|e| panic!("at {t:.1} s: {e}"));
                t += 0.1;
            }
        }
        cuts
    }

    fn assert_good(people: &[Option<Person>], d: &Director, solid: &dyn Fn(Vec3) -> bool) {
        let shot = d.shot.as_ref().expect("a shot");
        check(people, shot, solid).unwrap_or_else(|e| panic!("shot broke a rule: {e}"));
    }

    #[test]
    fn a_talk_of_ten_lines_has_variety_and_breaks_no_rule() {
        let cuts = film_the_talk(7);
        assert!(cuts.len() >= 4, "too few cuts: {cuts:?}");
        let kinds: std::collections::HashSet<&str> = cuts.iter().map(|(_, p)| kind(p)).collect();
        assert!(kinds.len() >= 3, "only {kinds:?}");
        let face = |i: usize| {
            cuts.iter().any(|(_, p)| match p {
                Pick::Close(s) | Pick::Medium(s) => *s == i,
                Pick::Over { of, .. } => *of == i,
                _ => false,
            })
        };
        assert!(face(0) && face(1), "both faces must be seen: {cuts:?}");
        assert!(cuts.iter().any(|(_, p)| *p == Pick::Close(1)), "a listener's face during a long line");
        assert_eq!(cuts[0].1, Pick::Two(0, 1), "a talk opens on a two-shot");
        for pair in cuts.windows(2) {
            assert_ne!(pair[0].1, pair[1].1, "the same place twice in a row");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_film() {
        assert_eq!(film_the_talk(7), film_the_talk(7));
    }

    #[test]
    fn a_line_is_never_cut_mid_word_but_a_pause_is_a_cut_point() {
        let people = vec![at(-1.0, 0.0, 0.0), at(1.0, 0.0, 0.0)];
        let mut d = Director::with_seed(3);
        d.step(0.1, &people, None, &open).unwrap();
        // Speaker 0 starts a long line; the director wants a new speaker shot at once.
        let line = |pause: bool| Some(Talk { speaker: 0, to: Some(1), mid_line: true, pause });
        for _ in 0..60 {
            d.step(0.1, &people, line(false), &open).unwrap();
        }
        assert_eq!(d.cuts, 1, "no cut inside a word, however long the line");
        assert!(d.step(0.1, &people, line(true), &open).unwrap(), "a pause is a cut point");
    }

    #[test]
    fn the_first_cut_waits_for_the_timing() {
        // Far apart: an establishing wide, then the speaker changes.
        let people = vec![at(-1.0, 0.0, 0.0), at(10.0, 0.0, 0.0)];
        let mut d = Director::new();
        let quiet = |speaker: usize| Some(Talk { speaker, to: None, mid_line: false, pause: false });
        d.step(0.1, &people, quiet(0), &open).unwrap();
        assert_eq!(d.shot.as_ref().unwrap().pick, Pick::Wide(vec![0, 1]));
        let before = d.cuts;
        for _ in 0..24 {
            d.step(0.1, &people, quiet(1), &open).unwrap();
        }
        assert_eq!(d.cuts, before, "no cut before 2.5 s");
        d.step(0.1, &people, quiet(1), &open).unwrap();
        d.step(0.1, &people, quiet(1), &open).unwrap();
        assert_eq!(d.cuts, before + 1, "one cut once 2.5 s have passed");
        assert!(d.shot.as_ref().unwrap().pick.subjects().contains(&1));
    }

    #[test]
    fn one_who_walks_off_forces_a_cut_at_once() {
        let mut people = vec![at(-1.0, 0.0, 0.0), at(1.0, 0.0, 0.0)];
        let mut d = Director::new();
        d.step(0.1, &people, None, &open).unwrap();
        people[0] = None;
        let talk = Talk { speaker: 1, to: None, mid_line: true, pause: false };
        let changed = d.step(0.1, &people, Some(talk), &open).unwrap();
        assert!(changed, "a shot with a missing subject must be replaced even mid-line");
        assert_eq!(d.shot.as_ref().unwrap().pick, Pick::Medium(1));
        assert_good(&people, &d, &open);
    }

    #[test]
    fn four_in_a_crowded_room_get_a_wide_that_holds_them_all() {
        let people = vec![at(-2.0, -1.0, 0.0), at(2.0, -1.0, 3.0), at(-1.5, 1.5, -2.0), at(1.8, 1.2, 1.0)];
        let mut d = Director::new();
        d.step(0.1, &people, None, &open).unwrap();
        assert_eq!(d.shot.as_ref().unwrap().pick, Pick::Wide(vec![0, 1, 2, 3]));
        assert_good(&people, &d, &open);
    }

    #[test]
    fn someone_stepping_between_camera_and_subject_is_avoided() {
        // Subject 0 faces +Z; subject 1 stands in front of them, where the
        // straight-on camera would be.
        let people = vec![at(0.0, 0.0, 0.0), at(0.0, 1.4, 0.0)];
        let shot = place(&people, &Pick::Medium(0), &open, 0.0).unwrap();
        check(&people, &shot, &open).unwrap();
        let p1 = aim(&people[1].unwrap());
        assert!(segment_distance(p1, shot.eye, shot.look) >= BODY);
        assert!((shot.eye - shot.look).normalize().z < 0.9, "camera moved off the straight-on line");
    }

    #[test]
    fn a_wall_right_behind_the_camera_is_not_used() {
        // A wall just behind the straight-on camera spot (2.2 m out).
        let wall = |p: Vec3| p.z > 2.4 && p.z < 9.0 && p.x.abs() < 9.0;
        let people = vec![at(0.0, 0.0, 0.0)];
        let shot = place(&people, &Pick::Medium(0), &wall, 0.0).unwrap();
        // Swing 0 (straight on) fails: the lens would sit 0.25 m from the wall.
        // Swing 30 at 2.2 m is the first candidate with room: x = 2.2 sin 30, z = 2.2 cos 30.
        let expected = Vec3::new(1.1, 1.445 + 0.3, 2.2 * 30f32.to_radians().cos());
        assert!(shot.eye.abs_diff_eq(expected, 1e-3), "eye at {:?}, expected {expected:?}", shot.eye);
        assert_eq!(shot.fov, 40.0, "the first lens is used");
        assert!(!wall(shot.eye + Vec3::Z * LENS_ROOM), "room behind the lens is clear");
        check(&people, &shot, &wall).unwrap();
    }

    #[test]
    fn a_subject_who_enters_a_door_and_is_gone_is_left_out() {
        let mut people = vec![at(-1.0, 0.0, 0.0), at(1.0, 0.0, 0.0)];
        let mut d = Director::new();
        d.step(0.1, &people, None, &open).unwrap();
        people[1] = None;
        let changed = d.step(0.1, &people, None, &open).unwrap();
        assert!(changed);
        assert_eq!(d.shot.as_ref().unwrap().pick, Pick::Medium(0));
        // Nobody left: hold the last shot, no panic.
        people[0] = None;
        assert_eq!(d.step(0.1, &people, None, &open), Ok(false));
    }

    #[test]
    fn camera_follows_a_walker_without_a_cut_and_keeps_them_in_picture() {
        let mut people = vec![at(0.0, 0.0, 0.0)];
        let mut d = Director::new();
        d.step(0.1, &people, None, &open).unwrap();
        let cuts = d.cuts;
        for _ in 0..60 {
            if let Some(p) = people[0].as_mut() {
                p.at.x += 0.1;
            }
            d.step(0.1, &people, None, &open).unwrap();
            assert_good(&people, &d, &open);
        }
        assert_eq!(d.cuts, cuts, "a walker followed by the camera must not cause a cut");
    }

    #[test]
    fn follow_eases_so_the_eye_does_not_jump() {
        let mut people = vec![at(0.0, 0.0, 0.0)];
        let mut d = Director::new();
        d.step(0.1, &people, None, &open).unwrap();
        let start = d.shot.as_ref().unwrap().eye;
        people[0].as_mut().unwrap().at.x += 1.0;
        d.step(0.1, &people, None, &open).unwrap();
        let moved = (d.shot.as_ref().unwrap().eye - start).length();
        assert!(moved < 0.5, "eye jumped {moved} m in 0.1 s");
    }

    #[test]
    fn a_wall_across_the_path_ends_the_follow() {
        let mut people = vec![at(0.0, 0.0, 0.0)];
        let mut d = Director::new();
        d.step(0.1, &people, None, &open).unwrap();
        let shot = d.shot.clone().unwrap();
        // The walker moves 1 m; the follow would ease the eye toward the new ideal.
        people[0].as_mut().unwrap().at.x += 1.0;
        let look = look_at(&people, &shot.pick.subjects()).unwrap();
        let ideal = look + shot.offset;
        let next = shot.eye.lerp(ideal, 0.2 * FOLLOW_RATE);
        let mid = shot.eye.lerp(next, 0.5);
        // Without the slab the follow goes through.
        assert!(track(&shot, &people, &open, 0.1).is_some());
        // A slab centred on the middle of the move: the eye starts outside it,
        // and the follow stops rather than pass through.
        let slab = move |p: Vec3| (p - mid).length() < 0.05;
        assert!(!slab(shot.eye), "the eye must start outside the slab");
        assert!(slab(mid), "the path must run through the slab");
        assert!(track(&shot, &people, &slab, 0.1).is_none());
    }
}
