//! What medics can do for whom, and what they ask for it.

/// What brought somebody down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Fist,
    Blunt,
    Car,
    Fall,
    Blade,
    Shot,
    Fire,
    Blast,
}

/// After this many seconds the chance has halved.
const HALF: f32 = 90.0;

/// Whether somebody gets up again who lies there for `seconds`. `dice` is from 0 to 1.
pub fn gets_up(cause: Cause, seconds: f32, dice: f32) -> bool {
    let at_once = match cause {
        Cause::Fist => 0.98,
        Cause::Blunt => 0.85,
        Cause::Car | Cause::Fall => 0.65,
        Cause::Blade => 0.55,
        Cause::Shot => 0.4,
        Cause::Fire => 0.3,
        Cause::Blast => 0.2,
    };
    dice < at_once * 0.5f32.powf(seconds.max(0.0) / HALF)
}

/// What they have again once they stand.
pub const HEALTH: f32 = 45.0;
/// The share of their full health that somebody has at least whom medics patched up while they were alive.
pub const SHARE: f32 = 0.6;

/// What a medic takes for patching somebody up who has `now` of `full`: nothing when there is nothing to do.
pub fn price(now: f32, full: f32) -> Option<i64> {
    let missing = full - now;
    (missing >= 1.0 && now > 0.0).then(|| 20 + missing.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blow_is_better_than_a_bullet_and_sooner_is_better_than_later() {
        let share = |cause, seconds| (0..1000).filter(|i| gets_up(cause, seconds, *i as f32 / 1000.0)).count();
        assert!(share(Cause::Fist, 0.0) > share(Cause::Car, 0.0) && share(Cause::Car, 0.0) > share(Cause::Shot, 0.0));
        assert!(share(Cause::Shot, 0.0) > 350 && share(Cause::Shot, 180.0) < 110);
    }

    #[test]
    fn only_the_hurt_pay() {
        assert_eq!((price(100.0, 100.0), price(99.5, 100.0), price(0.0, 100.0)), (None, None, None));
        assert_eq!((price(40.0, 100.0), price(99.0, 100.0)), (Some(80), Some(21)));
    }
}
