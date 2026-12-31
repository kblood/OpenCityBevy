//! Whether people do what they do step by step. Nobody the player can see may be in another place from one frame to the next, or be
//! there or gone at once: they walk, climb, get in and get out. What breaks that is told, a line for each kind of break.

use super::*;
use std::collections::HashSet;

/// So far away nobody makes out a person any more.
const SEEN: f32 = 70.0;
/// Faster than this nobody moves by themselves, falling and thrown ones aside.
const FAST: f32 = 13.0;
/// What a frame may add to that.
const SLACK: f32 = 0.35;

#[derive(Clone, Copy)]
pub(super) struct Was {
    at: Vec3,
    act: Act,
    seated: bool,
    dead: bool,
    role: Role,
    seen: bool,
    owner: &'static str,
}

type Watched = (Entity, &'static Person, &'static Body, &'static Act, Has<Seated>, Has<Dead>, &'static Owner);

/// From a place on their feet into a seat, or out of it, the figures climb by themselves when it is no farther than this.
const CLIMBS: f32 = 4.0;

/// How somebody got from one place to the other, if not by moving.
fn hop(was: &Was, at: Vec3, seated: bool, speed: f32, dt: f32) -> Option<f32> {
    let far = at.distance(was.at);
    let climbs = was.seated != seated && far < CLIMBS;
    (!(was.seated && seated || climbs) && far > SLACK + speed.max(FAST) * dt).then_some(far)
}

/// Runs after everybody has moved.
pub(super) fn watch(
    clock: Res<Clock>,
    view: Option<Res<View>>,
    solids: Option<Res<Town>>,
    people: Query<Watched, Without<Player>>,
    mut known: Local<HashMap<Entity, Was>>,
    mut told: Local<HashSet<String>>,
    mut last: Local<Vec3>,
) {
    let (Some(view), Some(town)) = (view, solids) else { return };
    // The picture itself went somewhere else: a play sets the player down, or a door leads inside.
    let cut = last.distance(view.eye) > 4.0;
    *last = view.eye;
    if clock.dt <= 0.0 {
        return;
    }
    let sees = |at: Vec3| {
        let to = at + Vec3::Y - view.eye;
        let far = to.length();
        far < SEEN && (far < 1.0 || to.dot(view.forward) > far * 0.6) && town.solids.is_clear(view.eye, at + Vec3::Y * 1.4, |_| false)
    };
    let mut now: HashMap<Entity, Was> = HashMap::with_capacity(known.len());
    let mut tell = |what: String, line: String| {
        if told.insert(what) {
            println!("play: HOP {:.1} {line}", clock.seconds);
        }
    };
    for (who, person, body, act, seated, dead, owner) in &people {
        if body.at.distance_squared(view.eye) > SEEN * SEEN * 1.7 {
            continue;
        }
        let here = Was { at: body.at, act: *act, seated, dead, role: person.role, seen: sees(body.at), owner: owner.0 };
        now.insert(who, here);
        let name = format!("{:?} of {}", person.role, owner.0);
        match known.get(&who) {
            _ if cut => {}
            Some(was) if was.seen || here.seen => {
                if let Some(far) = hop(was, body.at, seated, body.velocity.length(), clock.dt) {
                    let how = format!(
                        "{:?}{} to {act:?}{}",
                        was.act,
                        if was.seated { " seated" } else { "" },
                        if seated { " seated" } else { "" }
                    );
                    tell(format!("{name} {how}"), format!("{name}: {far:.1} m at once at {:.1}, {how}", body.at));
                }
            }
            None if here.seen && !seated => tell(format!("{name} came"), format!("{name}: there at once at {:.1}, {act:?}", body.at)),
            _ => {}
        }
    }
    if !cut {
        for (who, was) in known.iter().filter(|(who, was)| was.seen && !was.seated && !now.contains_key(*who)) {
            // Somebody who is only farther away now is still there.
            if !people.contains(*who) && sees(was.at) {
                let state = if was.dead { "dead" } else { "alive" };
                tell(
                    format!("{:?} went {state}", was.role),
                    format!("{:?} of {}: gone at once at {:.1}, {:?}, {state}", was.role, was.owner, was.at, was.act),
                );
            }
        }
    }
    *known = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_no_hop_and_out_of_the_seat_at_once_is_one() {
        let was = |seated| Was { at: Vec3::ZERO, act: Act::Sit, seated, dead: false, role: Role::Officer, seen: true, owner: "" };
        let dt = 1.0 / 60.0;
        assert!(hop(&was(false), Vec3::X * 0.12, false, 7.0, dt).is_none(), "running");
        assert!(hop(&was(true), Vec3::X * 0.9, true, 50.0, dt).is_none(), "in a car");
        assert!(hop(&was(true), Vec3::X * 5.0, false, 0.0, dt).is_some());
        assert!(hop(&was(true), Vec3::X * 0.9, false, 0.0, dt).is_none(), "the figure climbs");
        assert!(hop(&was(false), Vec3::X * 5.0, true, 0.0, dt).is_some());
        assert!(hop(&was(false), Vec3::Y * -0.5, false, 40.0, dt).is_none(), "falling fast");
    }
}
