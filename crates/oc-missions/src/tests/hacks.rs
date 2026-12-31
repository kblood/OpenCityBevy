//! The hacking missions: the three jobs of Ivor Quayle, their hack goals, and the act names a hack goal may use.

use super::*;
use crate::{mission::HACK_ACTS, places::Places};

const JOBS: [&str; 3] = ["quayles-first-job", "quiet-alarm", "the-decoy"];

fn hacks() -> BTreeMap<String, Mission> {
    Mission::read_hacks(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions")).expect("the hacking jobs")
}

/// With the hacking off, none of its jobs is read, so no one gives or offers them: nothing is left to be finished.
#[test]
fn without_the_hacking_no_job_is_read() {
    let all = missions();
    for id in JOBS {
        assert!(!all.contains_key(id), "{id} is not read while the hacking is off");
    }
    assert!(all.values().all(|m| !m.is_hack()));
    assert_eq!(hacks().values().filter(|m| m.is_hack()).count(), JOBS.len());
}

#[test]
fn the_three_jobs_come_in_order_and_hack_the_bank() {
    let all = hacks();
    for id in JOBS {
        assert!(all.contains_key(id), "{id} is read");
        assert!(!all[id].again && all[id].side.is_none(), "{id} is a story job, not a side job");
    }
    assert!(all["quiet-alarm"].after.contains(&"quayles-first-job".to_string()));
    assert!(all["the-decoy"].after.contains(&"quiet-alarm".to_string()));
    let hacks: Vec<(u32, String)> = JOBS
        .iter()
        .flat_map(|id| all[*id].goals.iter())
        .filter_map(|g| match &g.what {
            What::Hack { target, act, .. } => Some((*target, act.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(hacks, [(20, "loop".to_string()), (22, "alarm off".to_string()), (22, "divert".to_string())]);
}

#[test]
fn a_hack_goal_waits_for_its_act_and_then_goes_on() {
    let mission = hacks().remove("quayles-first-job").unwrap();
    let goal = mission.goals.iter().position(|g| matches!(g.what, What::Hack { .. })).unwrap();
    let mut world = World::new(&mission, (0, false, 0));
    world.play_to(goal);
    assert_eq!(world.run.goal, goal, "the hack goal is the one that is now");
    for _ in 0..40 {
        world.step();
    }
    assert_eq!((world.run.goal, world.run.state.clone()), (goal, State::Playing), "nothing hacked, so it waits");
    world.s.hacked.push((20, "wipe"));
    world.step();
    assert_eq!(world.run.goal, goal, "another act on the same target does not count");
    world.s.hacked.push((20, "loop"));
    world.step();
    assert!(world.run.goal > goal, "the loop on the bank's camera is the goal");
}

/// The app writes a hack as a message for one frame only, at frames of a few hundredths of a second: the goal still goes on.
#[test]
fn a_hack_that_goes_in_for_one_frame_still_counts() {
    let mission = hacks().remove("quayles-first-job").unwrap();
    let goal = mission.goals.iter().position(|g| matches!(g.what, What::Hack { .. })).unwrap();
    let mut world = World::new(&mission, (0, false, 0));
    world.play_to(goal);
    world.s.dt = 0.02;
    world.s.hacked.push((20, "loop"));
    world.step();
    world.s.hacked.clear();
    for _ in 0..20 {
        world.step();
    }
    assert!(world.run.goal > goal, "one frame of the loop is enough once it is seen");
}

#[test]
fn a_hack_names_only_an_act_of_the_app() {
    let places = Places::read(&assets()).expect("places.json");
    let job = |act: &str| {
        format!(
            r#"{{"id":"x","name":"X","giver":"A","giver_seed":1,"about":"","pays":1,"start":"shop-volt-1-door",
            "goals":[{{"goal":"hack","target":20,"act":"{act}","at":"shop-bank-1-counter","text":"Hack."}}]}}"#
        )
    };
    assert!(Mission::parse_with(&job("loop"), &places, None).is_ok());
    let err = Mission::parse_with(&job("no such act"), &places, None).unwrap_err();
    assert!(err.contains("no hack is called no such act"), "{err}");
}

#[test]
fn the_act_names_are_the_ones_the_app_writes() {
    // The plain rules do not see the contract crate, so the names are kept equal here, where the game is on.
    #[cfg(feature = "game")]
    assert_eq!(HACK_ACTS, oc_contract::HACK_ACTS);
    assert_eq!(HACK_ACTS.len(), 15);
}
