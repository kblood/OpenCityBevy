//! How a sequence begins, runs, is skipped and ends. It counts real seconds; the game's own clock stands still.

/// How long a key is held to skip.
pub const HOLD: f32 = 0.5;
/// The game's own picture goes to black, and the film's at its end.
const OPENS: f32 = 0.45;
const CLOSES: f32 = 0.3;
/// And the game has at least so long to come to a stop, also where there was no picture.
const SETTLES: f32 = 0.1;
/// How long the streets have to fill behind the black before a film that asks for it.
const COVER: f32 = 1.2;
/// Longer than this nobody waits for a cast that does not come.
const PATIENCE: f32 = 5.0;
/// The hint stands this long after a tap, and at the start.
const HINT: f32 = 2.6;
/// A picture from `Stills` stays this long on the screen, in seconds of the film's own time.
pub const STILL: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// Black; the game runs, but nobody has the keys.
    Cover,
    /// The game stands still and its picture darkens; the cast is put up behind the black.
    #[default]
    Opening,
    Running,
    /// To black again.
    Closing,
    Over,
}

/// A key that has to be held. One that was down before does not count until it was let go.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hold {
    armed: bool,
    pub seconds: f32,
    pub hint: f32,
}
impl Hold {
    /// Is it done?
    pub fn step(&mut self, down: bool, dt: f32) -> bool {
        self.hint = (self.hint - dt).max(0.0);
        if !down {
            (self.armed, self.seconds) = (true, 0.0);
        } else if self.armed {
            self.seconds += dt;
            self.hint = HINT;
        }
        self.seconds >= HOLD
    }
}

/// What the reel hears in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Heard {
    pub dt: f32,
    /// The skip key is down.
    pub held: bool,
    /// The pause menu is open.
    pub paused: bool,
    /// Everybody is in their place.
    pub ready: bool,
}

#[derive(Clone, Debug)]
pub struct Reel {
    pub stage: Stage,
    /// Seconds in this stage.
    since: f32,
    /// The second of the film.
    pub t: f32,
    seconds: f32,
    /// It ends in the game's own view, without black.
    stays: bool,
    pub hold: Hold,
    pub skipped: bool,
    pub black: f32,
    /// One picture of `Stills`: it ends after [`STILL`] seconds of the film, and has no sound.
    pub still: bool,
}

impl Reel {
    pub fn new(seconds: f32, cover: bool, stays: bool) -> Reel {
        let stage = if cover { Stage::Cover } else { Stage::Opening };
        let black = if cover { 1.0 } else { 0.0 };
        Reel { stage, since: 0.0, t: 0.0, seconds, stays, hold: Hold::default(), skipped: false, black, still: false }
    }

    /// Begins at the film's second `at` instead of the first. It still opens from the black like any other.
    pub fn seek(mut self, at: f32) -> Reel {
        self.t = at.clamp(0.0, self.seconds);
        self
    }

    /// Only one picture: it ends a moment after it has begun.
    pub fn still(mut self) -> Reel {
        self.still = true;
        self
    }

    /// The game stands still.
    pub fn frozen(&self) -> bool {
        !matches!(self.stage, Stage::Cover | Stage::Over)
    }
    /// The camera is the film's.
    pub fn filming(&self) -> bool {
        self.frozen() && self.stage != Stage::Opening && (self.stage != Stage::Closing || self.t > 0.0)
    }
    /// How much of the ring is full.
    pub fn ring(&self) -> f32 {
        (self.hold.seconds / HOLD).min(1.0)
    }

