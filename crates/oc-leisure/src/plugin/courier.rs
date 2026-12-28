//! The courier's desk. No game with the player's keys: they carry the parcel to a car, drive, and carry it into the shop.

use super::*;
use crate::{
    courier::{self, REACH, choose},
    places::{COURIER, COURIER_DESK},
    wants::{Arms, Doors, Errand, Parcel},
};

/// How near one must be to the desk.
const DESK: f32 = 1.7;
const BLIP: &str = "leisure/parcel";

pub(super) fn run(
    mut l: ResMut<Leisure>,
    (pressed, menu, wanted, clock): (Res<Pressed>, Res<Menu>, Res<Wanted>, Res<Clock>),
    (mut prompt, mut blips, mut errand): (ResMut<Prompt>, ResMut<Blips>, ResMut<Errand>),
    (doors, arms): (Res<Doors>, Res<Arms>),
    player: Query<Hero, With<Player>>,
    town: Res<Town>,
    (mut parcel, mut mark, mut out): (MessageWriter<Parcel>, MessageWriter<MarkMap>, Out),
) {
    let told = |run: &courier::Run| {
        let text = if run.late() { "PARCEL IS LATE".into() } else { format!("PARCEL {}", run.clock()) };
        Errand(Some((text, (run.left / run.time).clamp(0.0, 1.0), run.left > run.time * 0.25)))
    };
    if let Some(run) = &mut l.run {
        run.left -= clock.dt;
    }
    let now = l.run.as_ref().map_or(Errand(None), told);
    // The bar moves once a second.
    if now.0.as_ref().map(|n| &n.0) != errand.0.as_ref().map(|n| &n.0) {
        *errand = now;
    }
    match &l.run {
        Some(run) if !blips.0.contains_key(BLIP) => {
            let at = over(run.to.at, ground(&town, run.to.at));
            blips.0.insert(BLIP.into(), Blip { at, icon: BlipIcon::Shop, far: true });
        }
        None if blips.0.contains_key(BLIP) => _ = blips.0.remove(BLIP),
        _ => {}
    }

    let Ok((_, body, act, seated, dead)) = player.single() else { return };
    let busy = l.session.is_some() || l.desk.is_some() || l.app.is_some();
    if busy || dead || caught(act) || seated.is_some() || pressed.focus != Focus::Game || !menu.owner.is_empty() {
        return;
    }
    let feet = flat(body.at);
    let use_it = l.shown && pressed.now(Action::Interact);
    if let Some(run) = l.run.as_ref().filter(|r| r.to.at.distance(feet) < REACH) {
        let (pays, late) = (run.pays(), run.late());
        if arms.0 != Some(true) {
            l.ask(&mut prompt, RANK, "The parcel is not in your arms");
            return;
        }
        l.ask(&mut prompt, RANK, "{interact}  HAND OVER THE PARCEL");
        if use_it {
            parcel.write(Parcel::Handed);
            l.run = None;
            out.pay(pays, "A parcel");
            out.tell("won", 0.5, 1.0);
            let n = l.book.best("courier").unwrap_or(0) + 1;
            l.book.note("courier", n, false);
            out.note(if late { "Late, but it is here".to_owned() } else { "In time. Thank you!".to_owned() });
        }
        return;
    }
    if COURIER_DESK.distance(feet) > DESK {
        return;
    }
    if !l.posts[COURIER].works_now() {
        l.ask(&mut prompt, RANK, "Nobody is here");
    } else if arms.0 == Some(true) {
        l.ask(&mut prompt, RANK, "{interact}  GIVE THE PARCEL BACK");
        if use_it {
            parcel.write(Parcel::Handed);
            l.run = None;
        }
    } else if arms.0.is_some() {
        l.ask(&mut prompt, RANK, "Your arms are full");
    } else if wanted.stars > 0 {
        l.ask(&mut prompt, RANK, "Not with the police after you");
    } else {
        let l = &mut *l;
        // Another one while the first still lies in a car: that one is written off.
        let done = l.book.best("courier").map_or(String::new(), |n| format!(" · {n} delivered"));
        l.ask(&mut prompt, RANK, format!("{{interact}}  TAKE A PARCEL · ${}{done}", courier::PAY));
        if !use_it {
            return;
        }
        let Some(to) = choose(&doors.0, COURIER_DESK, &l.sent, &mut l.chance).cloned() else {
            out.note("No shop takes a parcel at this hour");
            return;
        };
        parcel.write(Parcel::New);
        mark.write(MarkMap(to.at));
        l.sent.clone_from(&to.name);
        let run = courier::Run::new(to, COURIER_DESK);
        out.note(format!("To {}, within {}. A car's boot takes it", run.to.name, run.clock()));
        out.tell("accept", 0.6, 1.0);
        blips.0.remove(BLIP);
        l.run = Some(run);
    }
}
