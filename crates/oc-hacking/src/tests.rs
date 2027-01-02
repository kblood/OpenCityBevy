use crate::{
    cameras::{Camera, NOTICE, Notice, next_in},
    cars::{BRAKE, driver_out, speed_after},
    gear::{Device, Kit, PLANT_PRICE, PLANT_REACH, Refusal, Short, Tool},
    puzzle::{self, Arrow, Puzzle, Reply},
    session::{Breach, Outcome, Session, Told, breach, told},
    target::{Act, Axis, Kind, LEVELS, Target},
    trace::{self, FULL, Trace},
    world::{self, What, World},
};

fn tg(id: u32, kind: Kind, level: u8, place: Option<u32>) -> Target {
    Target::new(id, kind, level, place, [0.0, 0.0])
}

/// Plays a run to the end, pressing the right arrows, and returns the outcome.
pub(crate) fn solve(s: &mut Session) -> Option<Outcome> {
    let mut out = None;
    for _ in 0..100 {
        if let Some(o) = s.tick(0.1) {
            return Some(o);
        }
        let Some(p) = s.puzzle().cloned() else { continue };
        if let Some(next) = p.next() {
            out = s.press(next);
            if out.is_some() {
                return out;
            }
        }
    }
    out
}

/// Through the connection, to the puzzle.
fn into_puzzle(s: &mut Session) {
    while s.puzzle().is_none() {
        assert!(s.tick(0.25).is_none());
    }
}

// ---- targets --------------------------------------------------------------------------------------------------------------

#[test]
fn a_target_takes_only_its_own_acts() {
    let door = tg(1, Kind::Door, 1, Some(1));
    assert!(door.takes(Act::Unlock) && door.takes(Act::Lock));
    assert!(!door.takes(Act::AlarmOff));
    assert!(tg(2, Kind::Camera, 1, None).takes(Act::Loop));
    assert!(!tg(2, Kind::Camera, 1, None).takes(Act::Unlock));
    for kind in [Kind::Signal, Kind::Cash, Kind::CarStop, Kind::Alarm] {
        assert!(!kind.acts().is_empty(), "{kind:?} takes something");
    }
}

#[test]
fn levels_are_kept_in_range_and_harder_ones_wait_longer() {
    assert_eq!(tg(1, Kind::Door, 0, None).level, 1);
    assert_eq!(tg(1, Kind::Door, 9, None).level, LEVELS);
    let l1 = tg(1, Kind::Door, 1, None).cooldown();
    let l4 = tg(1, Kind::Door, 4, None).cooldown();
    assert!(l4 > l1);
    assert!(tg(2, Kind::Cash, 2, None).cooldown() > l4, "a cash machine refills slowest");
}

#[test]
fn cameras_and_lights_need_no_software_and_the_rest_need_their_own() {
    assert_eq!(Kind::Camera.software(), None);
    assert_eq!(Kind::Lights.software(), None);
    assert_eq!(Kind::Door.software(), Some(crate::target::Software::Doors));
    assert_eq!(Kind::CarEngine.software(), Some(crate::target::Software::Cars));
    assert_eq!(Kind::Signal.software(), Some(crate::target::Software::City));
}

// ---- gear -----------------------------------------------------------------------------------------------------------------

#[test]
fn the_phone_reaches_level_one_at_eight_metres_and_nothing_more() {
    let kit = Kit::new();
    assert_eq!(kit.level(), 1);
    assert!(kit.reaches(&tg(1, Kind::Lights, 1, None), 8.0).is_ok());
    assert_eq!(kit.reaches(&tg(1, Kind::Lights, 1, None), 8.5), Err(Refusal::TooFar));
    assert_eq!(kit.reaches(&tg(1, Kind::Lights, 2, None), 1.0), Err(Refusal::TooHard));
}

#[test]
fn software_is_needed_for_its_kinds() {
    let mut kit = Kit::new();
    assert_eq!(kit.reaches(&tg(1, Kind::Door, 1, None), 1.0), Err(Refusal::NoSoftware(crate::target::Software::Doors)));
    assert_eq!(kit.buy_tool(Tool::Doors, 1_000), Ok(600));
    assert!(kit.reaches(&tg(1, Kind::Door, 1, None), 1.0).is_ok());
    assert_eq!(kit.buy_tool(Tool::Doors, 1_000), Err(Short::Owned));
}

