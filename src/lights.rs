//! Every lamp of the game is in its own shader; there are no lights of Bevy's. Bevy would sort them by parts of the picture on the graphics
//! card all the same, and for that make new lists for every picture and fill them number by number in the card's memory: 1 ms a frame on a
//! Windows PC, and now and then 50 (docs/COSTS.md, "Windows"). Without it one list is left, with nothing in it.

use bevy::{
    light::cluster::{ClusterConfig, GlobalClusterSettings},
    prelude::*,
};

pub struct NoLightListsPlugin;

impl NoLightListsPlugin {
    /// What `--light-lists` asks for: `bevy` keeps Bevy's, to compare the two.
    pub fn asked(how: Option<&str>) -> Option<Self> {
        (how != Some("bevy")).then_some(Self)
    }
}

impl Plugin for NoLightListsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, no_light_lists);
    }
}

fn no_light_lists(mut commands: Commands, cameras: Query<Entity, With<Camera3d>>, settings: Option<ResMut<GlobalClusterSettings>>) {
    if let Some(mut settings) = settings {
        settings.gpu_clustering = None;
    }
    for camera in &cameras {
        commands.entity(camera).insert(ClusterConfig::Single);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_has_one_list_from_the_first_picture_on() {
        let mut app = App::new();
        app.add_systems(Startup, |mut commands: Commands| _ = commands.spawn(Camera3d::default()));
        app.add_plugins(NoLightListsPlugin::asked(None).expect("it is the usual way"));
        app.update();
        let mut lists = app.world_mut().query::<&ClusterConfig>();
        assert!(matches!(lists.single(app.world()), Ok(ClusterConfig::Single)));
        assert!(NoLightListsPlugin::asked(Some("bevy")).is_none());
    }
}
