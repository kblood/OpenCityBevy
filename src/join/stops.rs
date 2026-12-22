//! Traffic stops: traffic sees how the player drives, the police see whether a patrol was there.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::*;
use oc_hud::wants::Settings;
use oc_missions::wants::Occupied;
use oc_police::wants as police;
use oc_traffic::wants as traffic;

pub struct StopsJoin;
impl Plugin for StopsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (faults, spared).in_set(Between::Begin));
    }
}

fn faults(mut broke: MessageReader<traffic::BrokeRule>, mut tell: MessageWriter<police::BrokeRule>) {
    for b in broke.read() {
        let fault = match b.fault {
            traffic::Fault::RedLight => police::Fault::RedLight,
            traffic::Fault::Speeding => police::Fault::Speeding,
            traffic::Fault::Pavement => police::Fault::Pavement,
            traffic::Fault::WrongWay => police::Fault::WrongWay,
        };
        tell.write(police::BrokeRule { car: b.car, fault });
    }
}

/// Whom no patrol stops: a player who has switched it off, works against the clock, or drives something with a siren.
fn spared(
    settings: Option<Res<Settings>>,
    occupied: Res<Occupied>,
    me: Query<&Seated, With<Player>>,
    cars: Query<&Vehicle>,
    mut spared: ResMut<police::NoStops>,
) {
    let model = me.iter().find_map(|s| cars.get(s.car).ok()).map(|v| v.model.as_str());
    let siren = model.and_then(oc_vehicles::facts::find).is_some_and(|f| f.siren());
    let off = settings.is_some_and(|s| !s.traffic_stops);
    spared.set_if_neq(police::NoStops(off || occupied.works || siren));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_a_siren_and_the_setting_spare_the_player_and_a_fault_reaches_the_police() {
        let mut app = App::new();
        app.init_resource::<Settings>().init_resource::<Occupied>().init_resource::<police::NoStops>();
        app.add_message::<traffic::BrokeRule>().add_message::<police::BrokeRule>().add_systems(Update, (faults, spared));
        let car = app.world_mut().spawn(Vehicle { model: "mote_hatch".into(), ..Vehicle::default() }).id();
        app.world_mut().spawn((Player, Seated { car, seat: 0 }));
        let spared = |app: &mut App| {
            app.update();
            app.world().resource::<police::NoStops>().0
        };
        assert!(!spared(&mut app));
        app.world_mut().get_mut::<Vehicle>(car).unwrap().model = "police_saloon".into();
        assert!(spared(&mut app), "in a police car");
        app.world_mut().get_mut::<Vehicle>(car).unwrap().model = "mote_hatch".into();
        app.world_mut().resource_mut::<Occupied>().works = true;
        assert!(spared(&mut app), "in a race");
        app.world_mut().resource_mut::<Occupied>().works = false;
        app.world_mut().resource_mut::<Settings>().traffic_stops = false;
        assert!(spared(&mut app), "switched off");

        app.world_mut().write_message(traffic::BrokeRule { car, fault: traffic::Fault::WrongWay });
        app.update();
        let told: Vec<_> = app.world_mut().resource_mut::<Messages<police::BrokeRule>>().drain().map(|b| (b.car, b.fault)).collect();
        assert_eq!(told, [(car, police::Fault::WrongWay)]);
    }
}