#[test]
fn a_rig_needs_a_handset_first_and_reaches_sixty_metres_at_every_level() {
    let mut kit = Kit::new();
    assert_eq!(kit.buy_device(Device::Rig, 9_999), Err(Short::Order));
    assert_eq!(kit.buy_device(Device::Phone, 9_999), Err(Short::Owned));
    assert_eq!(kit.buy_device(Device::Handset, 100), Err(Short::Money));
    assert_eq!(kit.buy_device(Device::Handset, 450), Ok(450));
    assert_eq!(kit.level(), 2);
    assert_eq!(kit.buy_device(Device::Handset, 450), Err(Short::Owned));
    assert_eq!(kit.buy_device(Device::Rig, 2_399), Err(Short::Money));
    assert_eq!(kit.buy_device(Device::Rig, 2_400), Ok(2_400));
    kit.buy_tool(Tool::Cars, 700).unwrap();
    assert!(kit.reaches(&tg(1, Kind::CarStop, 4, None), 60.0).is_ok());
    assert_eq!(kit.reaches(&tg(1, Kind::CarStop, 4, None), 60.5), Err(Refusal::TooFar));
}

#[test]
fn a_plant_gives_reach_to_its_place_but_not_a_level() {
    let mut kit = Kit::new();
    kit.buy_tool(Tool::Doors, 600).unwrap();
    let door = tg(1, Kind::Door, 1, Some(7));
    assert_eq!(kit.reaches(&door, 200.0), Err(Refusal::TooFar));
    assert_eq!(kit.buy_plant(7, PLANT_PRICE - 1), Err(Short::Money));
    assert_eq!(kit.buy_plant(7, PLANT_PRICE), Ok(PLANT_PRICE));
    assert_eq!(kit.buy_plant(7, PLANT_PRICE), Err(Short::Owned));
    assert!(kit.reaches(&door, PLANT_REACH).is_ok(), "a plant reaches its place from far away");
    assert_eq!(kit.reaches(&door, PLANT_REACH + 1.0), Err(Refusal::TooFar));
    // A plant is no handset: a level-2 target at this place is still out of reach with the phone.
    assert_eq!(kit.reaches(&tg(2, Kind::Door, 2, Some(7)), 1.0), Err(Refusal::TooHard));
    // Another place's door is not reached by this plant.
    assert_eq!(kit.reaches(&tg(3, Kind::Door, 1, Some(9)), 200.0), Err(Refusal::TooFar));
}

#[test]
fn device_reaches_grow_with_the_gear() {
    assert!(Device::Phone.reach() < Device::Handset.reach() && Device::Handset.reach() < Device::Rig.reach());
    assert!(Device::Phone < Device::Rig);
}

// ---- puzzle ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_run_is_three_to_six_arrows_and_each_arrow_has_the_key_time() {
    for level in 1..=LEVELS {
        let p = Puzzle::new(level, 42);
        assert_eq!(p.steps().len(), puzzle::length(level));
        assert!((3..=6).contains(&p.steps().len()));
        assert_eq!(p.limit(), puzzle::KEY, "the same time for every arrow, whatever the level");
    }
    assert!(puzzle::length(4) > puzzle::length(1), "harder means more arrows");
}

#[test]
fn the_time_is_for_one_arrow_and_starts_again_with_each_one() {
    let mut p = Puzzle::new(2, 5).with_limit(1.5);
    assert!(!p.tick(1.0));
    let want = p.next().unwrap();
    assert_eq!(p.press(want), Reply::Step);
    assert_eq!(p.left(), 1.5, "the next arrow has its own time");
    assert!(!p.tick(1.4), "in time");
    assert!(p.tick(0.2), "the next one ran out");
}

