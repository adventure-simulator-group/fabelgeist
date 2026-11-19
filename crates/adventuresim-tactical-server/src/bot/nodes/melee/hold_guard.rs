//! Standing behind the raised guard between attacks.

use super::*;

/// Incapacitation at which a bot waits the full `spent` pause. Half the wheel
/// is where a combatant starts to stagger.
const SPENT_INCAPACITATION: f32 = 0.5;

/// Holds still behind the raised guard, then succeeds. The pause runs from
/// `rested` for a fresh bot to `spent` for one whose incapacitation wheel is
/// half full, so a fresh fighter presses its attacks and a worn one paces
/// itself. Succeeds early once an opponent's strike is incoming, so the tree
/// can turn to block it at once.
///
/// A shield fighter waits here after each of its own attacks: a bot in the
/// middle of an attack cannot block, so pressing without pause would leave
/// the shield idle.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct HoldGuardNode {
    pub rested: Duration,
    pub spent: Duration,
}

/// Task for [`HoldGuardNode`].
#[derive(Debug, Default, Reflect)]
pub struct HoldGuardTask {
    rested: Duration,
    spent: Duration,
    /// Set from the bot's condition when the pause starts.
    remaining: Timer,
}

impl Default for HoldGuardNode {
    fn default() -> Self {
        Self {
            rested: Duration::from_millis(300),
            spent: Duration::from_millis(1500),
        }
    }
}

impl BehaviourNode for HoldGuardNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = HoldGuardTask;

    fn build_task(&self) -> Self::Task {
        HoldGuardTask {
            rested: self.rested,
            spent: self.spent,
            remaining: timer_after(self.rested),
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<HoldGuardNode>()
        .with_setup_observer(begin_hold)
        .with_system(hold_guard)
        .register();
}

fn begin_hold(
    event: On<TaskAdded, TaskWorker<HoldGuardNode>>,
    mut tasks: Query<TaskMut<HoldGuardNode>>,
    senses: BotSenses,
) {
    let Ok(mut task) = tasks.get_mut(event.entity) else {
        return;
    };
    let wear = senses.condition(task.actor()).map_or(0.0, |condition| {
        (condition.incapacitation / SPENT_INCAPACITATION).clamp(0.0, 1.0)
    });
    let pause = Duration::from_secs_f32(
        task.rested.as_secs_f32() + (task.spent.as_secs_f32() - task.rested.as_secs_f32()) * wear,
    );
    task.remaining = timer_after(pause);
}

fn hold_guard(
    mut cmd: Commands,
    time: Res<Time<()>>,
    mut tasks: Query<TaskMut<HoldGuardNode>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for mut task in &mut tasks {
        let actor = task.actor();
        let entity = task.entity();
        task.remaining.tick(time.delta());
        steer(&mut steering, actor, None);
        if task.remaining.is_finished() || senses.incoming_strike(actor).is_some() {
            cmd.entity(entity).insert(TaskStatus::Success);
        }
    }
}
