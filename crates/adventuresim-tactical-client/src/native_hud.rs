//! The browser page's tactical HUD, embedded in the native client.
//!
//! The HUD is DOM built by `tactical-hud.js` (see [`crate::hud`]). The native
//! client has no page of its own, so with the `native-hud` feature it runs
//! one in an offscreen Chromium (CEF, through `bevy_cef`) and draws it over
//! the game as a transparent full-window UI node. Pointer events on fully
//! transparent pixels pass through to the game.
//!
//! [`crate::hud`] queues each `window.hud_*` call here instead of calling
//! into wasm. Once the page reports it has installed the HUD, every frame's
//! calls cross to it in order as one host event. Commands the page sends back
//! (the loading screen's Retry button and slot HUD clicks) arrive as the same
//! events the browser runtime raises.
//!
//! The page and its assets are served from the repository's
//! `crates/adventuresim-stdb-module/static/` directory through a `hud://`
//! scheme, so this is a development build of the desktop HUD.

use std::{
    path::{Component, Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use bevy::prelude::*;
use bevy_cef::prelude::*;
use serde::{Deserialize, Serialize};

use crate::presentation::TacticalGameplayCamera;

/// The scheme the HUD page and its assets are served from.
const HUD_SCHEME: &str = "hud";
/// The page that installs the HUD, under [`HUD_SCHEME`].
const HUD_PAGE_URL: &str = "hud://app/native-hud.html";
/// The host event the page listens to for queued `window.hud_*` calls.
const HUD_CALLS_EVENT: &str = "hud";

/// Chromium only paints offscreen here; letting it pick a windowing platform
/// makes it attach to the compositor itself, which fails under Wayland.
const OFFSCREEN_PLATFORM: (&str, &str) = ("ozone-platform", "headless");
/// The HUD stores no credentials; without this, Chromium opens the desktop's
/// keyring at startup and the user is asked to unlock it.
const NO_KEYRING: (&str, &str) = ("password-store", "basic");

/// On what it takes for a first run, Chromium shows a first-run dialog and,
/// with no one to accept it, exits with its "EULA refused" code.
const FIRST_RUN_OFF: &str = "no-first-run";

/// Chromium's own cache and profile directory, apart from any browser's.
fn cef_cache_root() -> Option<String> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(
        cache
            .join("fabelgeist/native-hud-cef")
            .to_string_lossy()
            .into_owned(),
    )
}

/// The HUD's static files, next to the browser page that also loads them.
fn hud_static_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../adventuresim-stdb-module/static")
}

/// One `window.hud_<function>(...arguments)` call for the page.
#[derive(Debug, Serialize)]
pub(crate) struct HudCall {
    function: &'static str,
    arguments: serde_json::Value,
}

/// Calls made since the last flush. The callers in [`crate::hud`] are plain
/// functions with no world access, so they queue here.
static PENDING_CALLS: Mutex<Vec<HudCall>> = Mutex::new(Vec::new());

/// Queues `window.hud_<function>(...arguments)` for the page.
pub(crate) fn call(function: &'static str, arguments: serde_json::Value) {
    PENDING_CALLS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(HudCall {
            function,
            arguments,
        });
}

/// What the page sends back, shaped like the browser page's commands.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
enum HudPageMessage {
    /// The page has installed the HUD and listens for calls.
    HudReady,
    /// The loading screen's Retry button.
    RetryTacticalLoad,
    /// A click on the equipment slot HUD.
    PressSlotHud {
        press: crate::equipment::SlotHudPress,
    },
}

/// The webview showing the HUD page, and whether its page listens yet.
#[derive(Component, Debug, Default)]
struct HudWebview {
    ready: bool,
}

pub(crate) struct NativeHudPlugin;

impl Plugin for NativeHudPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            CefPlugin {
                command_line_config: CommandLineConfig {
                    switches: CommandLineConfig::default()
                        .switches
                        .into_iter()
                        .chain([FIRST_RUN_OFF])
                        .collect(),
                    switch_values: vec![OFFSCREEN_PLATFORM, NO_KEYRING],
                },
                root_cache_path: cef_cache_root(),
                custom_schemes: vec![CefCustomScheme {
                    name: HUD_SCHEME.to_string(),
                    options: CefSchemeOptions::STANDARD
                        | CefSchemeOptions::SECURE
                        | CefSchemeOptions::CORS_ENABLED
                        | CefSchemeOptions::FETCH_ENABLED,
                    domain: None,
                    handler: Arc::new(HudFiles {
                        root: hud_static_root(),
                    }),
                }],
                ..default()
            },
            JsEmitEventPlugin::<HudPageMessage>::default(),
        ))
        .add_observer(receive_page_message)
        .add_systems(Update, spawn_hud_over_gameplay_camera)
        .add_systems(PostUpdate, flush_hud_calls);
    }
}

/// Covers the gameplay camera's view with the HUD page once that camera
/// exists.
fn spawn_hud_over_gameplay_camera(
    mut commands: Commands,
    cameras: Query<Entity, Added<TacticalGameplayCamera>>,
    existing: Query<(), With<HudWebview>>,
    mut materials: ResMut<Assets<WebviewUiMaterial>>,
) {
    let Some(camera) = cameras.iter().next() else {
        return;
    };
    if !existing.is_empty() {
        return;
    }
    commands.spawn((
        HudWebview::default(),
        WebviewSource::new(HUD_PAGE_URL),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        UiTargetCamera(camera),
        MaterialNode(materials.add(WebviewUiMaterial::default())),
    ));
}

/// Sends the frame's queued calls to a page that listens. Until it does, they
/// stay queued: each HUD value is pushed only when it changes, so a dropped
/// call would leave the page stale.
fn flush_hud_calls(mut commands: Commands, webviews: Query<(Entity, &HudWebview)>) {
    let Some((webview, _)) = webviews.iter().find(|(_, hud)| hud.ready) else {
        return;
    };
    let calls = std::mem::take(&mut *PENDING_CALLS.lock().unwrap_or_else(PoisonError::into_inner));
    if !calls.is_empty() {
        commands.trigger(HostEmitEvent::new(webview, HUD_CALLS_EVENT, &calls));
    }
}

fn receive_page_message(
    message: On<Receive<HudPageMessage>>,
    mut commands: Commands,
    mut webviews: Query<&mut HudWebview>,
) {
    match &message.payload {
        HudPageMessage::HudReady => {
            if let Ok(mut hud) = webviews.get_mut(message.webview) {
                hud.ready = true;
            }
        }
        HudPageMessage::RetryTacticalLoad => commands.trigger(crate::loading_screen::RetryLoad),
        HudPageMessage::PressSlotHud { press } => commands.trigger(press.clone()),
    }
}

/// Serves `hud://app/<path>` from the HUD's static directory.
struct HudFiles {
    root: PathBuf,
}

impl CefSchemeHandler for HudFiles {
    fn handle(&self, request: &CefSchemeRequest) -> CefSchemeResponse {
        let Some(relative) = request
            .url
            .strip_prefix("hud://app/")
            .map(|path| path.split(['?', '#']).next().unwrap_or_default())
        else {
            return CefSchemeResponse::not_found();
        };
        let relative = Path::new(relative);
        // Only plain names below the root: no `..`, no absolute paths.
        if !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
        {
            return CefSchemeResponse::not_found();
        }
        match std::fs::read(self.root.join(relative)) {
            Ok(bytes) => CefSchemeResponse::bytes(mime_type(relative), bytes),
            Err(_) => CefSchemeResponse::not_found(),
        }
    }
}

fn mime_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("ttf") => "font/ttf",
        _ => "application/octet-stream",
    }
}