#[test]
fn a_late_arrow_is_a_slip_and_the_same_arrow_stays_up_with_a_new_time() {
    let mut p = Puzzle::new(1, 3).with_limit(1.0);
    let want = p.next().unwrap();
    assert!(p.tick(1.0));
    assert_eq!(p.late(), Reply::Miss);
    assert_eq!((p.misses, p.next(), p.left()), (1, Some(want), 1.0));
}

#[test]
fn no_time_limit_never_runs_out() {
    let mut p = Puzzle::new(3, 2).with_limit(f32::INFINITY);
    assert!(!p.tick(10_000.0));
    assert!(p.left().is_infinite());
}

#[test]
fn no_arrow_comes_twice_in_a_row() {
    for seed in 0..200u64 {
        let p = Puzzle::new(4, seed);
        assert!(p.steps().windows(2).all(|w| w[0] != w[1]), "seed {seed}");
    }
}

#[test]
fn the_same_seed_gives_the_same_run_and_another_seed_another() {
    assert_eq!(Puzzle::new(3, 7), Puzzle::new(3, 7));
    let differ = (0..20u64).any(|s| Puzzle::new(3, s).steps() != Puzzle::new(3, s + 1).steps());
    assert!(differ);
}

#[test]
fn a_right_arrow_steps_and_the_last_finishes() {
    let mut p = Puzzle::new(1, 3);
    let steps = p.steps().to_vec();
    for (i, arrow) in steps.iter().enumerate() {
        let r = p.press(*arrow);
        assert_eq!(r, if i + 1 == steps.len() { Reply::Done } else { Reply::Step });
    }
    assert!(p.done());
    assert_eq!(p.next(), None);
}

#[test]
fn a_wrong_arrow_is_a_miss_and_keeps_the_step() {
    let mut p = Puzzle::new(1, 3);
    let want = p.next().unwrap();
    let wrong = Arrow::ALL.into_iter().find(|a| *a != want).unwrap();
    assert_eq!(p.press(wrong), Reply::Miss);
    assert_eq!(p.misses, 1);
    assert_eq!(p.next(), Some(want), "the same step is still up");
}

#[test]
fn the_run_is_over_only_when_every_arrow_is_pressed() {
    let mut q = Puzzle::new(4, 1);
    for a in q.steps().to_vec() {
        q.press(a);
    }
    assert!(!q.tick(100.0), "a finished run does not run out");
}

// ---- trace ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_trace_rises_while_connected_and_harder_rises_faster() {
    let mut t = Trace::default();
    t.connected(1, 1.0);
    let easy = t.value;
    let mut u = Trace::default();
    u.connected(4, 1.0);
    assert!(u.value > easy);
    assert!((easy - trace::rise_per_second(1)).abs() < 1e-4);
}

#[test]
fn a_mistake_jumps_and_the_top_traces() {
    let mut t = Trace::default();
    t.miss(1);
    assert_eq!(t.value, trace::jump(1));
    let mut u = Trace::default();
    u.miss(4);
    assert!(u.value > t.value);
    for _ in 0..50 {
        t.miss(4);
    }
    assert!(t.traced());
    assert_eq!(t.value, FULL, "the meter stops at the top");
    assert_eq!(t.share(), 1.0);
}

#[test]
fn the_trace_falls_back_when_quiet() {
    let mut t = Trace { value: 50.0 };
    t.quiet(5.0);
    assert!(t.value < 50.0);
    t.quiet(1_000.0);
    assert_eq!(t.value, 0.0, "never below nothing");
}

// ---- sessions -------------------------------------------------------------------------------------------------------------

#[test]
fn a_target_that_does_not_take_the_act_gives_no_session() {
    assert!(Session::new(tg(1, Kind::Door, 1, None), Act::AlarmOff, 1).is_none());
}

#[test]
fn nothing_is_traced_while_connecting() {
    let mut s = Session::new(tg(1, Kind::Door, 4, Some(1)), Act::Unlock, 1).unwrap();
    assert!(s.tick(0.5).is_none());
    assert_eq!(s.trace.value, 0.0);
    assert!(s.puzzle().is_none());
}

