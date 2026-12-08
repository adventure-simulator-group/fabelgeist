//! Condition: the bot holds a kind of weapon in its main hand.

use super::*;

/// Succeeds when the bot's main hand holds `weapon`. Any melee weapon counts
/// as a sidearm.
#[derive(Debug, Default, Reflect, Clone, Copy)]
pub struct IsWieldingNode {
    pub weapon: ReadiedWeapon,
}

impl BehaviourNode for IsWieldingNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = ();

    fn build_task(&self) -> Self::Task {}
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<IsWieldingNode>()
        .with_setup_observer(check_wielding)
        .register();
}

fn check_wielding(
    event: On<TaskAdded, TaskWorker<IsWieldingNode>>,
    mut cmd: Commands,
    tasks: Query<(TaskRef<IsWieldingNode>, NodeRef<IsWieldingNode>)>,
    senses: BotSenses,
) {
    let Ok((task, node)) = tasks.get(event.entity) else {
        return;
    };
    let wielding = senses.wielded(task.actor()) == Some(node.weapon);
    cmd.entity(event.entity).insert(status_for(wielding));
}
