use super::*;
use oc_contract::Body;
use oc_vehicles::facts;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins(MarksPlugin).insert_resource(seam::Side::Host);
    app.add_message::<OpenPanel>();
    app
}

fn hit(d: &mut Damage) {
    let f = facts::of("mote_hatch");
    d.crash(f, Vec3::new(f.size.x / 2.0, 0.7, f.middle()), Vec3::NEG_X, 14.0);
}

#[test]
fn what_one_car_has_been_through_is_seen_on_the_other() {
    let mut app = app();
    let mut hurt = Damage::default();
    hit(&mut hurt);
    assert!(!hurt.dents.is_empty());
    let mut panels = Panels::default();
    panels.all[0].held = 0.2;
    panels.all[1].hold = Hold::Loose;
    let own = app.world_mut().spawn((hurt.clone(), panels, Owner("core"), Body::default())).id();
    app.update();
    let marks = app.world().get::<Marked>(own).unwrap().0.clone();
    assert_eq!((marks.held, marks.loose), (1, 2));

    let puppet = app.world_mut().spawn((Damage::default(), Panels::default(), Owner(NET), Marked(marks))).id();
    app.update();
    let world = app.world();
    let (there, open) = (world.get::<Damage>(puppet).unwrap(), world.get::<Panels>(puppet).unwrap());
    assert_eq!((&there.dents, there.glass, there.lamps, there.breaks), (&hurt.dents, hurt.glass, hurt.lamps, hurt.breaks));
    assert!((there.shape() - hurt.shape()).abs() < 0.004, "{} {}", there.shape(), hurt.shape());
    assert!(there.version > 0);
    assert!(open.all[0].held > 0.0 && open.all[1].hold == Hold::Loose);
    // Nothing new: the body is not made again.
    let version = there.version;
    app.update();
    assert_eq!(app.world().get::<Damage>(puppet).unwrap().version, version);
}

#[test]
fn a_puppet_never_dies_or_burns_to_a_blast_here() {
    let mut wreck = Damage::default();
    wreck.wreck(facts::of("mote_hatch"));
    let mut there = Damage::default();
    take(&mut there, &safe(&of(&wreck)));
    assert!(!there.dead() && !there.on_fire());
    assert_eq!((there.glass, there.dents), ([true; 4], wreck.dents));
}

#[test]
fn a_dent_made_at_home_stays_at_home_and_a_door_opens_a_car_that_has_none_open_yet() {
    let mut app = app();
    let marks = Marks { held: 1, ..of(&Damage::default()) };
    let mut local = Damage::default();
    hit(&mut local);
    let puppet = app.world_mut().spawn((local, Owner(NET), Marked(marks))).id();
    app.update();
    assert!(app.world().get::<Damage>(puppet).unwrap().dents.is_empty(), "the keeper has none");
    let asked = app.world().resource::<Messages<OpenPanel>>();
    assert!(asked.iter_current_update_messages().any(|m| m.car == puppet && m.slot == 0));
}

#[test]
fn a_door_held_here_before_the_car_went_to_another_shuts_when_that_one_says_so() {
    let mut app = app();
    let mut panels = Panels::default();
    panels.all[5].held = 40.0;
    panels.all[0].held = 0.9;
    let puppet = app.world_mut().spawn((Damage::default(), panels, Owner(NET), Marked(of(&Damage::default())))).id();
    app.update();
    let open = app.world().get::<Panels>(puppet).unwrap();
    assert_eq!(open.all[5].held, 0.0);
    assert!(open.all[0].held > 0.8, "somebody getting out here keeps the door");
}

#[test]
fn a_friends_wreck_is_sooty_here_and_a_mended_one_is_not() {
    let mut app = app();
    let mut wreck = Damage::default();
    wreck.wreck(facts::of("mote_hatch"));
    let puppet = app.world_mut().spawn((Damage::default(), Owner(NET), Marked(of(&wreck)))).id();
    app.update();
    let there = app.world().get::<Damage>(puppet).unwrap();
    assert!(there.soot() == 1.0 && !there.dead() && !there.on_fire());
    app.world_mut().get_mut::<Marked>(puppet).unwrap().0 = of(&Damage::default());
    app.update();
    assert_eq!(app.world().get::<Damage>(puppet).unwrap().soot(), 0.0);
}

#[test]
fn a_friend_is_seen_to_get_in_and_out_but_not_to_have_been_sitting() {
    let car = Entity::from_raw_u32(7).unwrap();
    let seat = Some((car, 1));
    assert_eq!(got_in_or_out(None, seat), None);
    assert_eq!(got_in_or_out(Some(None), seat), seat);
    assert_eq!(got_in_or_out(Some(seat), seat), None);
    assert_eq!(got_in_or_out(Some(seat), None), seat);
}