#[test]
fn going_in_through_a_door_writes_no_crime_of_the_phone() {
    let mut s = Session::new(tg(1, Kind::Door, 1, Some(1)), Act::Unlock, 5).unwrap();
    assert_eq!(solve(&mut s), Some(Outcome::In));
    let r = s.report().unwrap();
    assert_eq!(r.outcome, Outcome::In);
    assert_eq!(r.breach, Breach::None, "nobody sees what a phone does");
    assert!(s.press(Arrow::Up).is_none(), "an outcome is given only once");
}

#[test]
fn a_clean_alarm_off_writes_no_crime_and_no_siren() {
    let mut s = Session::new(tg(1, Kind::Alarm, 1, Some(1)), Act::AlarmOff, 5).unwrap();
    assert_eq!(solve(&mut s), Some(Outcome::In));
    let r = s.report().unwrap();
    assert_eq!(r.breach, Breach::None, "a clean hack is no crime");
    assert!(!r.told.contains(&Told::Police), "so the police get no siren");
}

#[test]
fn a_traced_alarm_off_writes_the_crime_and_the_siren() {
    let mut s = Session::new(tg(1, Kind::Alarm, 4, Some(1)), Act::AlarmOff, 3).unwrap();
    into_puzzle(&mut s);
    let mut outcome = None;
    while outcome.is_none() {
        let want = s.puzzle().unwrap().next().unwrap();
        let wrong = Arrow::ALL.into_iter().find(|a| *a != want).unwrap();
        outcome = s.press(wrong);
    }
    assert_eq!(outcome, Some(Outcome::Traced));
    let r = s.report().unwrap();
    assert_eq!(r.breach, Breach::Burglary, "a traced hack is still the crime");
    assert!(r.told.contains(&Told::Police), "and the siren");
    assert!(r.told.contains(&Told::Guard), "the keeper and a guard of the place go to look");
}

#[test]
fn divert_sends_the_siren_to_the_box_and_writes_no_crime() {
    let mut s = Session::new(tg(1, Kind::Alarm, 1, Some(1)), Act::Divert, 5).unwrap();
    assert_eq!(solve(&mut s), Some(Outcome::In));
    let r = s.report().unwrap();
    assert_eq!(r.breach, Breach::None, "a diverted alarm is no crime");
    assert!(r.told.contains(&Told::Police), "the siren goes to the box");
}

#[test]
fn looking_at_a_camera_costs_nothing_and_breaks_no_law() {
    let mut s = Session::new(tg(2, Kind::Camera, 1, Some(1)), Act::Watch, 9).unwrap();
    assert_eq!(solve(&mut s), Some(Outcome::In));
    let r = s.report().unwrap();
    assert_eq!(r.breach, Breach::None);
    assert!(r.told.is_empty(), "nobody comes for looking");
}

#[test]
fn a_mistake_can_trace_and_then_there_is_no_breach_because_nothing_went_in() {
    let mut s = Session::new(tg(1, Kind::Alarm, 4, Some(1)), Act::AlarmOff, 3).unwrap();
    into_puzzle(&mut s);
    let mut outcome = None;
    while outcome.is_none() {
        let want = s.puzzle().unwrap().next().unwrap();
        let wrong = Arrow::ALL.into_iter().find(|a| *a != want).unwrap();
        outcome = s.press(wrong);
    }
    assert_eq!(outcome, Some(Outcome::Traced));
    let r = s.report().unwrap();
    assert_eq!(r.breach, Breach::Burglary, "a traced hack is still the crime");
    assert_eq!(r.told, vec![Told::Guard, Told::Police], "the keeper and a guard go to look, and the police come");
}

#[test]
fn leaving_or_running_out_of_time_goes_out_with_nothing_done() {
    let mut s = Session::new(tg(1, Kind::Door, 2, Some(1)), Act::Unlock, 2).unwrap();
    into_puzzle(&mut s);
    assert_eq!(s.leave(), Some(Outcome::Out));
    assert_eq!(s.report().unwrap().breach, Breach::None);

    // Late is a slip: the connection goes on, with the same arrow up and the trace rising.
    let mut t = Session::new(tg(1, Kind::Door, 1, Some(1)), Act::Unlock, 2).unwrap();
    into_puzzle(&mut t);
    let mut out = None;
    for _ in 0..(4.0 / 0.05) as usize {
        out = t.tick(0.05);
        if out.is_some() {
            break;
        }
    }
    assert_ne!(out, Some(Outcome::Out), "running late is not a way out");
    assert!(t.puzzle().is_some_and(|p| p.misses >= 1), "a late arrow is counted");
    assert!(t.trace.value > 0.0, "a late arrow raises the trace");
}

