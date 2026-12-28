//! The driving yard: its cones, and the three things to do there.

use super::*;
use crate::yard::{self, Car, News};

/// As for the time trials: shops, garages and passengers come first.
const START: u8 = 14;
const LINE: u8 = 4;
/// Its cones are there from here on, and they stand again once nobody is near.
const SEEN: f32 = 170.0;
/// Narrower than any car, and longer than any that turns in here.
const BIKE: f32 = 0.6;
const TRUCK: f32 = 3.2;

pub(crate) fn yard(
    (mut now, mut book, mut scene): (ResMut<Now>, ResMut<Book>, ResMut<Scene>),
    goal: Option<Res<Goal>>,
    mut mine: Mine,
    mut tell: Tell,
) {
    let near = mine.at().is_some_and(|at| at.distance(yard::AT) < SEEN);
    if !near {
        if !now.cones.0.is_empty() {
            (now.cones, now.go) = (Cones::default(), None);
            scene.cones.clear();
        }
        return;
    }
    let mut new = now.cones.0.is_empty();
    if new {
        now.cones = Cones::standing();
    }
    let dt = mine.clock.dt;
    let car = mine.drives().filter(|d| d.3.is_none()).map(|(_, b, ..)| {
        let ahead = Vec2::new(b.yaw.sin(), b.yaw.cos());
        Car::new(b.at, b.yaw, b.half, crate::flat(b.velocity).dot(ahead))
    });
    let hit = car.map_or(0, |car| now.cones.knocked(&car));
    if hit > 0 {
        new = true;
        let at = mine.at();
        tell.sound.write(PlaySound { name: "step_wood".into(), at, volume: 0.9, pitch: 0.8 });
    }

    let busy = now.run.is_some() || goal.is_some_and(|g| !g.text.is_empty());
    let sound = |name: &str, pitch: f32| PlaySound { name: name.into(), at: None, volume: 0.7, pitch };
    if let Some(mut go) = now.go {
        let news = match &car {
            None => Some(News::Failed("YOU GOT OUT")),
            Some(_) if busy => Some(News::Failed("THERE IS WORK TO DO")),
            Some(car) => go.step(car, hit, dt),
        };
        now.go = Some(go);
        match news {
            None => {}
            Some(News::Good(_)) => _ = tell.sound.write(sound("chime", 1.2)),
            Some(News::Failed(why)) => {
                now.go = None;
                tell.note(format!("{} · {why}", yard::NAMES[go.which]), true);
                tell.sound.write(sound("lost", 1.0));
            }
            Some(News::Done(score, good)) => {
                now.go = None;
                let (best, pays) = book.yard(go.which, score, good, mine.clock.day);
                let told = yard::told(go.which, score);
                let word = match (good, best) {
                    (false, _) => format!("{told} · {:.0} SECONDS WIN", yard::SLOW),
                    (_, true) => format!("{told} · YOUR BEST"),
                    _ => format!("DONE · {told}"),
                };
                tell.note(format!("{} · {word}", yard::NAMES[go.which]), true);
                tell.pay(pays, "Driving yard");
                tell.sound.write(sound(if good { "won" } else { "lost" }, 1.0));
            }
        }
        if let Some(go) = now.go {
            mine.prompt.offer(LINE, go.text());
        }
    } else if let Some(car) = car.filter(|c| !busy && c.half.x > BIKE && c.half.y < TRUCK)
        && let Some(which) = yard::STARTS.iter().position(|s| s.distance(car.at) < yard::REACH)
    {
        let best = if book.yard[which] > 0.0 { format!(" · BEST {}", yard::told(which, book.yard[which])) } else { String::new() };
        if car.ahead.y > -0.9 {
            mine.prompt.offer(LINE, format!("{} · TURN TO FACE THE CONES", yard::NAMES[which]));
        } else if mine.takes(START, format!("E  {}{best}", yard::NAMES[which])) {
            // Whatever was knocked over is put up again.
            (now.cones, new) = (Cones::standing(), true);
            now.go = Some(Go::new(which, &car));
            tell.sound.write(sound("accept", 1.0));
        }
    }
    if new {
        scene.cones = now.cones.0.iter().map(|(at, fell)| (yard::place(*at), *fell)).collect();
    }
}
