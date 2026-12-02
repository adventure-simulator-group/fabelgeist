//! Taking a perceived strike on the raised guard.

use super::*;

/// Holds still and squares up to the opponent whose perceived strike is on
/// its way, so the raised guard (a shield, if the bot carries one) meets it
/// head on. Succeeds once the strike makes contact, leaving the attacker in its
/// recovery. Fails at once if no strike is incoming.
///
/// The block itself is the ordinary passive block: the bot must keep its
/// guard raised (see `RaiseGuardNode`) and start nothing else meanwhile.
#[derive(Debug, Default, Reflect, Clone, Copy)]
pub struct BlockIncomingStrikeNode;

impl BehaviourNode for BlockIncomingStrikeNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = ();

    fn build_task(&self) -> Self::Task {}
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<BlockIncomingStrikeNode>()
        .with_setup_observer(begin_block)
        .with_system(block)
        .register();
}

fn begin_block(
    event: On<TaskAdded, TaskWorker<BlockIncomingStrikeNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<BlockIncomingStrikeNode>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    let Ok(task) = tasks.get(event.entity) else {
        return;
    };
    if !brace_against_incoming(&senses, &mut steering, task.actor()) {
        cmd.entity(event.entity).insert(TaskStatus::Failure);
    }
}

fn block(
    mut cmd: Commands,
    tasks: Query<TaskRef<BlockIncomingStrikeNode>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for task in &tasks {
        if !brace_against_incoming(&senses, &mut steering, task.actor()) {
            cmd.entity(task.entity()).insert(TaskStatus::Success);
        }
    }
}

/// Holds still facing the incoming strike's attacker. Returns whether a
/// strike is still incoming.
fn brace_against_incoming(senses: &BotSenses, steering: &mut SteeringQuery, actor: Entity) -> bool {
    let Some(attacker) = senses.incoming_strike(actor) else {
        return false;
    };
    steer(steering, actor, None);
    if let Some(yaw) = senses.yaw_toward(actor, attacker) {
        hold_facing(steering, actor, yaw);
    }
    true
}
