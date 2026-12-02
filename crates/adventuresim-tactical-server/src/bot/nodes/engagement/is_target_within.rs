//! Condition: the target stands within a distance.

use super::*;

/// Succeeds when the target stands within `metres` of the bot (planar
/// distance between body centres). Fails without a target.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct IsTargetWithinNode {
    pub metres: f32,
}

impl Default for IsTargetWithinNode {
    fn default() -> Self {
        Self { metres: 2.0 }
    }
}

impl BehaviourNode for IsTargetWithinNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = ();

    fn build_task(&self) -> Self::Task {}
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<IsTargetWithinNode>()
        .with_setup_observer(check_within)
        .register();
}

fn check_within(
    event: On<TaskAdded, TaskWorker<IsTargetWithinNode>>,
    mut cmd: Commands,
    tasks: Query<(TaskRef<IsTargetWithinNode>, NodeRef<IsTargetWithinNode>)>,
    senses: BotSenses,
) {
    let Ok((task, node)) = tasks.get(event.entity) else {
        return;
    };
    let within = senses
        .target(task.actor())
        .and_then(|target| senses.distance_between(task.actor(), target))
        .is_some_and(|distance| distance <= node.metres);
    cmd.entity(event.entity).insert(status_for(within));
}
