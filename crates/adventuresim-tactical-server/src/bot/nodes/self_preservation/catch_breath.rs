//! Standing off to let fatigue recover.

use super::*;

/// How far, in metres, a winded bot backs off from its target before it
/// rests.
const REST_DISTANCE_METRES: f32 = 4.0;
/// How close, in metres, the target may come before a resting bot breaks off
/// its rest to fight. Closer than [`REST_DISTANCE_METRES`], so a target that
/// merely holds its ground does not end the rest at once.
const PRESSED_DISTANCE_METRES: f32 = 2.5;

/// Backs away from the target until it is a few metres off or `back_off`
/// passes, then rests: stands still with its guard visibly lowered for
/// `rest`, and succeeds. Fatigue only recovers while a character stands
/// still and does nothing else, so a winded bot gives ground first.
///
/// The rest ends early, and the node succeeds, once the target closes in again
/// or an opponent's strike is incoming, so the tree can turn to defend. Either way the bot records the fatigue it was left with (see
/// [`IsWindedNode`](super::is_winded::IsWindedNode)'s `since_rest`)
/// and returns to the fight.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct CatchBreathNode {
    pub back_off: Duration,
    pub rest: Duration,
}

/// Task for [`CatchBreathNode`].
#[derive(Debug, Default, Reflect)]
pub struct CatchBreathTask {
    back_off: Timer,
    rest: Timer,
}

impl Default for CatchBreathNode {
    fn default() -> Self {
        Self {
            back_off: Duration::from_millis(2500),
            rest: Duration::from_secs(4),
        }
    }
}

impl BehaviourNode for CatchBreathNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = CatchBreathTask;

    fn build_task(&self) -> Self::Task {
        CatchBreathTask {
            back_off: timer_after(self.back_off),
            rest: timer_after(self.rest),
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<CatchBreathNode>()
        .with_system(catch_breath)
        .with_finish_observer(end_rest)
        .register();
}

fn catch_breath(
    mut cmd: Commands,
    time: Res<Time<()>>,
    mut tasks: Query<TaskMut<CatchBreathNode>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for mut task in &mut tasks {
        let actor = task.actor();
        let entity = task.entity();
        if senses.incoming_strike(actor).is_some() {
            steer(&mut steering, actor, None);
            cmd.entity(entity).insert(TaskStatus::Success);
            continue;
        }
        let target_distance = senses
            .target(actor)
            .and_then(|target| senses.distance_between(actor, target));
        if !task.back_off.is_finished() {
            task.back_off.tick(time.delta());
            let clear = target_distance.is_none_or(|distance| distance >= REST_DISTANCE_METRES);
            if !clear && !task.back_off.is_finished() {
                steer(&mut steering, actor, Some(RETREAT));
                continue;
            }
            // Backed off far enough, or for as long as it may: rest now.
            let elapsed = task.back_off.duration();
            task.back_off.set_elapsed(elapsed);
            cmd.entity(actor).insert(Resting);
            info!(?actor, "bot resting");
        }
        task.rest.tick(time.delta());
        steer(&mut steering, actor, None);
        let pressed = target_distance.is_some_and(|distance| distance < PRESSED_DISTANCE_METRES);
        if task.rest.is_finished() || pressed {
            cmd.entity(entity).insert(TaskStatus::Success);
        }
    }
}

/// However the rest ends, the bot raises its guard again and remembers the
/// fatigue it rested to.
fn end_rest(
    event: On<TaskFinished, TaskWorker<CatchBreathNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<CatchBreathNode>>,
    senses: BotSenses,
) {
    let Ok(task) = tasks.get(event.task) else {
        return;
    };
    let actor = task.actor();
    let fatigue = senses
        .condition(actor)
        .map_or(0.0, |condition| condition.fatigue);
    info!(?actor, fatigue, "bot back from rest");
    if let Ok(mut bot) = cmd.get_entity(actor) {
        bot.try_remove::<Resting>();
        bot.try_insert(BreathCaught { fatigue });
    }
}
