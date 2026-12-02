//! Readying a weapon in the main hand.

use super::*;

/// Readies `weapon` in the main hand, standing still while it does: a
/// ranged weapon moves to the off hand to free the main hand for the sheathed
/// sidearm, and back. Once the weapon is in hand, the bot spends `handling`
/// settling its grip, then succeeds. Succeeds at once if the weapon is
/// already in hand; fails as soon as the change cannot be made (no sidearm
/// to draw, or an occupied off hand), and if it is not readied within
/// `longest`.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct ReadyWeaponNode {
    pub weapon: ReadiedWeapon,
    pub handling: Duration,
    pub longest: Duration,
}

/// Task for [`ReadyWeaponNode`].
#[derive(Debug, Default, Reflect)]
pub enum ReadyWeaponTask {
    /// Only the reflected default; `build_task` starts in `Changing`.
    #[default]
    Idle,
    Changing {
        weapon: ReadiedWeapon,
        handling: Duration,
        longest: Timer,
    },
    Handling(Timer),
}

impl Default for ReadyWeaponNode {
    fn default() -> Self {
        Self {
            weapon: ReadiedWeapon::Sidearm,
            handling: Duration::from_millis(400),
            longest: Duration::from_secs(1),
        }
    }
}

impl BehaviourNode for ReadyWeaponNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = ReadyWeaponTask;

    fn build_task(&self) -> Self::Task {
        ReadyWeaponTask::Changing {
            weapon: self.weapon,
            handling: self.handling,
            longest: timer_after(self.longest),
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<ReadyWeaponNode>()
        .with_setup_observer(begin_readying)
        .with_system(ready)
        .with_finish_observer(end_readying)
        .register();
}

fn begin_readying(
    event: On<TaskAdded, TaskWorker<ReadyWeaponNode>>,
    mut cmd: Commands,
    tasks: Query<(TaskRef<ReadyWeaponNode>, NodeRef<ReadyWeaponNode>)>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    let Ok((task, node)) = tasks.get(event.entity) else {
        return;
    };
    let actor = task.actor();
    if senses.wielded(actor) == Some(node.weapon) {
        cmd.entity(event.entity).insert(TaskStatus::Success);
        return;
    }
    steer(&mut steering, actor, None);
    cmd.entity(actor).insert(ReadyingWeapon(node.weapon));
    debug!(?actor, weapon = ?node.weapon, "bot readying weapon");
}

fn ready(
    mut cmd: Commands,
    time: Res<Time<()>>,
    mut tasks: Query<TaskMut<ReadyWeaponNode>>,
    stalled: Query<(), With<ReadyingStalled>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for mut task in &mut tasks {
        let actor = task.actor();
        let entity = task.entity();
        steer(&mut steering, actor, None);
        let next = match &mut *task {
            ReadyWeaponTask::Idle => None,
            ReadyWeaponTask::Changing {
                weapon,
                handling,
                longest,
            } => {
                longest.tick(time.delta());
                if senses.wielded(actor) == Some(*weapon) {
                    Some(ReadyWeaponTask::Handling(timer_after(*handling)))
                } else {
                    if longest.is_finished() || stalled.contains(actor) {
                        cmd.entity(entity).insert(TaskStatus::Failure);
                    }
                    None
                }
            }
            ReadyWeaponTask::Handling(handling) => {
                handling.tick(time.delta());
                if handling.is_finished() {
                    cmd.entity(entity).insert(TaskStatus::Success);
                }
                None
            }
        };
        if let Some(next) = next {
            *task = next;
        }
    }
}

/// However readying ends, the bot stops changing weapons.
fn end_readying(
    event: On<TaskFinished, TaskWorker<ReadyWeaponNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<ReadyWeaponNode>>,
) {
    if let Ok(task) = tasks.get(event.task) {
        cmd.entity(task.actor())
            .try_remove::<(ReadyingWeapon, ReadyingStalled)>();
    }
}
