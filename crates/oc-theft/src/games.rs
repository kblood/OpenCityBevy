//! The small games of hand: a pick or a dial turned until it gives, signs to repeat, and work that only takes its time. Pure rules:
//! keys go in, and what to draw comes out.

use crate::Dice;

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
    /// Turn until it gives, and let go there. So many pins are left.
    Pick { at: f32, right: f32, pins: u8, strain: f32, turns: bool },
    /// The arrows, one at a time: the next one is shown, and it is pressed within `limit` seconds. A late or wrong one is a slip.
    Signs { row: Vec<Sign>, done: usize, idle: f32, last: Option<Sign>, limit: f32 },
    /// Hold the key; so many seconds of work are done, of so many. Let go, what is done stays done.
    Hold { done: f32, all: f32 },
    /// One press starts it, and it runs on its own for so many seconds. Nothing to hold.
    Timed { done: f32, all: f32 },
    /// One press starts the swing, and it strikes by itself after [`SWING`] seconds.
    Swing { up: f32 },
}

/// Seconds the hand needs up to the strike.
pub const RAISED: f32 = 0.4;
/// Seconds the one-press swing at a car window takes, up to the strike.
pub const SWING: f32 = 0.5;
/// How far to each side of the right place the pick still catches, and how near it is felt.
const CATCH: f32 = 0.045;
const FELT: f32 = 0.16;
const TURNED: f32 = 0.38;
/// Pushing on past the right place for so long is a hard twist.
const TOO_HARD: f32 = 0.4;
/// The time for each arrow of a sequence by default: the owner's 1.5 seconds. The settings change it.
pub const KEY: f32 = 1.5;
/// The most pins a lock has, or numbers a dial.
const PINS: u8 = 3;

impl Game {
    pub fn pick(dice: &mut Dice, pins: u8) -> Game {
        Game::Pick { at: 0.0, right: dice.between(0.3, 0.9), pins: pins.clamp(1, PINS), strain: 0.0, turns: false }
    }
    pub fn signs(dice: &mut Dice, n: usize, limit: f32) -> Game {
        Game::Signs { row: Sign::row(dice, n), done: 0, idle: 0.0, last: None, limit }
    }
    /// The same work by holding one key.
    pub fn held(self) -> Game {
        let all = match &self {
            Game::Blow { .. } | Game::Swing { .. } | Game::Timed { .. } => return self,
            Game::Pick { pins, .. } => 2.0 + 1.5 * f32::from(*pins),
            Game::Signs { row, .. } => 1.2 * row.len() as f32,
            Game::Hold { all, .. } => *all,
        };
        Game::Hold { done: 0.0, all }
    }

