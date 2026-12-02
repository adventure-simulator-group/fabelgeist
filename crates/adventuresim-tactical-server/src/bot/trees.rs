//! Behaviour-tree assets that drive server-controlled combatants.
//!
//! Trees are RON files under `content/tactical/ai/`, served to the
//! [`AssetServer`] through the `ai://` asset source and parsed by
//! `kisya_edbt`'s tree loader. Enemy fixtures name a top-level tree
//! (`behavior_tree: always_dodge.bt.ron`); trees share routines from
//! `routines/` through `SubtreeNode`, referenced as
//! `Path("ai://routines/<name>.bt.ron")`.
//!
//! The server loads every tree in the directory at startup, so a subtree is
//! always resident when a `SubtreeNode` looks it up. A tree that fails to
//! load, or that runs a subtree path naming no tree in the directory, stops
//! the server before the mission begins. Characters spawn, and bots start,
//! only once every tree has loaded.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use bevy::asset::{
    AssetPath, LoadState, handle_internal_asset_events,
    io::{AssetSourceBuilder, AssetSourceId},
};
use kisya_edbt::{
    core::tree::BehaviourTree,
    leaf::subtree::{SubtreeNode, SubtreeSource},
};

use super::*;

/// Tree for ordinary enemies when no fixture names one.
pub(crate) const STANDARD_COMBAT_TREE: &str = "standard_combat.bt.ron";
/// Tree for enemies that should stay inert (`--enemy-combat-scale-bps 0`).
pub(crate) const PASSIVE_TREE: &str = "passive.bt.ron";
/// Asset source that serves [`TREE_DIRECTORY`].
const TREE_SOURCE: &str = "ai";
/// Tree directory relative to the repository root.
const TREE_DIRECTORY: &str = "content/tactical/ai";
const TREE_EXTENSION: &str = ".bt.ron";
/// How long a synchronous caller waits for the tree files to load.
const BLOCKING_LOAD_TIMEOUT: Duration = Duration::from_secs(30);
const BLOCKING_LOAD_POLL: Duration = Duration::from_millis(1);

/// Every tree in [`TREE_DIRECTORY`], by path relative to it
/// (`standard_combat.bt.ron`, `routines/self_preservation.bt.ron`).
#[derive(Resource, Default)]
pub(crate) struct BotTrees {
    trees: HashMap<String, Handle<BehaviourTree>>,
    loaded: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum BotTreeError {
    #[error("behaviour tree {file} does not exist in {TREE_DIRECTORY}")]
    Unknown { file: String },
    #[error("behaviour trees have not finished loading")]
    NotLoaded,
    #[error("could not list behaviour trees in {path}: {source}")]
    List {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("behaviour tree {file} failed to load: {reason}")]
    Load { file: String, reason: String },
    #[error(
        "behaviour tree {file} runs subtree {subtree}, which is not a tree in {TREE_DIRECTORY}"
    )]
    MissingSubtree { file: String, subtree: String },
    #[error("behaviour trees did not finish loading within {BLOCKING_LOAD_TIMEOUT:?}")]
    TimedOut,
}

impl BotTrees {
    /// Whether every tree has loaded, so bots can start.
    pub(crate) fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// The `Behaviour` that runs a loaded top-level tree.
    pub(crate) fn behaviour(&self, file: &str) -> Result<Behaviour, BotTreeError> {
        if !self.loaded {
            return Err(BotTreeError::NotLoaded);
        }
        self.trees
            .get(file)
            .map(|tree| Behaviour { tree: tree.clone() })
            .ok_or_else(|| BotTreeError::Unknown {
                file: file.to_owned(),
            })
    }

    /// Starts loading every tree file, once.
    fn start_loading(&mut self, server: &AssetServer) -> Result<(), BotTreeError> {
        if !self.trees.is_empty() {
            return Ok(());
        }
        for file in list_trees(&tree_directory())? {
            let path = AssetPath::from(file.clone()).with_source(AssetSourceId::from(TREE_SOURCE));
            self.trees.insert(file, server.load::<BehaviourTree>(path));
        }
        Ok(())
    }

    /// Whether every tree has loaded; `Err` names the first that failed.
    fn load_progress(&self, server: &AssetServer) -> Result<bool, BotTreeError> {
        let mut complete = true;
        for (file, handle) in &self.trees {
            match server.load_state(handle) {
                LoadState::Loaded => {}
                LoadState::Failed(error) => {
                    return Err(BotTreeError::Load {
                        file: file.clone(),
                        reason: error.to_string(),
                    });
                }
                LoadState::NotLoaded | LoadState::Loading => complete = false,
            }
        }
        Ok(complete)
    }

