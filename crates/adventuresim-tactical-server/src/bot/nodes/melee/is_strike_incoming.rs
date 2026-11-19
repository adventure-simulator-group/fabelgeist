//! Condition: a strike the bot saw launched at it is still on its way.

use super::*;

/// Succeeds while an opponent's melee strike the bot perceived (from the
/// front, in line of sight) has not yet made contact. Unlike
/// [`RecognizesIncomingStrikeNode`](super::recognizes_incoming_strike), the
/// read is certain and covers any opponent, not just the bot's target.
#[derive(Debug, Default, Reflect, Clone, Copy)]
pub struct IsStrikeIncomingNode;

impl BehaviourNode for IsStrikeIncomingNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = ();

    fn build_task(&self) -> Self::Task {}
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<IsStrikeIncomingNode>()
        .with_setup_observer(check_incoming_strike)
        .register();
}

fn check_incoming_strike(
    event: On<TaskAdded, TaskWorker<IsStrikeIncomingNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<IsStrikeIncomingNode>>,
    senses: BotSenses,
) {
    let Ok(task) = tasks.get(event.entity) else {
        return;
    };
    cmd.entity(event.entity)
        .insert(status_for(senses.incoming_strike(task.actor()).is_some()));
}