#[test]
fn a_session_takes_the_key_time_from_the_settings_for_the_arrows_that_come() {
    let mut s = Session::new(tg(1, Kind::Door, 2, Some(1)), Act::Unlock, 4).unwrap();
    s.set_key_time(f32::INFINITY);
    into_puzzle(&mut s);
    assert!(s.puzzle().unwrap().limit().is_infinite());
    let mut run = s.puzzle().cloned().unwrap();
    assert!(!run.tick(500.0), "no limit: no slip");
}

#[test]
fn a_run_of_mistakes_traces_at_the_level() {
    let mut s = Session::new(tg(1, Kind::Lights, 1, Some(1)), Act::LightsOut, 1).unwrap();
    into_puzzle(&mut s);
    let mut n = 0;
    let out = loop {
        n += 1;
        let want = s.puzzle().unwrap().next().unwrap();
        let wrong = Arrow::ALL.into_iter().find(|a| *a != want).unwrap();
        if let Some(o) = s.press(wrong) {
            break o;
        }
        assert!(n < 20);
    };
    assert_eq!(out, Outcome::Traced);
    assert!(n as f32 * trace::jump(1) >= FULL);
}

#[test]
fn a_car_stopped_on_the_road_brings_its_patrol_and_no_crime() {
    let target = tg(5, Kind::CarStop, 3, None);
    assert_eq!(breach(Act::Stop), Breach::None, "a stop takes nothing, so it is no carjacking");
    let told_when_in = told(&target, Act::Stop, Outcome::In, Breach::None);
    assert!(told_when_in.contains(&Told::Patrol));
}

#[test]
fn police_and_army_cars_bring_their_own_force_when_touched() {
    let police = tg(6, Kind::CarStop, 4, None);
    assert!(told(&police, Act::Stop, Outcome::Traced, Breach::None).contains(&Told::Force));
    assert!(!told(&police, Act::Stop, Outcome::Out, Breach::None).contains(&Told::Force), "a walk-away brings nobody");
    let civilian = tg(7, Kind::CarStop, 3, None);
    assert!(!told(&civilian, Act::Stop, Outcome::Traced, Breach::None).contains(&Told::Force));
}

#[test]
fn a_diverted_alarm_sends_the_police_and_a_traced_camera_on_a_corner_does_too() {
    let alarm = tg(8, Kind::Alarm, 2, Some(1));
    assert_eq!(told(&alarm, Act::Divert, Outcome::In, Breach::None), vec![Told::Police]);
    let corner = tg(9, Kind::Camera, 1, None);
    assert_eq!(told(&corner, Act::Watch, Outcome::Traced, Breach::None), vec![Told::Police]);
}

#[test]
fn the_breaches_are_the_crimes_of_the_act() {
    assert_eq!(breach(Act::Payout), Breach::Robbery);
    assert_eq!(breach(Act::Start), Breach::CarTheft);
    assert_eq!(breach(Act::Lock), Breach::None);
    assert_eq!(breach(Act::Divert), Breach::None);
    assert_eq!(breach(Act::Loop), Breach::None, "a loop gives no stars by itself");
    assert_eq!(breach(Act::LightsOut), Breach::None);
    assert_eq!(breach(Act::GreenFor(Axis::EastWest)), Breach::None);
}

// ---- the world's timed changes ---------------------------------------------------------------------------------------------

#[test]
fn a_change_lasts_for_its_time_and_then_lets_go() {
    let door = tg(1, Kind::Door, 1, Some(1));
    let mut w = World::default();
    w.begin(&door, What::Unlocked);
    assert!(w.on(1, What::Unlocked) && w.at_place(1, What::Unlocked));
    w.tick(What::Unlocked.span() - 1.0);
    assert!(w.on(1, What::Unlocked));
    w.tick(2.0);
    assert!(!w.on(1, What::Unlocked));
}

