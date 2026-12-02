//! Running from the fight.

use super::*;

/// Turns away from the target and sprints with its guard lowered until it is
/// `safe_distance_metres` away or `longest` passes, then succeeds. Fails at
/// once without a target.
///
/// A bot flees when it can no longer win; the tree then yields it, so a
/// routed enemy counts toward the party's victory instead of returning.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct FleeNode {
    pub safe_distance_metres: f32,
    pub longest: Duration,
}

/// Task for [`FleeNode`].
#[derive(Debug, Default, Reflect)]
pub struct FleeTask {
    longest: Timer,
    safe_distance_metres: f32,
    /// The opponent fled from, kept if the behaviour decision drops it.
    from: Option<Entity>,
}

impl Default for FleeNode {
    fn default() -> Self {
        Self {
            safe_distance_metres: 12.0,
            longest: Duration::from_secs(6),
        }
    }
}

impl BehaviourNode for FleeNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = FleeTask;

    fn build_task(&self) -> Self::Task {
        FleeTask {
            longest: timer_after(self.longest),
            safe_distance_metres: self.safe_distance_metres,
            from: None,
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<FleeNode>()
        .with_setup_observer(begin_flight)
        .with_system(flee)
        .with_finish_observer(end_flight)
        .register();
}

fn begin_flight(
    event: On<TaskAdded, TaskWorker<FleeNode>>,
    mut cmd: Commands,
    mut tasks: Query<TaskMut<FleeNode>>,
    senses: BotSenses,
) {
    let Ok(mut task) = tasks.get_mut(event.entity) else {
        return;
    };
    let actor = task.actor();
    let Some(from) = senses.target(actor) else {
        cmd.entity(event.entity).insert(TaskStatus::Failure);
        return;
    };
    task.from = Some(from);
    cmd.entity(actor).insert(Fleeing);
    cmd.trigger(BotContinuationDecisionEvent {
        combatant: actor,
        decision: BotContinuationDecision::Withdraw,
    });
    info!(?actor, ?from, "bot fleeing");
}

fn flee(
    mut cmd: Commands,
    time: Res<Time<()>>,
    mut tasks: Query<TaskMut<FleeNode>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for mut task in &mut tasks {
        let actor = task.actor();
        let entity = task.entity();
        let Some(from) = task.from else {
            continue;
        };
        task.longest.tick(time.delta());
        let safe = senses
            .distance_between(actor, from)
            .is_none_or(|distance| distance >= task.safe_distance_metres);
        if safe || task.longest.is_finished() {
            steer(&mut steering, actor, None);
            cmd.entity(entity).insert(TaskStatus::Success);
            continue;
        }
        if let Some(toward) = senses.yaw_toward(actor, from) {
            hold_facing(&mut steering, actor, toward + std::f32::consts::PI);
        }
        steer(&mut steering, actor, Some(ADVANCE));
    }
}

/// However the flight ends, finished or interrupted, the bot stops fleeing.
fn end_flight(
    event: On<TaskFinished, TaskWorker<FleeNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<FleeNode>>,
) {
    if let Ok(task) = tasks.get(event.task) {
        cmd.entity(task.actor()).try_remove::<Fleeing>();
    }
}
