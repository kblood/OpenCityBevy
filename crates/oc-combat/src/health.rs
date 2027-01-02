//! What a hit does: armour, the part of the body, staggering and falling, cars and drops.

pub const FULL: f32 = 100.0;
pub const MOST_ARMOUR: f32 = 40.0;
/// With the heavy plates.
pub const PLATES: f32 = 80.0;
/// The share of a hit that armour takes while it lasts.
const ARMOUR_SHARE: f32 = 0.65;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Head,
    Chest,
    Arm,
    Leg,
}
impl Part {
    /// How much harder a shot there hurts.
    pub fn damage(self) -> f32 {
        if self == Part::Head { 1.6 } else { 1.0 }
    }
    /// How much of the push reaches the balance.
    pub fn balance(self) -> f32 {
        match self {
            Part::Head => 0.8,
            Part::Chest => 1.0,
            Part::Arm => 0.55,
            Part::Leg => 1.3,
        }
    }
}

/// Splits a hit between armour and health. Returns what is left of both.
pub fn take(health: f32, armour: f32, amount: f32, armour_helps: bool) -> (f32, f32) {
    let amount = amount.max(0.0);
    let stopped = if armour_helps { (amount * ARMOUR_SHARE).min(armour) } else { 0.0 };
    ((health - (amount - stopped)).max(0.0), armour - stopped)
}