#[test]
fn a_new_change_for_the_same_target_replaces_the_old() {
    let door = tg(1, Kind::Door, 1, Some(1));
    let mut w = World::default();
    w.begin(&door, What::Unlocked);
    w.tick(30.0);
    w.begin(&door, What::Unlocked);
    assert_eq!(w.live.len(), 1);
    w.tick(40.0);
    assert!(w.on(1, What::Unlocked), "the new one runs from its own start");
}

#[test]
fn locking_a_door_again_ends_it_early() {
    let door = tg(1, Kind::Door, 1, Some(1));
    let mut w = World::default();
    w.begin(&door, What::Unlocked);
    w.shut(1, What::Unlocked);
    assert!(!w.on(1, What::Unlocked));
}

#[test]
fn a_hacked_target_is_ready_again_after_its_cooldown() {
    let door = tg(1, Kind::Door, 1, Some(1));
    let mut w = World::default();
    assert!(w.ready(&door, Act::Watch));
    w.cool(&door, Act::Watch);
    assert!(!w.ready(&door, Act::Watch));
    w.tick(door.cooldown() + 0.1);
    assert!(w.ready(&door, Act::Watch));
}

#[test]
fn an_act_maps_to_its_change_and_the_instant_ones_to_none() {
    let door = tg(1, Kind::Door, 1, Some(1));
    assert_eq!(world::effect(&door, Act::AlarmOff), Some(What::AlarmOff));
    assert_eq!(world::effect(&door, Act::Divert), Some(What::Diverting));
    assert_eq!(world::effect(&door, Act::Stop), Some(What::Braking));
    assert_eq!(world::effect(&door, Act::Payout), None);
    assert_eq!(world::effect(&door, Act::Watch), None);
    assert_eq!(world::effect(&door, Act::Loop), None);
}

/// Lights out on a street lamp darkens its block for three minutes; the lights of a place stay a minute. Found by playing: the
/// lamps never went out, because a finished hack always began the room lights.
#[test]
fn a_finished_hack_on_street_lamps_darkens_the_block_for_three_minutes() {
    let lamps = tg(7, Kind::Lamps, 1, None);
    let mut s = Session::new(lamps, Act::LightsOut, 5).unwrap();
    assert_eq!(solve(&mut s), Some(Outcome::In));
    let report = s.report().unwrap();
    let mut world = World::default();
    world::land(&mut world, &report.target, report.act);
    assert!(world.on(7, What::DarkBlock), "the block is dark straight after the hack");
    assert!(!world.on(7, What::Dark), "a street is not a room");
    world.tick(60.0);
    assert!(world.on(7, What::DarkBlock), "still dark some seconds later");
    world.tick(What::DarkBlock.span());
    assert!(!world.on(7, What::DarkBlock), "on again once the three minutes are up");
}

#[test]
fn lights_out_on_a_place_is_the_room_lights_and_nothing_else() {
    let lights = tg(3, Kind::Lights, 1, Some(1));
    assert_eq!(world::effect(&lights, Act::LightsOut), Some(What::Dark));
    let lamps = tg(4, Kind::Lamps, 1, None);
    assert_eq!(world::effect(&lamps, Act::LightsOut), Some(What::DarkBlock));
}

#[test]
fn an_idle_world_has_nothing_to_do() {
    let mut w = World::default();
    w.tick(10.0);
    assert!(w.live.is_empty());
}

// ---- cameras --------------------------------------------------------------------------------------------------------------

#[test]
fn footage_is_kept_only_while_the_camera_is_live() {
    let mut c = Camera::new(1, Some(1), 1, [0.0, 3.0, 9.0], 0.0);
    c.record(1.0, true, false);
    assert_eq!(c.kept, 1.0);
    assert!(c.has_looks(), "the police can get a look");
    c.loop_on();
    c.record(5.0, true, false);
    assert_eq!(c.kept, 1.0, "a loop keeps nothing of the player");
    assert!(!c.has_looks(), "and gives the police no looks");
}

