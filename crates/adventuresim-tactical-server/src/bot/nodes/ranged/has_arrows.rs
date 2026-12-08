//! Condition: the bot carries arrows.

use super::*;

/// Succeeds when the bot carries at least one arrow, whatever it holds.
#[derive(Debug, Default, Reflect, Clone, Copy)]
pub struct HasArrowsNode;

impl BehaviourNode for HasArrowsNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = ();

    fn build_task(&self) -> Self::Task {}
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<HasArrowsNode>()
        .with_setup_observer(check_arrows)
        .register();
}

fn check_arrows(
    event: On<TaskAdded, TaskWorker<HasArrowsNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<HasArrowsNode>>,
    senses: BotSenses,
) {
    let Ok(task) = tasks.get(event.entity) else {
        return;
    };
    let carries = senses.carries_arrows(task.actor());
    cmd.entity(event.entity).insert(status_for(carries));
}
