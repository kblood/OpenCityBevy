//! The small games of hand: a bar drawn along a door, a pick turned in a lock, a wave to follow, signs to repeat. Pure rules: keys go
//! in, and what to draw comes out.

use crate::Dice;
use std::f32::consts::TAU;

/// What the player's hand does in a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// -1 to 1, to the right and up.
    pub x: f32,
    pub y: f32,
    /// Held down.
    pub hold: bool,
}
impl Keys {
    fn sign(&self) -> Option<Sign> {
        const FAR: f32 = 0.5;
        if self.x.abs().max(self.y.abs()) < FAR {
            return None;
        }
        Some(match self.x.abs() >= self.y.abs() {
            true if self.x > 0.0 => Sign::Right,
            true => Sign::Left,
            false if self.y > 0.0 => Sign::Up,
            false => Sign::Down,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Up,
    Right,
    Down,
    Left,
}
impl Sign {
    pub const ALL: [Sign; 4] = [Sign::Up, Sign::Right, Sign::Down, Sign::Left];
    fn row(dice: &mut Dice, n: usize) -> Vec<Sign> {
        let mut row: Vec<Sign> = Vec::with_capacity(n);
        while row.len() < n {
            let next = Sign::ALL[dice.roll() as usize % 4];
            // Never the same twice in a row: that is hard to see.
            if row.last() != Some(&next) {
                row.push(next);
            }
        }
        row
    }
}

/// How somebody plays who wants it easier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ease {
    #[default]
    None,
    /// Twice the room to hit.
    Wide,
    /// No game: hold the key as long as the work takes.
    Hold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Works,
    Done,
    /// It clicked and gave nothing.
    Slip,
    /// Twisted too hard.
    Twist,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Game {
    /// The hand goes up while the key is held; let go, it strikes.
    Blow { up: f32 },
    /// Find the place where the handle gives a jerk, and pull.
    Bar { at: f32, right: f32 },
    /// Turn until it gives, and let go there. So many pins are left.
    Pick { at: f32, right: f32, pins: u8, strain: f32, turns: bool },
    /// Keep one wave on the other for a second. So many more after this one.
    Wave { off: f32, drift: f32, on: f32, time: f32, more: u8, fast: f32 },
    /// Look, then repeat.
    Signs { row: Vec<Sign>, shown: f32, done: usize, idle: f32, last: Option<Sign> },
    /// The loud way: hold each sign until it takes.
    Force { row: Vec<Sign>, done: usize, held: f32, each: f32 },
    /// Hold the key; so many seconds of work are done, of so many.
    Hold { done: f32, all: f32 },
}

/// Seconds the hand needs up to the strike.
pub const RAISED: f32 = 0.4;
/// How far to each side of the right place the bar and the pick still catch, and how near it is felt.
const CATCH: f32 = 0.045;
const FELT: f32 = 0.16;
const DRAWN: f32 = 0.34;
const TURNED: f32 = 0.38;
/// Pushing on past the right place for so long is a hard twist.
const TOO_HARD: f32 = 0.4;
const ON_WAVE: f32 = 0.13;
const STAYS: f32 = 1.0;
/// The reader's patience for one wave.
pub const PATIENCE: f32 = 9.0;
/// Each sign is shown for so long, and the board waits so long for an answer.
pub const BLINK: f32 = 0.45;
const WAITS: f32 = 2.0;

impl Game {
    pub fn bar(dice: &mut Dice) -> Game {
        Game::Bar { at: 0.0, right: dice.between(0.3, 0.92) }
    }
    pub fn pick(dice: &mut Dice, grade: u8) -> Game {
        Game::Pick { at: 0.0, right: dice.between(0.3, 0.9), pins: grade.clamp(1, 2), strain: 0.0, turns: false }
    }
    pub fn wave(dice: &mut Dice, grade: u8) -> Game {
        let side = if dice.share() < 0.5 { -1.0 } else { 1.0 };
        let more = u8::from(grade >= 4);
        Game::Wave { off: side * dice.between(0.55, 0.95), drift: dice.between(0.0, TAU), on: 0.0, time: 0.0, more, fast: 1.0 }
    }
    pub fn signs(dice: &mut Dice, n: usize) -> Game {
        Game::Signs { row: Sign::row(dice, n), shown: 0.0, done: 0, idle: 0.0, last: None }
    }
    pub fn force(dice: &mut Dice, grade: u8) -> Game {
        const N: usize = 6;
        let all = if grade >= 4 { 18.0 } else { 12.0 };
        Game::Force { row: Sign::row(dice, N), done: 0, held: 0.0, each: all / N as f32 }
    }
    /// The same work by holding one key.
    pub fn held(self) -> Game {
        let all = match &self {
            Game::Blow { .. } => return self,
            Game::Bar { .. } => 3.5,
            Game::Pick { pins, .. } => 2.0 + 1.5 * f32::from(*pins),
            Game::Wave { more, .. } => 6.0 + 4.0 * f32::from(*more),
            Game::Signs { row, .. } => 1.2 * row.len() as f32,
            Game::Force { row, each, .. } => each * row.len() as f32,
            Game::Hold { all, .. } => *all,
        };
        Game::Hold { done: 0.0, all }
    }

    /// `wide`: how much more room there is than on the first day.
    pub fn step(&mut self, keys: Keys, dt: f32, wide: f32, dice: &mut Dice) -> Word {
        match self {
            Game::Hold { done, all } => {
                *done = if keys.hold { *done + dt } else { (*done - dt).max(0.0) };
                if *done >= *all { Word::Done } else { Word::Works }
            }
            Game::Blow { up } => {
                if keys.hold {
                    *up += dt;
                    return Word::Works;
                }
                // A tap is not enough of a swing.
                let strikes = *up >= RAISED;
                *up = 0.0;
                if strikes { Word::Done } else { Word::Works }
            }
            Game::Bar { at, right } => {
                *at = (*at + keys.x * DRAWN * dt).clamp(0.0, 1.0);
                if !keys.hold {
                    return Word::Works;
                }
                if (*at - *right).abs() <= CATCH * wide {
                    return Word::Done;
                }
                (*at, *right) = (0.0, dice.between(0.3, 0.92));
                Word::Slip
            }
            Game::Pick { at, right, pins, strain, turns } => {
                let caught = (*at - *right).abs() <= CATCH * wide;
                if keys.x.abs() > 0.2 {
                    *turns = true;
                    *at = (*at + keys.x * TURNED * dt).clamp(0.0, 1.0);
                    *strain = if *at > *right + CATCH * wide { *strain + dt } else { 0.0 };
                    if *strain < TOO_HARD {
                        return Word::Works;
                    }
                    (*at, *strain, *turns) = (0.0, 0.0, false);
                    return Word::Twist;
                }
                if !std::mem::take(turns) || !caught {
                    return Word::Works;
                }
                *pins -= 1;
                (*at, *right, *strain) = (0.0, dice.between(0.3, 0.9), 0.0);
                if *pins == 0 { Word::Done } else { Word::Works }
            }
            Game::Wave { off, drift, on, time, more, fast } => {
                *time += dt;
                *drift += dt * 1.7 * *fast;
                *off = (*off + (keys.x * 0.95 + drift.sin() * 0.16 * *fast) * dt).clamp(-1.0, 1.0);
                *on = if off.abs() <= ON_WAVE * wide { *on + dt } else { (*on - dt * 2.0).max(0.0) };
                if *on >= STAYS {
                    if *more == 0 {
                        return Word::Done;
                    }
                    // The other rhythm.
                    let side = if *off < 0.0 { 1.0 } else { -1.0 };
                    (*more, *on, *time, *fast, *off) = (*more - 1, 0.0, 0.0, 1.8, side * dice.between(0.6, 0.95));
                    return Word::Works;
                }
                if *time < PATIENCE {
                    return Word::Works;
                }
                let side = if dice.share() < 0.5 { -1.0 } else { 1.0 };
                (*time, *on, *off) = (0.0, 0.0, side * dice.between(0.55, 0.95));
                Word::Slip
            }
            Game::Signs { row, shown, done, idle, last } => {
                *shown += dt;
                let sign = keys.sign();
                let pressed = sign.filter(|_| *last != sign);
                *last = sign;
                if *shown < BLINK * row.len() as f32 {
                    return Word::Works;
                }
                *idle += dt;
                match pressed {
                    Some(s) if s == row[*done] => {
                        (*done, *idle) = (*done + 1, 0.0);
                        if *done == row.len() {
                            return Word::Done;
                        }
                    }
                    None if *idle < WAITS => {}
                    _ => {
                        let word = if pressed.is_some() { Word::Slip } else { Word::Works };
                        (*row, *shown, *done, *idle) = (Sign::row(dice, row.len()), 0.0, 0, 0.0);
                        return word;
                    }
                }
                Word::Works
            }
            Game::Force { row, done, held, each } => {
                *held = if keys.sign() == Some(row[*done]) { *held + dt } else { (*held - dt * 0.5).max(0.0) };
                if *held >= *each {
                    (*done, *held) = (*done + 1, 0.0);
                }
                if *done == row.len() {
                    // Asked again it is still done.
                    *done -= 1;
                    return Word::Done;
                }
                Word::Works
            }
        }
    }

    /// What the hands feel, 0 to 1: the handle's jerk, the pin that gives.
    pub fn feels(&self) -> f32 {
        match self {
            Game::Bar { at, right } | Game::Pick { at, right, .. } => (1.0 - (at - right).abs() / FELT).clamp(0.0, 1.0),
            Game::Wave { on, .. } => on / STAYS,
            _ => 0.0,
        }
    }

    /// How somebody plays it who knows how, for tests and play scripts.
    pub fn answer(&self) -> Keys {
        let turn = |far: f32| (far * 12.0).clamp(-1.0, 1.0);
        match self {
            Game::Hold { .. } => Keys { hold: true, ..Keys::default() },
            Game::Blow { up } => Keys { hold: *up < RAISED + 0.1, ..Keys::default() },
            Game::Bar { at, right } => {
                let far = right - at;
                Keys { x: if far.abs() < 0.02 { 0.0 } else { turn(far).max(0.3) }, hold: far.abs() < 0.02, ..Keys::default() }
            }
            Game::Pick { at, right, .. } => Keys { x: if right - at < 0.01 { 0.0 } else { 1.0 }, ..Keys::default() },
            Game::Wave { off, .. } => Keys { x: turn(-off * 0.5), ..Keys::default() },
            Game::Signs { row, shown, done, last, .. } if *shown >= BLINK * row.len() as f32 && last.is_none() => Self::hand(row[*done]),
            Game::Signs { .. } => Keys::default(),
            Game::Force { row, done, .. } => Self::hand(row[*done]),
        }
    }
    fn hand(sign: Sign) -> Keys {
        let (x, y) = match sign {
            Sign::Up => (0.0, 1.0),
            Sign::Down => (0.0, -1.0),
            Sign::Left => (-1.0, 0.0),
            Sign::Right => (1.0, 0.0),
        };
        Keys { x, y, hold: false }
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

/// How a part of the picture is meant: something of the frame, the player's hand, nearly right, right, or wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Frame,
    Hand,
    Near,
    Good,
    Bad,
}
/// A part of the picture of a game, which is one wide and one high, from its upper left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Box { at: [f32; 2], size: [f32; 2], ink: Ink },
    Arrow { at: [f32; 2], sign: Sign, ink: Ink },
}

impl Game {
    pub fn picture(&self) -> Vec<Part> {
        let bx = |x: f32, y: f32, w: f32, h: f32, ink: Ink| Part::Box { at: [x, y], size: [w, h], ink };
        let feel = |f: f32| {
            if f > 0.72 {
                Ink::Good
            } else if f > 0.05 {
                Ink::Near
            } else {
                Ink::Hand
            }
        };
        match self {
            Game::Hold { done, all } => {
                vec![bx(0.05, 0.4, 0.9, 0.2, Ink::Frame), bx(0.05, 0.4, 0.9 * (done / all).min(1.0), 0.2, Ink::Good)]
            }
            Game::Blow { up } => {
                let k = (up / RAISED).min(1.0);
                let ink = if k >= 1.0 { Ink::Good } else { Ink::Hand };
                vec![bx(0.05, 0.4, 0.9, 0.2, Ink::Frame), bx(0.05, 0.4, 0.9 * k, 0.2, ink)]
            }
            Game::Bar { at, .. } => {
                let f = self.feels();
                // The handle jerks as the bar comes near: seen as well as heard.
                vec![
                    bx(0.05, 0.62, 0.9, 0.06, Ink::Frame),
                    bx(0.04 + 0.9 * at, 0.3, 0.02, 0.38, feel(f)),
                    bx(0.42, 0.12 - 0.08 * f, 0.16, 0.08, feel(f)),
                ]
            }
            Game::Pick { at, pins, strain, .. } => {
                let ink = if *strain > 0.0 { Ink::Bad } else { feel(self.feels()) };
                let mut parts = Vec::with_capacity(20);
                // Half a dial, and the pick on it.
                let on = |k: f32| {
                    let a = std::f32::consts::PI * (1.0 - k);
                    [0.5 + 0.3 * a.cos(), 0.85 - 0.62 * a.sin()]
                };
                for i in 0..13 {
                    let [x, y] = on(i as f32 / 12.0);
                    parts.push(bx(x - 0.008, y - 0.02, 0.016, 0.04, Ink::Frame));
                }
                let [x, y] = on(*at);
                parts.push(bx(x - 0.02, y - 0.05, 0.04, 0.1, ink));
                for i in 0..*pins {
                    parts.push(bx(0.46 + 0.05 * f32::from(i), 0.8, 0.03, 0.1, Ink::Hand));
                }
                parts
            }
            Game::Wave { off, on, drift, fast, .. } => {
                const N: usize = 30;
                let mut parts = Vec::with_capacity(2 * N + 2);
                let ink = if off.abs() < ON_WAVE { Ink::Good } else { Ink::Hand };
                for i in 0..N {
                    let x = i as f32 / N as f32;
                    let y = |shift: f32| 0.42 - 0.24 * ((x * 2.0 * *fast + drift * 0.15 + shift * 0.5) * TAU).sin();
                    parts.push(bx(0.05 + 0.9 * x, y(0.0), 0.025, 0.05, Ink::Frame));
                    parts.push(bx(0.05 + 0.9 * x, y(*off), 0.025, 0.05, ink));
                }
                parts.push(bx(0.05, 0.86, 0.9, 0.06, Ink::Frame));
                parts.push(bx(0.05, 0.86, 0.9 * (on / STAYS).min(1.0), 0.06, Ink::Good));
                parts
            }
            Game::Signs { row, shown, done, .. } => {
                let lit = (shown / BLINK) as usize;
                let shows = lit < row.len();
                let step = 1.0 / row.len() as f32;
                let part = |(i, sign): (usize, &Sign)| {
                    let at = [step * (i as f32 + 0.5), 0.5];
                    match () {
                        _ if shows && i == lit => Part::Arrow { at, sign: *sign, ink: Ink::Near },
                        _ if !shows && i < *done => Part::Arrow { at, sign: *sign, ink: Ink::Good },
                        _ => Part::Box { at: [at[0] - 0.03, 0.44], size: [0.06, 0.12], ink: if shows { Ink::Frame } else { Ink::Hand } },
                    }
                };
                row.iter().enumerate().map(part).collect()
            }
            Game::Force { row, done, held, each } => {
                let step = 1.0 / row.len() as f32;
                let mut parts: Vec<Part> = row
                    .iter()
                    .enumerate()
                    .map(|(i, sign)| {
                        let ink = if i < *done {
                            Ink::Good
                        } else if i == *done {
                            Ink::Near
                        } else {
                            Ink::Frame
                        };
                        Part::Arrow { at: [step * (i as f32 + 0.5), 0.35], sign: *sign, ink }
                    })
                    .collect();
                parts.push(bx(0.05, 0.75, 0.9, 0.1, Ink::Frame));
                parts.push(bx(0.05, 0.75, 0.9 * (held / each).min(1.0), 0.1, Ink::Good));
                parts
            }
        }
    }
    /// What to do, with the player's own keys to be filled in.
    pub fn hint(&self) -> &'static str {
        match self {
            Game::Hold { .. } => "Hold {jump}",
            Game::Blow { .. } => "Hold {jump}, let go to strike",
            Game::Bar { .. } => "Left and right: feel for the jerk · {jump}: pull",
            Game::Pick { .. } => "Hold right: turn · let go where it gives",
            Game::Wave { .. } => "Left and right: lay the waves together",
            Game::Signs { .. } => "Look, then repeat the arrows",
            Game::Force { .. } => "Hold each arrow until it takes",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Plays to the end. Seconds, slips and twists.
    fn play(mut game: Game, how: impl Fn(&Game, f32) -> Keys, wide: f32) -> (f32, u32, u32) {
        let (mut t, mut slips, mut twists, mut dice) = (0.0, 0, 0, Dice(5));
        while t < 60.0 {
            t += DT;
            let keys = how(&game, t);
            match game.step(keys, DT, wide, &mut dice) {
                Word::Done => return (t, slips, twists),
                Word::Slip => slips += 1,
                Word::Twist => twists += 1,
                Word::Works => {}
            }
        }
        (f32::INFINITY, slips, twists)
    }

    #[test]
    fn whoever_knows_how_is_as_quick_as_the_plan_says() {
        for seed in 0..60 {
            let d = &mut Dice(seed);
            let clean = |g: Game, most: f32| {
                let (t, slips, twists) = play(g.clone(), |g, _| g.answer(), 1.0);
                assert!(t <= most && slips + twists == 0, "seed {seed}: {t} s, {slips} slips, {twists} twists of {g:?}");
                t
            };
            let bar = clean(Game::bar(d), 4.5);
            let start = clean(Game::signs(d, 2), 3.0);
            assert!(bar + start < 9.0, "a plain car");
            assert!(clean(Game::pick(d, 2), 7.0) + clean(Game::signs(d, 3), 4.0) < 13.0, "one with an alarm");
            clean(Game::wave(d, 3), 6.0);
            clean(Game::wave(d, 4), 11.0);
            let force = clean(Game::force(d, 3), 14.0);
            assert!(force >= 12.0 && clean(Game::force(d, 4), 20.0) >= 18.0, "the loud way is the slow one");
            assert!(clean(Game::bar(d).held(), 3.6) > 3.4);
        }
    }

    #[test]
    fn a_tap_breaks_no_window_and_a_careless_hand_slips() {
        assert_eq!(play(Game::Blow { up: 0.0 }, |_, t| Keys { hold: t % 0.4 < 0.2, ..Keys::default() }, 1.0).0, f32::INFINITY);
        assert!((0.4..0.7).contains(&play(Game::Blow { up: 0.0 }, |g, _| g.answer(), 1.0).0));
        let mut bar = Game::Bar { at: 0.1, right: 0.5 };
        assert_eq!(bar.step(Keys { hold: true, ..Keys::default() }, DT, 1.0, &mut Dice(1)), Word::Slip);
        // Turning on and on.
        let (t, slips, twists) =
            play(Game::Pick { at: 0.0, right: 0.5, pins: 1, strain: 0.0, turns: false }, |_, _| Keys { x: 1.0, ..Keys::default() }, 1.0);
        assert!(t.is_infinite() && slips == 0 && twists > 10);
        let wrong =
            |g: &Game, t: f32| if t < 2.0 { Keys::default() } else { Keys { x: -g.answer().x, y: -g.answer().y, ..Keys::default() } };
        assert!(play(Game::signs(&mut Dice(3), 3), wrong, 1.0).1 > 5);
        assert!(play(Game::wave(&mut Dice(3), 3), |_, _| Keys::default(), 0.1).1 >= 5, "it loses patience");
    }

    #[test]
    fn twice_the_room_is_twice_as_easy() {
        let pull = |wide: f32| Game::Bar { at: 0.42, right: 0.5 }.step(Keys { hold: true, ..Keys::default() }, DT, wide, &mut Dice(1));
        assert_eq!([pull(1.0), pull(2.0)], [Word::Slip, Word::Done]);
    }

    #[test]
    fn every_picture_stays_in_its_frame() {
        let d = &mut Dice(9);
        let all = [
            Game::bar(d),
            Game::pick(d, 2),
            Game::wave(d, 4),
            Game::signs(d, 4),
            Game::force(d, 4),
            Game::bar(d).held(),
            Game::Blow { up: 9.0 },
        ];
        for mut game in all {
            for _ in 0..600 {
                let keys = game.answer();
                if game.step(keys, DT, 1.0, d) == Word::Done {
                    break;
                }
                for part in game.picture() {
                    let (Part::Box { at, .. } | Part::Arrow { at, .. }) = part;
                    let size = if let Part::Box { size, .. } = part { size } else { [0.0; 2] };
                    assert!((0..2).all(|i| at[i] >= 0.0 && at[i] + size[i] <= 1.001), "{part:?} of {game:?}");
                }
            }
        }
    }
}