#[test]
fn wiping_gives_back_what_was_kept_and_empties_the_tape() {
    let mut c = Camera::new(1, None, 1, [0.0; 3], 0.0);
    c.record(2.5, true, false);
    assert_eq!(c.wipe(), 2.5);
    assert_eq!(c.wipe(), 0.0);
    assert!(!c.has_looks());
}

#[test]
fn staff_notice_a_loop_after_a_while_and_only_once() {
    let mut c = Camera::new(1, Some(1), 1, [0.0; 3], 0.0);
    c.loop_on();
    assert_eq!(c.record(NOTICE - 1.0, false, true), None, "not yet");
    assert_eq!(c.record(2.0, false, true), Some(Notice::Loop));
    assert_eq!(c.record(10.0, false, true), None, "noticed once");
    c.loop_off();
    assert!(!c.noticed && c.suspicion == 0.0, "a live camera forgets the doubt");
}

#[test]
fn staff_who_do_not_watch_do_not_notice() {
    let mut c = Camera::new(1, Some(1), 1, [0.0; 3], 0.0);
    c.loop_on();
    assert_eq!(c.record(NOTICE * 10.0, false, false), None);
}

#[test]
fn a_camera_turns_and_wraps_round() {
    let mut c = Camera::new(1, None, 1, [0.0; 3], 0.0);
    c.turn(-0.5);
    assert!(c.yaw > 5.0 && c.yaw < std::f32::consts::TAU);
    c.turn(0.5);
    assert!(c.yaw.abs() < 1e-4 || (c.yaw - std::f32::consts::TAU).abs() < 1e-4);
}

#[test]
fn the_next_camera_is_in_the_same_system_and_in_reach() {
    let cams = vec![
        Camera::new(1, Some(1), 10, [0.0; 3], 0.0),
        Camera::new(2, Some(1), 20, [0.0; 3], 0.0),
        Camera::new(3, Some(1), 10, [0.0; 3], 0.0),
        Camera::new(4, Some(1), 10, [0.0; 3], 0.0),
    ];
    assert_eq!(next_in(&cams, 1, |_| true), Some(3));
    assert_eq!(next_in(&cams, 3, |_| true), Some(4));
    assert_eq!(next_in(&cams, 4, |_| true), Some(1), "round again");
    assert_eq!(next_in(&cams, 1, |c| c.id == 4), Some(4), "skips those out of reach");
    assert_eq!(next_in(&cams, 2, |_| true), None, "alone in its system");
    assert_eq!(next_in(&cams, 99, |_| true), None);
}

// ---- cars and braking ------------------------------------------------------------------------------------------------------

#[test]
fn a_braking_car_slows_to_a_stand_in_six_seconds() {
    assert_eq!(speed_after(20.0, 0.0), 20.0);
    assert!((speed_after(20.0, BRAKE / 2.0) - 10.0).abs() < 1e-4);
    assert_eq!(speed_after(20.0, BRAKE), 0.0);
    assert_eq!(speed_after(20.0, BRAKE * 3.0), 0.0);
    assert!(speed_after(20.0, 1.0) > speed_after(20.0, 2.0), "it keeps slowing");
}

#[test]
fn the_driver_gets_out_once_the_car_has_stood_still() {
    assert!(!driver_out(3.0, 5.0));
    assert!(!driver_out(0.0, 0.2));
    assert!(driver_out(0.0, 1.0));
}

// ---- seeds -----------------------------------------------------------------------------------------------------------------

#[test]
fn a_session_plays_the_same_run_from_the_same_seed() {
    let mut a = Session::new(tg(1, Kind::Door, 2, Some(1)), Act::Unlock, 77).unwrap();
    let mut b = Session::new(tg(1, Kind::Door, 2, Some(1)), Act::Unlock, 77).unwrap();
    into_puzzle(&mut a);
    into_puzzle(&mut b);
    assert_eq!(a.puzzle(), b.puzzle());
}

#[test]
fn the_kit_default_is_the_phone_without_software() {
    let kit = Kit::default();
    assert_eq!(kit.device, None);
    assert_eq!(kit.best(), Device::Phone);
    assert!(kit.tools.is_empty() && kit.plants.is_empty());
}