    /// Checks that every `SubtreeNode` path names a tree in the directory:
    /// at run time a missing subtree would only fail its branch.
    fn check_subtrees(&self, assets: &Assets<BehaviourTree>) -> Result<(), BotTreeError> {
        for (file, handle) in &self.trees {
            let Some(tree) = assets.get(handle) else {
                continue;
            };
            let root = tree.get_root_id();
            let nodes = std::iter::once(root).chain(tree.iter_descendants_id(root));
            for node in nodes.filter_map(|id| tree.get_node(id)) {
                let Some(SubtreeNode {
                    source: SubtreeSource::Path(path),
                }) = node.downcast::<SubtreeNode>()
                else {
                    continue;
                };
                let in_directory = *path.source() == AssetSourceId::from(TREE_SOURCE)
                    && self
                        .trees
                        .contains_key(&path.path().to_string_lossy().replace('\\', "/"));
                if !in_directory {
                    return Err(BotTreeError::MissingSubtree {
                        file: file.clone(),
                        subtree: path.to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}

/// Registers the `ai://` asset source. Must run before `AssetPlugin` is
/// added.
pub(crate) fn register_tree_source(app: &mut App) {
    let directory = tree_directory();
    app.register_asset_source(
        TREE_SOURCE,
        AssetSourceBuilder::platform_default(&directory.to_string_lossy(), None),
    );
}

/// Starts loading every tree, after checking that the fallback trees and
/// every tree the enemy fixture names exist.
pub(super) fn load_bot_trees(
    server: Res<AssetServer>,
    mut trees: ResMut<BotTrees>,
    args: Option<Res<crate::Args>>,
) -> Result {
    trees.start_loading(&server)?;
    let fixture_trees = args
        .as_deref()
        .and_then(|args| args.enemy_fixture.as_ref())
        .into_iter()
        .flat_map(|fixture| fixture.enemies())
        .map(|enemy| enemy.behavior_tree.as_str());
    for file in [STANDARD_COMBAT_TREE, PASSIVE_TREE]
        .into_iter()
        .chain(fixture_trees)
    {
        if !trees.trees.contains_key(file) {
            return Err(BotTreeError::Unknown {
                file: file.to_owned(),
            }
            .into());
        }
    }
    Ok(())
}

/// Marks the trees loaded once all are; stops the server if any fails.
pub(super) fn track_bot_tree_loads(
    server: Res<AssetServer>,
    assets: Res<Assets<BehaviourTree>>,
    mut trees: ResMut<BotTrees>,
    mut exit: MessageWriter<AppExit>,
) {
    if trees.loaded {
        return;
    }
    let progress = trees
        .load_progress(&server)
        .and_then(|complete| match complete {
            true => trees.check_subtrees(&assets).map(|()| true),
            false => Ok(false),
        });
    match progress {
        Ok(true) => {
            trees.loaded = true;
            info!(count = trees.trees.len(), "behaviour trees loaded");
        }
        Ok(false) => {}
        Err(error) => {
            error!(%error, "stopping: a behaviour tree is invalid");
            exit.write(AppExit::error());
        }
    }
}

/// Finishes loading the trees without running the app's schedules, for
/// headless harnesses that must not advance simulated time before their
/// first spawn.
pub(crate) fn finish_loading_bot_trees(world: &mut World) -> Result<(), BotTreeError> {
    world.resource_scope(|world, mut trees: Mut<BotTrees>| {
        trees.start_loading(world.resource::<AssetServer>())
    })?;
    let started = Instant::now();
    loop {
        handle_internal_asset_events(world);
        let progress = world
            .resource::<BotTrees>()
            .load_progress(world.resource::<AssetServer>())?;
        if progress {
            world
                .resource::<BotTrees>()
                .check_subtrees(world.resource::<Assets<BehaviourTree>>())?;
            world.resource_mut::<BotTrees>().loaded = true;
            return Ok(());
        }
        if started.elapsed() > BLOCKING_LOAD_TIMEOUT {
            return Err(BotTreeError::TimedOut);
        }
        std::thread::sleep(BLOCKING_LOAD_POLL);
    }
}

/// Starts `file` on every bot restored from a world dump. Dumps keep which
/// entities are bots, but not the tree each ran, so restored bots run the tree
/// a fresh spawn would. Dumps load during startup, so this waits for the
/// trees.
#[cfg(feature = "debug")]
pub(crate) fn start_restored_bots(world: &mut World, file: &str) -> Result<(), BotTreeError> {
    let restored: Vec<Entity> = world
        .query_filtered::<Entity, (With<MissionEnemy>, Without<Behaviour>)>()
        .iter(world)
        .collect();
    if restored.is_empty() {
        return Ok(());
    }
    finish_loading_bot_trees(world)?;
    let tree = world.resource::<BotTrees>().behaviour(file)?.tree;
    for bot in restored {
        world.entity_mut(bot).insert((
            super::mission_enemy_control(),
            Behaviour { tree: tree.clone() },
        ));
    }
    Ok(())
}

/// The tree directory, from the working directory when it holds the
/// repository content and from the workspace otherwise. Absolute, because
/// asset sources otherwise resolve against the executable's directory.
fn tree_directory() -> PathBuf {
    let relative = Path::new(TREE_DIRECTORY);
    let directory = if relative.is_dir() {
        relative.to_path_buf()
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative)
    };
    std::path::absolute(&directory).unwrap_or(directory)
}

/// Every tree file below `directory`, as `/`-separated relative paths.
fn list_trees(directory: &Path) -> Result<Vec<String>, BotTreeError> {
    let mut files = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = std::fs::read_dir(&current).map_err(|source| BotTreeError::List {
            path: current.clone(),
            source,
        })?;
        for entry in entries {
            let path = entry
                .map_err(|source| BotTreeError::List {
                    path: current.clone(),
                    source,
                })?
                .path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let Ok(relative) = path.strip_prefix(directory) else {
                continue;
            };
            let file = relative
                .components()
                .map(|component| component.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            if file.ends_with(TREE_EXTENSION) {
                files.push(file);
            }
        }
    }
    files.sort();
    Ok(files)
}
