//! Keeping enemies off a player whose client is still loading.
//!
//! The server binds a joining client to its character long before that
//! client has built the scene and compiled its render pipelines. Until the
//! client reports [`SceneReady`], the player is marked
//! [`AwaitingSceneReady`] and enemy perception ignores it, so bots do not
//! knock down a player who cannot yet see or act.

use super::*;
use adventuresim_tactical_netcode::prelude::SceneReady;

/// Marks joining players until their client reports its scene ready.
pub(crate) fn plugin(app: &mut App) {
    app.add_observer(await_scene_ready)
        .add_observer(await_reconnected_scene)
        .add_observer(on_scene_ready);
}

/// A joined player whose client has not yet shown it the scene.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct AwaitingSceneReady;

/// A first join, networked or standalone, waits for its client's scene.
fn await_scene_ready(joining: On<Add, LoadingPlayer>, mut commands: Commands) {
    commands.entity(joining.entity).insert(AwaitingSceneReady);
}

/// A reconnect skips `LoadingPlayer`: it rebinds the client to its existing
/// character at once. That client loads the scene again too, so every new
/// session waits, reconnects included.
fn await_reconnected_scene(joining: On<Add, ReconnectSession>, mut commands: Commands) {
    commands.entity(joining.entity).insert(AwaitingSceneReady);
}

fn on_scene_ready(ready: On<FromClient<SceneReady>>, mut commands: Commands) {
    let Some(player) = ready.client_id.entity() else {
        return;
    };
    if let Ok(mut player) = commands.get_entity(player) {
        player.remove::<AwaitingSceneReady>();
        info!("[startup] Player {:?} scene ready", player.id());
    }
}