    pub fn step(&mut self, heard: Heard) {
        if heard.paused {
            // Whatever closed the menu does not skip the film.
            (self.hold.armed, self.hold.seconds) = (false, 0.0);
            return;
        }
        self.since += heard.dt;
        if self.hold.step(heard.held, heard.dt) && !matches!(self.stage, Stage::Closing | Stage::Over) {
            self.skipped = true;
            // The streets fill for as long as if somebody watched: the same game comes after it.
            if self.stage != Stage::Cover {
                self.go(Stage::Closing);
            }
        }
        match self.stage {
            Stage::Cover => {
                if self.since >= COVER {
                    self.go(if self.skipped { Stage::Closing } else { Stage::Opening });
                }
            }
            Stage::Opening => {
                self.black = (self.black + heard.dt / OPENS).min(1.0);
                if self.black >= 1.0 && (heard.ready || self.since > PATIENCE) {
                    self.black = 0.0;
                    self.hold.hint = HINT;
                    self.go(Stage::Running);
                }
            }
            Stage::Running => {
                self.t += heard.dt;
                if self.t >= self.seconds {
                    self.t = self.seconds;
                    self.go(if self.stays { Stage::Over } else { Stage::Closing });
                } else if self.still && self.since >= STILL {
                    self.go(Stage::Closing);
                }
            }
            Stage::Closing => {
                // The picture goes on while it darkens.
                if self.t > 0.0 {
                    self.t = (self.t + heard.dt).min(self.seconds);
                }
                self.black = (self.black + heard.dt / CLOSES).min(1.0);
                if self.black >= 1.0 && self.since >= SETTLES - 1e-3 {
                    self.go(Stage::Over);
                }
            }
            Stage::Over => {}
        }
    }

    fn go(&mut self, stage: Stage) {
        (self.stage, self.since) = (stage, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Runs it with the key as `held` says for each second, and gives back the seconds it took.
    fn run(reel: &mut Reel, held: impl Fn(f32) -> bool) -> f32 {
        let mut t = 0.0;
        while reel.stage != Stage::Over && t < 60.0 {
            reel.step(Heard { dt: DT, held: held(t), paused: false, ready: t > 1.0 });
            t += DT;
        }
        t
    }

    #[test]
    fn it_opens_waits_for_the_cast_runs_and_closes() {
        let mut reel = Reel::new(8.0, false, false);
        let took = run(&mut reel, |_| false);
        assert!((9.2..9.6).contains(&took), "{took}");
        assert!(!reel.skipped && reel.black == 1.0 && reel.t == 8.0);
        let mut home = Reel::new(8.0, true, true);
        run(&mut home, |_| false);
        assert_eq!((home.black, home.t), (0.0, 8.0), "it ends in the game without black");
    }

    #[test]
    fn a_held_key_skips_at_any_moment_and_a_tap_never() {
        // From the first frame, while it opens, in the middle and near the end; also with black before it.
        for at in [0.02, 0.3, 1.2, 4.0, 8.4] {
            for cover in [false, true] {
                let mut reel = Reel::new(8.0, cover, false);
                let took = run(&mut reel, |t| t >= at);
                assert!(reel.skipped, "held from {at}");
                let done = if cover { (at + HOLD).max(COVER) } else { at + HOLD };
                assert!(took < done + CLOSES + 0.1, "held from {at}, over at {took}");
            }
        }
        let mut reel = Reel::new(8.0, false, false);
        run(&mut reel, |t| t % 1.0 > 0.6);
        assert!(!reel.skipped, "0.4 s is a tap, however often");
    }

    #[test]
    fn a_key_that_was_down_before_does_not_count() {
        let mut reel = Reel::new(8.0, false, false);
        run(&mut reel, |_| true);
        assert!(!reel.skipped);
        let mut reel = Reel::new(8.0, false, false);
        run(&mut reel, |t| !(3.0..3.1).contains(&t));
        assert!(reel.skipped, "let go once, it does");
    }

    #[test]
    fn the_pause_menu_holds_it() {
        let mut reel = Reel::new(8.0, false, false);
        for _ in 0..120 {
            reel.step(Heard { dt: DT, held: false, paused: false, ready: true });
        }
        let t = reel.t;
        for _ in 0..600 {
            reel.step(Heard { dt: DT, held: true, paused: true, ready: true });
        }
        assert_eq!((reel.t, reel.stage, reel.ring()), (t, Stage::Running, 0.0));
        reel.step(Heard { dt: DT, held: true, paused: false, ready: true });
        assert_eq!(reel.ring(), 0.0, "the key that chose Resume is still down");
    }
}