/// How easily somebody is knocked off balance.
#[derive(Clone, Copy, Debug)]
pub struct Footing {
    stagger: f32,
    fall: f32,
    /// Balance found again each second.
    decay: f32,
}
pub const SHOT: Footing = Footing { stagger: 0.6, fall: 3.2, decay: 0.9 };
pub const BRAWLER: Footing = Footing { stagger: 1.75, fall: 3.2, decay: 1.7 };
pub const PLAYER: Footing = Footing { stagger: 1.6, fall: 4.1, decay: 0.9 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reaction {
    Flinch,
    /// Off balance this long.
    Stagger(f32),
    /// On the ground this long.
    Fall(f32),
}

/// Falling, lying and getting up again.
pub const DOWN: f32 = 0.7 + 1.8 + 0.9;

#[derive(Clone, Copy, Debug, Default)]
pub struct Balance {
    strain: f32,
    at: f64,
    hits: u32,
    first_hit: f64,
}
impl Balance {
    pub fn push(&mut self, impulse: f32, footing: Footing, now: f64) -> Reaction {
        const SCALE: f32 = 0.37;
        const WINDOW: f64 = 3.0;
        const HITS: u32 = 7;
        self.strain = (self.strain - footing.decay * (now - self.at) as f32).max(0.0) + impulse * SCALE;
        self.at = now;
        if now - self.first_hit > WINDOW {
            (self.hits, self.first_hit) = (0, now);
        }
        self.hits += 1;
        if self.strain >= footing.fall || self.hits >= HITS {
            *self = Balance::default();
            Reaction::Fall(DOWN)
        } else if self.strain >= footing.stagger {
            Reaction::Stagger(0.3 + 0.1 * self.strain)
        } else {
            Reaction::Flinch
        }
    }
}

/// A person hit by a car at `speed`: damage, push and seconds on the ground. Nothing at walking pace.
pub fn run_over(speed: f32) -> Option<(f32, f32, f32)> {
    (speed >= 2.5).then(|| ((4.9 * speed).min(115.0), (1.6 * speed).max(12.0), (1.2 + 0.2 * speed).clamp(1.8, 4.5)))
}

/// What a crash does to the people in the car.
pub fn crash(speed: f32) -> f32 {
    ((speed - 7.0) * 2.2).clamp(0.0, 40.0)
}

/// Rolling out of a moving car: damage and seconds on the ground. Nothing under 15 km/h, a scrape at 40 km/h (8 health), 45 at
/// 90 km/h, and 100 at most. The only place the dive's damage is set: the combat system takes it from here.
pub fn bail_out(speed: f32) -> Option<(f32, f32)> {
    const FAST: f32 = 15.0 / 3.6;
    const SCRAPE: f32 = 40.0 / 3.6;
    const SERIOUS: f32 = 90.0 / 3.6;
    let v = speed.abs();
    let harm = if v < FAST {
        0.0
    } else if v < SCRAPE {
        8.0 * (v - FAST) / (SCRAPE - FAST)
    } else {
        (8.0 + (v - SCRAPE) * 37.0 / (SERIOUS - SCRAPE)).min(100.0)
    };
    (speed > FAST).then(|| (harm, (0.6 + 0.04 * speed).min(1.8)))
}

/// Landing after a drop, by the speed at the ground.
pub fn landing(speed: f32, gravity: f32) -> f32 {
    ((speed * speed / (2.0 * gravity) - 3.5) * 12.0).max(0.0)
}

/// Health comes back to half after a while without being hurt.
pub fn mend(now: f32, full: f32, since_hurt: f32, dt: f32) -> f32 {
    const WAIT: f32 = 6.0;
    const RATE: f32 = 4.0;
    if now <= 0.0 || now >= full * 0.5 || since_hurt < WAIT { now } else { (now + RATE * dt).min(full * 0.5) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armour_takes_its_share_until_it_is_gone() {
        for (health, armour, amount, helps, left) in [
            (100.0, 40.0, 20.0, true, (93.0, 27.0)),
            (100.0, 6.5, 20.0, true, (86.5, 0.0)),
            (100.0, 40.0, 20.0, false, (80.0, 40.0)),
            (10.0, 0.0, 38.0, true, (0.0, 0.0)),
            (50.0, 10.0, -5.0, true, (50.0, 10.0)),
        ] {
            let (h, a) = take(health, armour, amount, helps);
            assert!((h - left.0).abs() < 1e-3 && (a - left.1).abs() < 1e-3, "{health} {armour} {amount}: {h} {a}");
        }
    }

    #[test]
    fn cars_and_drops_hurt_by_speed() {
        assert!(run_over(2.0).is_none());
        assert_eq!(run_over(10.0).unwrap().0, 49.0);
        assert!(run_over(21.0).unwrap().0 > FULL && run_over(60.0).unwrap().0 == 115.0);
        assert_eq!((crash(7.0), crash(100.0)), (0.0, 40.0));
        assert!(bail_out(3.0).is_none() && bail_out(30.0).unwrap().0 < 100.0);
        let harm = |kmh: f32| bail_out(kmh / 3.6).map_or(0.0, |b| b.0);
        assert_eq!(harm(14.0), 0.0);
        assert!((harm(40.0) - 8.0).abs() < 0.01, "a scrape at 40: {}", harm(40.0));
        assert!((harm(90.0) - 45.0).abs() < 0.5, "serious at 90: {}", harm(90.0));
        assert_eq!(harm(400.0), 100.0);
        assert!(harm(20.0) < harm(30.0) && harm(30.0) < harm(60.0));
        // A drop of one floor is free, four floors kill.
        let speed = |drop: f32| (2.0 * 15.0 * drop).sqrt();
        assert_eq!(landing(speed(3.4), 15.0), 0.0);
        assert!(landing(speed(12.5), 15.0) > FULL);
    }

    #[test]
    fn shots_knock_down_sooner_when_they_come_fast() {
        let mut quick = Balance::default();
        assert!(matches!(quick.push(3.8, SHOT, 10.0), Reaction::Stagger(_)));
        quick.push(3.8, SHOT, 10.2);
        assert!(matches!(quick.push(3.8 * Part::Leg.balance(), SHOT, 10.4), Reaction::Fall(_)));
        let mut slow = Balance::default();
        for i in 0..10 {
            assert!(!matches!(slow.push(3.8, SHOT, 10.0 + 4.0 * f64::from(i)), Reaction::Fall(_)));
        }
    }

    #[test]
    fn health_comes_back_to_half_only() {
        assert_eq!(mend(20.0, 100.0, 3.0, 1.0), 20.0);
        assert_eq!(mend(20.0, 100.0, 7.0, 1.0), 24.0);
        assert_eq!(mend(49.0, 100.0, 7.0, 1.0), 50.0);
        assert_eq!(mend(80.0, 100.0, 99.0, 1.0), 80.0);
        assert_eq!(mend(0.0, 100.0, 99.0, 1.0), 0.0, "the dead do not mend");
    }
}
