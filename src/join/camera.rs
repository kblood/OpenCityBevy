//! Joins the phone's camera, the feed and photo mode: their rows on the phone, what stands on the screen, the view that is lent to
//! the lens and given back, the pictures from the screen, and strangers with a phone as witnesses for the police.

use super::saves::Slots;
use crate::{
    core::{self, Between},
    game::{Eye, Game},
    look::{Blur, Sharp, draw_plate},
    stage::Stage,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use oc_camera::{
    draw::Drawing,
    plugin::{Aim, Hands, OWNER, Stance},
    pose::ahead,
    snap::Snap,
    wants as camera,
};
use oc_combat::wants::HandsFull;
use oc_contract::*;
use oc_hideouts::wants::Carries;
use oc_hud::{handset::is_phone, wants as hud};
use oc_missions::wants as missions;
use oc_police::wants as police;
use oc_sky::wants as sky;
use oc_water::wants::Swimmer;
use std::sync::Arc;

/// The game's own view and hour while a lens has them.
#[derive(Resource, Default)]
struct Lent(Option<(Eye, View, Option<f32>)>);

/// This plugin has made the player's hands full, with a phone.
#[derive(Component)]
struct ByPhone;

pub struct CameraJoin;
impl Plugin for CameraJoin {
    fn build(&self, app: &mut App) {
        let game = resource_exists::<Game>;
        app.init_resource::<Lent>()
            // Whatever else begins a frame has the game's own view and hour again, and the keys that the phone has left over.
            .configure_sets(Update, Hands.before(Between::Begin))
            .configure_sets(Update, Aim.after(core::follow_player).before(core::place_transforms))
            .add_systems(PreStartup, folder)
            .add_systems(
                Update,
                (
                    (give_back.run_if(game), levers).chain().after(Phase::Input).before(Hands),
                    (to_phone, develop).after(Hands).before(Phase::Think),
                    (rows, on_page, finder, street, bolts, hands_full, in_the_hand, look_up.run_if(game)).in_set(Between::Begin),
                    // The world stands still: the view is lent for this frame's picture only.
                    look_through.run_if(game).run_if(free).after(Between::Begin).before(Phase::Think),
                    filter.after(Between::Begin).before(Phase::Think),
                    (opened, witnesses, turned.run_if(game).before(Stance)).in_set(Between::Answer),
                    look_through
                        .run_if(game)
                        .run_if(in_hand)
                        .after(Aim)
                        .after(super::water::dry_eye)
                        .before(core::place_transforms)
                        .in_set(Between::Drive),
                ),
            );
    }
}

fn folder(slots: Res<Slots>, mut folder: ResMut<camera::Folder>) {
    folder.0 = slots.0.path(0).parent().map(Into::into);
}

// ---- the view -----------------------------------------------------------------------------------------------------------

fn free(lens: Res<camera::Lens>) -> bool {
    lens.0.is_some_and(|at| at.hour.is_some())
}
fn in_hand(lens: Res<camera::Lens>) -> bool {
    lens.0.is_some_and(|at| at.hour.is_none())
}

fn look_through(lens: Res<camera::Lens>, mut lent: ResMut<Lent>, mut game: ResMut<Game>, mut view: ResMut<View>, mut clock: ResMut<Clock>) {
    let Some(mut at) = lens.0 else { return };
    if at.hour.is_none() {
        at.eye = game.held_out(at.eye);
    }
    lent.0 = Some((game.eye.clone(), *view, at.hour.map(|_| clock.hour)));
    let eye = &mut game.eye;
    (eye.place, eye.yaw, eye.pitch, eye.roll, eye.fov, eye.behind) = (at.eye, at.yaw, at.pitch, at.tilt, at.fov, false);
    eye.own = None;
    *view = View { eye: at.eye, forward: ahead(at.yaw, at.pitch) };
    if let Some(hour) = at.hour {
        clock.hour = hour;
    }
}

/// Before anything of the game reads the view or the hour again.
fn give_back(mut lent: ResMut<Lent>, mut game: ResMut<Game>, mut view: ResMut<View>, mut clock: ResMut<Clock>) {
    if lent.0.is_none() {
        return;
    }
    let Some((eye, own, hour)) = lent.0.take() else { return };
    (game.eye, *view) = (eye, own);
    if let Some(hour) = hour {
        clock.hour = hour;
    }
}

/// With the phone before the eyes one looks up at what flies overhead. When it goes down, so does the look, in the same frame.
fn look_up(up: Res<camera::PhoneUp>, mut game: ResMut<Game>) {
    if game.eye.has_phone() != up.0 {
        game.eye.hold_phone(up.0);
    }
}

fn turned(game: Res<Game>, mut turned: ResMut<camera::Turned>) {
    *turned = camera::Turned { yaw: game.eye.yaw, pitch: game.eye.pitch, fov: game.eye.fov };
}

fn filter(lens: Res<camera::Lens>, mut light: ResMut<sky::Light>, blur: Option<ResMut<Blur>>, mut ours: Local<bool>) {
    let sharp = lens.0.and_then(|at| at.sharp).map(|(at, wide)| Sharp { at, wide });
    // The sequences have their own.
    if let Some(mut blur) = blur
        && (sharp.is_some() || *ours)
    {
        *ours = sharp.is_some();
        blur.set_if_neq(Blur(sharp));
    }
    let filter = lens.0.map_or(0, |at| at.filter);
    if light.filter != filter {
        light.filter = filter;
    }
}

fn levers(photo: Res<hud::PhotoMode>, mut levers: ResMut<camera::Levers>) {
    let p = *photo;
    levers.set_if_neq(camera::Levers {
        on: p.on,
        moves: camera::Moves { go: p.go, up: p.up, look: p.look, fast: p.fast, wheel: p.wheel },
        row: p.row,
        held: p.held,
        tap: p.tap,
        shoot: p.shoot,
        hide: p.hide,
        reset: p.reset,
    });
}

/// The picture of the city as it is drawn in this frame, without the HUD. Where nothing is drawn, a made-up one.
fn develop(
    mut commands: Commands,
    mut take: MessageReader<camera::Take>,
    (stage, settings, blur): (Option<Res<Stage>>, Option<Res<hud::Settings>>, Option<Res<Blur>>),
    mut taken: MessageWriter<camera::Taken>,
) {
    let ids: Vec<u32> = take.read().map(|t| t.0).collect();
    match &stage {
        _ if ids.is_empty() => {}
        Some(stage) => {
            let lines = settings.is_some_and(|s| s.outline);
            let focus = blur.map_or_else(default, |b| *b).focus(stage.picture.y, lines);
            shoot(&mut commands, stage.scene(), focus, ids);
        }
        None => {
            taken.write_batch(ids.into_iter().map(|id| camera::Taken { id, snap: Arc::new(Drawing::Skyline.draw(u64::from(id))) }));
        }
    }
}

/// One picture for all who want one in this frame: Bevy drops a second one of the same image.
fn shoot(commands: &mut Commands, scene: Handle<Image>, focus: Vec4, ids: Vec<u32>) {
    commands.spawn(Screenshot::image(scene)).observe(move |shot: On<ScreenshotCaptured>, mut taken: MessageWriter<camera::Taken>| {
        let (size, mut dots) = (shot.image.size(), shot.image.data.clone().unwrap_or_default());
        // The outlines of the settings and the blur are drawn on the window, not in this picture.
        draw_plate(&mut dots, size.x as usize, focus);
        match Snap::from_rgba(size.x, size.y, &dots).map(Arc::new) {
            Some(snap) => _ = taken.write_batch(ids.iter().map(|&id| camera::Taken { id, snap: snap.clone() })),
            None => warn!("a photo of {size} dots has {} bytes", dots.len()),
        }
    });
}

// ---- the phone and the screen -------------------------------------------------------------------------------------------

fn rows(apps: Res<camera::Apps>, mut phone: ResMut<missions::PhoneApps>) {
    if apps.is_changed() {
        let row = |a: &camera::AppRow| missions::PhoneApp {
            id: a.id.into(),
            name: a.name.into(),
            right: a.right.clone(),
            note: a.note.clone(),
            why: a.why.clone(),
        };
        phone.put(&CAMERA_ROWS, apps.0.iter().map(row).collect());
    }
}

/// The ids of the camera's rows on the phone (`oc_camera`'s camera, pictures and feed), which are put in their place.
const CAMERA_ROWS: [&str; 3] = ["camera", "pictures", "feed"];

fn opened(mut opened: MessageReader<missions::AppOpened>, mut open: MessageWriter<camera::OpenApp>) {
    open.write_batch(opened.read().map(|o| camera::OpenApp(o.id.clone())));
}

fn to_phone(mut to: MessageReader<camera::ToPhone>, mut back: MessageWriter<missions::BackToPhone>) {
    back.write_batch(to.read().map(|t| missions::BackToPhone { id: t.0.into() }));
}

fn on_page(page: Res<camera::OnPage>, mut picture: ResMut<hud::MenuPicture>) {
    if page.is_changed() {
        let shown = page.picture.as_ref().map(|p| hud::Pictured {
            stamp: page.stamp,
            width: p.w,
            height: p.h,
            rgb: p.rgb.as_slice().into(),
            large: page.large,
        });
        *picture = hud::MenuPicture { owner: OWNER.into(), shown };
    }
}

fn finder(finder: Res<camera::Finder>, mut framed: ResMut<hud::Finder>) {
    if finder.is_changed() {
        framed.0 = finder.0.clone().map(|f| hud::Framed {
            title: f.title,
            right: f.right,
            rows: f.rows,
            chosen: f.chosen,
            hint: f.hint,
            note: f.note,
            flash: f.flash,
            bare: f.bare,
        });
    }
}

// ---- the city -----------------------------------------------------------------------------------------------------------

/// `CORAL GATE BLVD` on the signs is Coral Gate Blvd when people write of it.
fn street(here: Res<sky::Here>, mut street: ResMut<camera::Street>) {
    if here.is_changed() {
        street.0 = written(&here.0);
    }
}

fn written(name: &str) -> String {
    let word = |w: &str| {
        let mut letters = w.chars();
        letters.next().map_or(String::new(), |first| first.to_uppercase().chain(letters.flat_map(char::to_lowercase)).collect())
    };
    name.split_whitespace().map(word).collect::<Vec<_>>().join(" ")
}

fn bolts(mut lightning: MessageReader<sky::Lightning>, mut bolts: MessageWriter<camera::Bolt>) {
    bolts.write_batch(lightning.read().map(|_| camera::Bolt));
}

type Load = (Entity, Has<HandsFull>, Has<ByPhone>, Has<Swimmer>, Has<Carries>);

/// A phone in the hand keeps the weapons away, and a load or the water keep the phone away.
fn hands_full(
    mut commands: Commands,
    lens: Res<camera::PhoneUp>,
    menu: Res<Menu>,
    mut busy: ResMut<camera::HandsBusy>,
    player: Query<Load, With<Player>>,
) {
    let up = lens.0 || is_phone(&menu.owner);
    let Ok((me, full, ours, swims, carries)) = player.single() else { return };
    let loaded = swims || carries;
    busy.set_if_neq(camera::HandsBusy(loaded || full && !ours));
    if up && !full {
        commands.entity(me).try_insert((HandsFull, ByPhone));
    } else if !up && ours {
        commands.entity(me).try_remove::<ByPhone>();
        if !loaded {
            commands.entity(me).try_remove::<HandsFull>();
        }
    }
}

/// Marks a phone that is only looked at.
#[derive(Component)]
struct Looks;

/// While its pages are open the phone is in the player's hand, on foot and with nothing else to do.
fn in_the_hand(
    mut commands: Commands,
    menu: Res<Menu>,
    player: Query<(Entity, &Act, Has<Looks>, Has<Pastime>, Has<Seated>), With<Player>>,
) {
    let Ok((me, act, looks, busy, seated)) = player.single() else { return };
    let out = is_phone(&menu.owner) && !seated && *act == Act::Move;
    if out && !looks && !busy {
        commands.entity(me).try_insert((Looks, Pastime::Film { both: false }));
    } else if !out && looks {
        commands.entity(me).try_remove::<(Looks, Pastime)>();
    }
}

/// Whoever films a crime is a witness like any other.
fn witnesses(
    mut filmed: MessageReader<camera::Filmed>,
    mut stopped: MessageReader<camera::StoppedFilming>,
    mut report: MessageWriter<police::Report>,
    mut forget: MessageWriter<police::ReportStopped>,
) {
    report.write_batch(filmed.read().map(|f| police::Report { who: f.who, crime: f.crime, calls_in_seconds: f.calls_in_seconds }));
    forget.write_batch(stopped.read().map(|s| police::ReportStopped { who: s.who }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn signs_are_read_as_people_write() {
        assert_eq!((written("CORAL GATE BLVD").as_str(), written("").as_str()), ("Coral Gate Blvd", ""));
    }

    #[test]
    fn the_lens_borrows_the_view_and_the_hour_and_gives_them_back() {
        let mut app = App::new();
        app.init_resource::<Lent>().init_resource::<camera::Lens>().init_resource::<Clock>().insert_resource(Game::new(Arc::default()));
        app.insert_resource(View { eye: Vec3::X, forward: Vec3::Z });
        app.world_mut().resource_mut::<Clock>().hour = 13.5;
        let seen = |app: &App| {
            let world = app.world();
            (world.resource::<Game>().eye.place, world.resource::<View>().eye, world.resource::<Clock>().hour)
        };
        let own = seen(&app);
        let at = camera::LensAt {
            eye: Vec3::new(9.0, 8.0, 7.0),
            yaw: 1.0,
            pitch: 0.2,
            tilt: 0.3,
            fov: 0.5,
            hour: Some(23.0),
            filter: 6,
            sharp: None,
        };
        app.world_mut().resource_mut::<camera::Lens>().0 = Some(at);
        app.world_mut().run_system_once(look_through).unwrap();
        assert_eq!(seen(&app), (at.eye, at.eye, 23.0));
        let drawn = app.world().resource::<Game>().eye_transform();
        assert!(drawn.forward().distance(app.world().resource::<View>().forward) < 1e-5);
        app.world_mut().run_system_once(give_back).unwrap();
        assert_eq!(seen(&app), own);
        assert!(app.world().resource::<Lent>().0.is_none());
    }

    #[test]
    fn the_look_goes_down_with_the_phone() {
        let mut app = App::new();
        app.init_resource::<camera::PhoneUp>().insert_resource(Game::new(Arc::default())).add_systems(Update, look_up);
        let step = |app: &mut App, up: bool| {
            app.world_mut().resource_mut::<camera::PhoneUp>().0 = up;
            app.update();
            let mut game = app.world_mut().resource_mut::<Game>();
            let before = game.eye.pitch;
            game.eye.turn(Vec2::Y * 9.0, false, false, 0.1);
            (before, game.eye.pitch)
        };
        let usual = step(&mut app, false).1;
        assert_eq!(step(&mut app, true), (usual, -oc_camera::pose::STEEPEST));
        // Put away, the look stays where the phone left it (75 degrees up, not the 80 of the usual look): it is not pulled back.
        assert_eq!(step(&mut app, false), (-oc_camera::pose::STEEPEST, usual));
    }

    #[test]
    fn two_who_want_a_picture_in_one_frame_both_get_it() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut app = App::new();
        app.add_message::<camera::Taken>();
        let world = app.world_mut();
        world.run_system_once(|mut commands: Commands| shoot(&mut commands, Handle::default(), Vec4::ZERO, vec![3, 4])).unwrap();
        let shots: Vec<Entity> = world.query_filtered::<Entity, With<Screenshot>>().iter(world).collect();
        assert_eq!(shots.len(), 1);
        let size = Extent3d { width: 4, height: 2, depth_or_array_layers: 1 };
        let image = Image::new_fill(size, TextureDimension::D2, &[9, 8, 7, 255], TextureFormat::Rgba8UnormSrgb, default());
        world.trigger(ScreenshotCaptured { entity: shots[0], image });
        let taken: Vec<camera::Taken> = world.resource_mut::<Messages<camera::Taken>>().drain().collect();
        assert_eq!(taken.iter().map(|t| (t.id, t.snap.w, t.snap.h)).collect::<Vec<_>>(), [(3, 4, 2), (4, 4, 2)]);
    }

    #[test]
    fn a_phone_keeps_the_weapons_away_but_not_what_is_carried() {
        let mut app = App::new();
        app.init_resource::<camera::PhoneUp>().init_resource::<camera::HandsBusy>().init_resource::<Menu>().add_systems(Update, hands_full);
        let me = app.world_mut().spawn(Player).id();
        let step = |app: &mut App, up: bool| {
            app.world_mut().resource_mut::<camera::PhoneUp>().0 = up;
            app.update();
            (app.world().get::<HandsFull>(me).is_some(), app.world().resource::<camera::HandsBusy>().0)
        };
        assert_eq!(step(&mut app, true), (true, false));
        assert_eq!(step(&mut app, true), (true, false), "our own phone is no load");
        app.world_mut().entity_mut(me).insert(Carries { what: "somebody" });
        assert_eq!(step(&mut app, false), (true, true), "the load stays");
        app.world_mut().entity_mut(me).remove::<(Carries, HandsFull)>();
        assert_eq!(step(&mut app, false), (false, false));
    }
}
