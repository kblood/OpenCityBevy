//! What is only so in a browser. The page (`web/boot.js`) fetches the files, starts the game and shows what it says; [`oc_platform`] has
//! the files, the clock and the rest of the machine. docs/WEB.md says why it is made this way.

use crate::{game::Loader, look::shader, smoke::Pace};
use bevy::{
    asset::io::{
        AssetReader, AssetReaderError, AssetSourceBuilder, AssetSourceId, PathStream, Reader, VecReader, wasm::HttpWasmAssetReader,
    },
    camera::visibility::VisibilitySystems,
    mesh::VertexAttributeValues,
    prelude::*,
    render::{
        ExtractSchedule, RenderApp,
        mesh::{MeshMetadataFallbackMesh, RenderMesh},
        render_asset::{AssetExtractionSystems, ExtractedAssets},
    },
    winit::{UpdateMode, WinitSettings},
};
use oc_hud::wants::Loading;
use oc_platform::page;
use std::path::Path;

pub mod work;

/// The page's own.
pub const CANVAS: &str = "#city";
/// Where [`crate::game::find_assets`] finds the files, in the packs and on the server.
const ASSETS: &str = "assets";

/// Takes the files over from the page, before anything else.
pub fn unpack() -> Result<(), String> {
    page::unpack().map(|_| ()).map_err(|e| format!("The game's files are damaged. Reload the page.\n\n{e}"))
}

/// Files that the page has fetched before the start, or else from the server. The one shader is written anew on the way.
struct Files(HttpWasmAssetReader);
impl AssetReader for Files {
    async fn read<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        let Some(mut bytes) = page::file(&Path::new(ASSETS).join(path)) else {
            let far = self.0.read(path).await?;
            return Ok(Box::new(far) as Box<dyn Reader>);
        };
        if path == Path::new("sky/retro.wesl") {
            bytes = shader::joined(&String::from_utf8_lossy(&bytes)).into_bytes();
        }
        Ok(Box::new(VecReader::new(bytes)) as Box<dyn Reader>)
    }

    /// We have none, and asking the server for each would take its time.
    async fn read_meta<'a>(&'a self, path: &'a Path) -> Result<impl Reader + 'a, AssetReaderError> {
        Err::<VecReader, _>(AssetReaderError::NotFound(path.into()))
    }

    async fn read_directory<'a>(&'a self, path: &'a Path) -> Result<Box<PathStream>, AssetReaderError> {
        Err(AssetReaderError::NotFound(path.into()))
    }

    async fn is_directory<'a>(&'a self, _: &'a Path) -> Result<bool, AssetReaderError> {
        Ok(false)
    }
}

/// Instead of sleeping at the end of a frame.
pub(crate) fn keep_pace(pace: Res<Pace>, mut winit: ResMut<WinitSettings>) {
    let mode = pace.frame.map_or(UpdateMode::Continuous, |wait| UpdateMode::Reactive {
        wait,
        react_to_device_events: false,
        react_to_user_events: false,
        react_to_window_events: false,
    });
    if winit.focused_mode != mode {
        *winit = WinitSettings { focused_mode: mode, unfocused_mode: mode };
    }
}

/// Nothing is drawn while the page has the shaders built (`buildAhead` in `web/boot.js`): the first picture asks for all of them.
/// It has to be known before Bevy looks what each camera sees. A camera that is switched on after that brings a list of things that count as
/// hidden, and Bevy passes over the flat ones among them for good.
fn hold(mut cameras: Query<&mut Camera>, mut open: Local<bool>) {
    if *open {
        return;
    }
    *open = !page::building();
    for mut camera in &mut cameras {
        camera.is_active = *open;
    }
}

/// The page shows how far it is, until the game can.
fn tell(loading: Option<Res<Loading>>, loader: Option<Res<Loader>>, mut drawn: Local<bool>) {
    if *drawn {
        return;
    }
    if let Some(loading) = loading.filter(|l| l.is_changed()) {
        page::loading(loading.0);
    }
    if loader.is_some_and(|l| l.done) && !page::building() {
        *drawn = true;
        page::drawing();
    }
}

/// Bevy keeps the bounds of every mesh on the graphics card, to unpack vertices that are stored packed. WebGL2 has no storage buffers, so
/// each mesh gets a buffer for them and, in every frame, four bind groups anew, drawn or not: two thirds of the frame's time. None of our
/// meshes is packed, so none needs its bounds there; all share those that Bevy has for meshes without any. The square that Bevy draws every
/// `Sprite` with is packed, and is nothing but a point without them.
fn no_bounds(mut meshes: ResMut<ExtractedAssets<RenderMesh>>, shared: Res<MeshMetadataFallbackMesh>) {
    for (id, mesh) in &mut meshes.extracted {
        let plain = matches!(mesh.try_attribute(Mesh::ATTRIBUTE_POSITION), Ok(VertexAttributeValues::Float32x3(_)));
        if plain && mesh.final_uv_ranges.iter().all(Option::is_none) && *id != shared.0.id() {
            mesh.final_aabb = None;
        }
    }
}

/// `App::run` has long returned when the game ends, so `main` cannot say anything about it.
fn leave(mut exits: MessageReader<AppExit>) {
    match exits.read().next() {
        Some(AppExit::Success) => page::left(),
        Some(AppExit::Error(_)) => crate::farewell::say_why(None, true),
        None => {}
    }
}

/// The graphics' own errors end the game after the last system has run. All goes away then, and so does this: the page keeps to the first
/// reason it is given, so it says nothing more after [`leave`].
#[derive(Resource)]
struct Gone;
impl Drop for Gone {
    fn drop(&mut self) {
        crate::farewell::say_why(None, true);
    }
}

/// To be added before Bevy's own plugins, which ask for the files' source.
pub struct WebPlugin;
impl Plugin for WebPlugin {
    fn build(&self, app: &mut App) {
        let files = AssetSourceBuilder::new(|| Box::new(Files(HttpWasmAssetReader::new(ASSETS))));
        app.register_asset_source(AssetSourceId::Default, files)
            .insert_resource(Gone)
            .add_systems(First, work::go_on)
            .add_systems(PostUpdate, hold.before(VisibilitySystems::CheckVisibility))
            .add_systems(Last, (tell, leave));
    }

    /// Bevy's own plugins have made the drawing side by now.
    fn finish(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, no_bounds.after(AssetExtractionSystems));
        }
    }
}