    /// `wide`: how much more room there is than on the first day.
    pub fn step(&mut self, keys: Keys, dt: f32, wide: f32, dice: &mut Dice) -> Word {
        match self {
            Game::Hold { done, all } => {
                *done += if keys.hold { dt } else { 0.0 };
                if *done >= *all { Word::Done } else { Word::Works }
            }
            Game::Timed { done, all } => {
                *done += dt;
                if *done >= *all { Word::Done } else { Word::Works }
            }
            Game::Swing { up } => {
                // The press starts it; after that it goes on by itself, even if the key is let go.
                if keys.hold || *up > 0.0 {
                    *up += dt;
                    if *up >= SWING {
                        return Word::Done;
                    }
                }
                Word::Works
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
            Game::Signs { row, done, idle, last, limit } => {
                let sign = keys.sign();
                let pressed = sign.filter(|_| *last != sign);
                *last = sign;
                *idle += dt;
                match pressed {
                    Some(s) if s == row[*done] => {
                        (*done, *idle) = (*done + 1, 0.0);
                        if *done == row.len() {
                            return Word::Done;
                        }
                    }
                    // In time, and nothing pressed yet.
                    None if *idle <= *limit => {}
                    // Wrong, or late: a slip. The same arrow stays up with its whole time again, as in the hacking.
                    _ => {
                        *idle = 0.0;
                        return Word::Slip;
                    }
                }
                Word::Works
            }
        }
    }

    /// What the hands feel, 0 to 1: the pin that gives.
    pub fn feels(&self) -> f32 {
        match self {
            Game::Pick { at, right, .. } => (1.0 - (at - right).abs() / FELT).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// How somebody plays it who knows how, for tests and play scripts.
    pub fn answer(&self) -> Keys {
        match self {
            Game::Hold { .. } => Keys { hold: true, ..Keys::default() },
            Game::Blow { up } => Keys { hold: *up < RAISED + 0.1, ..Keys::default() },
            Game::Swing { up } => Keys { hold: *up == 0.0, ..Keys::default() },
            Game::Timed { .. } => Keys::default(),
            Game::Pick { at, right, .. } => Keys { x: if right - at < 0.01 { 0.0 } else { 1.0 }, ..Keys::default() },
            Game::Signs { row, done, last, .. } if last.is_none() => Self::hand(row[*done]),
            Game::Signs { .. } => Keys::default(),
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
            Game::Swing { up } => {
                let k = (up / SWING).min(1.0);
                let ink = if k >= 1.0 { Ink::Good } else { Ink::Hand };
                vec![bx(0.05, 0.4, 0.9, 0.2, Ink::Frame), bx(0.05, 0.4, 0.9 * k, 0.2, ink)]
            }
            Game::Timed { done, all } => {
                vec![bx(0.05, 0.4, 0.9, 0.2, Ink::Frame), bx(0.05, 0.4, 0.9 * (done / all).min(1.0), 0.2, Ink::Good)]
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
            Game::Signs { row, done, idle, limit, .. } => {
                // The arrows pressed so far in a strip on top, the one that is up in the middle, and the time left under it.
                let step = 1.0 / row.len() as f32;
                let mut parts: Vec<Part> = row
                    .iter()
                    .take(*done)
                    .enumerate()
                    .map(|(i, sign)| Part::Arrow { at: [step * (i as f32 + 0.5), 0.2], sign: *sign, ink: Ink::Good })
                    .collect();
                parts.push(Part::Arrow { at: [0.5, 0.5], sign: row[*done], ink: Ink::Near });
                if limit.is_finite() {
                    let left = (1.0 - idle / limit).clamp(0.0, 1.0);
                    parts.push(bx(0.05, 0.85, 0.9, 0.05, Ink::Frame));
                    parts.push(bx(0.05, 0.85, 0.9 * left, 0.05, Ink::Hand));
                }
                parts
            }
        }
    }
    /// What to do, with the player's own keys to be filled in.
    pub fn hint(&self) -> &'static str {
        match self {
            Game::Hold { .. } => "Hold {jump}",
            Game::Blow { .. } => "Hold {jump}, let go to strike",
            Game::Timed { .. } => "Wait",
            Game::Swing { .. } => "{fire}: swing at the glass",
            Game::Pick { .. } => "Hold right: turn · let go where it gives",
            Game::Signs { .. } => "Press the arrow that is shown, in time",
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
            clean(Game::pick(d, 1), 3.5);
            clean(Game::pick(d, 3), 10.0);
            clean(Game::signs(d, 5, KEY), 6.5);
            assert!(clean(Game::pick(d, 1).held(), 3.6) > 3.4);
        }
    }

    #[test]
    fn a_tap_breaks_no_window_and_a_careless_hand_slips() {
        assert_eq!(play(Game::Blow { up: 0.0 }, |_, t| Keys { hold: t % 0.4 < 0.2, ..Keys::default() }, 1.0).0, f32::INFINITY);
        assert!((0.4..0.7).contains(&play(Game::Blow { up: 0.0 }, |g, _| g.answer(), 1.0).0));
        // Turning on and on.
        let (t, slips, twists) =
            play(Game::Pick { at: 0.0, right: 0.5, pins: 1, strain: 0.0, turns: false }, |_, _| Keys { x: 1.0, ..Keys::default() }, 1.0);
        assert!(t.is_infinite() && slips == 0 && twists > 10);
        let wrong =
            |g: &Game, t: f32| if t < 2.0 { Keys::default() } else { Keys { x: -g.answer().x, y: -g.answer().y, ..Keys::default() } };
        assert!(play(Game::signs(&mut Dice(3), 3, KEY), wrong, 1.0).1 > 5);
    }

    #[test]
    fn twice_the_room_is_twice_as_easy() {
        let turned = || Game::Pick { at: 0.42, right: 0.5, pins: 1, strain: 0.0, turns: true };
        let gives = |wide: f32| turned().step(Keys::default(), DT, wide, &mut Dice(1));
        assert_eq!([gives(1.0), gives(2.0)], [Word::Works, Word::Done]);
    }

    #[test]
    fn each_arrow_has_its_own_time_and_nothing_is_to_be_remembered() {
        let d = &mut Dice(4);
        // Waiting past the time is one slip, and the same arrow stays; nothing is late before it.
        let mut late = Game::signs(d, 3, KEY);
        let slips = (0..(2.0 / DT) as usize).filter(|_| late.step(Keys::default(), DT, 1.0, d) == Word::Slip).count();
        assert_eq!(slips, 1);
        let mut half = Game::signs(d, 3, KEY);
        let right = half.answer();
        let _ = half.step(right, DT, 1.0, d);
        let _ = half.step(Keys::default(), DT, 1.0, d);
        let next = half.answer();
        assert!((0..(2.0 / DT) as usize).any(|_| half.step(Keys::default(), DT, 1.0, d) == Word::Slip));
        assert_eq!(half.answer(), next, "a slip takes back none of the arrows pressed so far");
        // Each arrow pressed in time is never a slip.
        let (t, slips, twists) = play(Game::signs(d, 6, KEY), |g, _| g.answer(), 1.0);
        assert!(t < 3.0 && slips == 0 && twists == 0, "{t} s, {slips} slips");
        // No limit: nothing is late.
        let mut free = Game::signs(d, 3, f32::INFINITY);
        assert!((0..(60.0 / DT) as usize).all(|_| free.step(Keys::default(), DT, 1.0, d) == Word::Works));
    }

    #[test]
    fn a_slip_keeps_the_same_arrow_up_with_its_time_begun_again() {
        let d = &mut Dice(8);
        let mut g = Game::signs(d, 3, KEY);
        let (row0, first) = match &g {
            Game::Signs { row, .. } => (row.clone(), row[0]),
            _ => unreachable!(),
        };
        // A wrong arrow is a slip, and the same row is still there with the same arrow first.
        let wrong = if first == Sign::Down { Sign::Up } else { Sign::Down };
        assert_eq!(g.step(Game::hand(wrong), DT, 1.0, d), Word::Slip);
        assert!(matches!(&g, Game::Signs { row, done: 0, idle, .. } if *row == row0 && *idle == 0.0));
        // Late: the time runs out on the same arrow, which is still the one to press.
        let slips = (0..(KEY / DT) as usize + 2).filter(|_| g.step(Keys::default(), DT, 1.0, d) == Word::Slip).count();
        assert_eq!(slips, 1);
        assert!(matches!(&g, Game::Signs { row, done: 0, .. } if *row == row0));
        // And the right arrow after that is taken.
        assert_eq!(g.step(Game::hand(first), DT, 1.0, d), Word::Works);
        assert!(matches!(&g, Game::Signs { done: 1, .. }));
    }

    #[test]
    fn one_press_is_enough_for_the_timed_work_and_the_swing() {
        let frames = |mut g: Game, press: bool| {
            (1..=400).find(|i| g.step(Keys { hold: press && *i == 1, ..Keys::default() }, DT, 1.0, &mut Dice(1)) == Word::Done)
        };
        let till = frames(Game::Timed { done: 0.0, all: 1.0 }, false).unwrap();
        assert!((till as f32 * DT - 1.0).abs() < 0.02, "{till} frames");
        let window = frames(Game::Swing { up: 0.0 }, true).unwrap();
        assert!((window as f32 * DT - SWING).abs() < 0.02, "{window} frames");
        assert!(frames(Game::Swing { up: 0.0 }, false).is_none(), "no press, no swing");
    }

    #[test]
    fn work_waits_for_whoever_looks_round() {
        let mut g = Game::Hold { done: 0.0, all: 1.0 };
        let mut step = |hold: bool| (0..30).map(|_| g.step(Keys { hold, ..Keys::default() }, DT, 1.0, &mut Dice(1))).last();
        assert_eq!(
            [step(true), step(false), step(false), step(true), step(true)].map(|w| w == Some(Word::Done)),
            [false, false, false, false, true]
        );
    }

    #[test]
    fn every_picture_stays_in_its_frame() {
        let d = &mut Dice(9);
        let all = [Game::pick(d, 3), Game::signs(d, 5, KEY), Game::pick(d, 1).held(), Game::Blow { up: 9.0 }];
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
