//! Running back behind an ally to be screened from the target.

use super::*;
use crate::bot::screen::ScreenRule;

/// Runs, guard lowered, to the nearest place `screen_metres` behind an ally
/// as seen from the target, so the ally stands between them. The place is
/// turned aside so a shot back at the target passes the ally's centre by
/// `clearance_metres`. Succeeds on arriving within `arrive_metres` of it,
/// when the target closes within `until_within_metres` anyway, or after
/// `longest`. Fails at once without a target, without an ally to hide
/// behind within `farthest_metres` of the bot, or when already screened.
///
/// Allies that cannot fight, are retreating themselves, or wield ranged
/// weapons screen no one, and a screen reached by heading within
/// `toward_target_degrees` of the target is ignored.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct FallBackToAlliesNode {
    pub screen_metres: f32,
    pub clearance_metres: f32,
    pub farthest_metres: f32,
    pub toward_target_degrees: f32,
    pub arrive_metres: f32,
    pub until_within_metres: f32,
    pub longest: Duration,
}

/// Task for [`FallBackToAlliesNode`].
#[derive(Debug, Default, Reflect)]
pub struct FallBackToAlliesTask {
    longest: Timer,
    /// The opponent fallen back from, kept if the behaviour decision drops it.
    from: Option<Entity>,
}

impl Default for FallBackToAlliesNode {
    fn default() -> Self {
        Self {
            screen_metres: 2.5,
            clearance_metres: 0.9,
            farthest_metres: 10.0,
            toward_target_degrees: 60.0,
            arrive_metres: 1.0,
            until_within_metres: 2.5,
            longest: Duration::from_secs(4),
        }
    }
}

impl FallBackToAlliesNode {
    fn screen_rule(&self) -> ScreenRule {
        ScreenRule {
            behind_metres: self.screen_metres,
            clearance_metres: self.clearance_metres,
            farthest_metres: self.farthest_metres,
            widest_heading_toward_threat_degrees: self.toward_target_degrees,
        }
    }
}

impl BehaviourNode for FallBackToAlliesNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = FallBackToAlliesTask;

    fn build_task(&self) -> Self::Task {
        FallBackToAlliesTask {
            longest: timer_after(self.longest),
            from: None,
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<FallBackToAlliesNode>()
        .with_setup_observer(begin_falling_back)
        .with_system(fall_back)
        .with_finish_observer(end_falling_back)
        .register();
}

fn begin_falling_back(
    event: On<TaskAdded, TaskWorker<FallBackToAlliesNode>>,
    mut cmd: Commands,
    mut tasks: Query<(TaskMut<FallBackToAlliesNode>, NodeRef<FallBackToAlliesNode>)>,
    senses: BotSenses,
) {
    let Ok((mut task, node)) = tasks.get_mut(event.entity) else {
        return;
    };
    let actor = task.actor();
    let screened = senses.target(actor).and_then(|from| {
        let screen = senses.screen_from(actor, from, &node.screen_rule())?;
        let distance = senses.distance_to_point(actor, screen)?;
        Some((from, distance))
    });
    let Some((from, distance)) = screened.filter(|(_, distance)| *distance > node.arrive_metres)
    else {
        cmd.entity(event.entity).insert(TaskStatus::Failure);
        return;
    };
    task.from = Some(from);
    cmd.entity(actor).insert(FallingBack);
    info!(?actor, ?from, distance, "bot falling back behind an ally");
}

fn fall_back(
    mut cmd: Commands,
    time: Res<Time<()>>,
    mut tasks: Query<(TaskMut<FallBackToAlliesNode>, NodeRef<FallBackToAlliesNode>)>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for (mut task, node) in &mut tasks {
        let actor = task.actor();
        let entity = task.entity();
        let Some(from) = task.from else {
            continue;
        };
        task.longest.tick(time.delta());
        let pressed = senses
            .distance_between(actor, from)
            .is_some_and(|distance| distance <= node.until_within_metres);
        if pressed || task.longest.is_finished() {
            cmd.entity(entity).insert(TaskStatus::Success);
            continue;
        }
        let Some(screen) = senses.screen_from(actor, from, &node.screen_rule()) else {
            cmd.entity(entity).insert(TaskStatus::Failure);
            continue;
        };
        if senses
            .distance_to_point(actor, screen)
            .is_none_or(|distance| distance <= node.arrive_metres)
        {
            cmd.entity(entity).insert(TaskStatus::Success);
            continue;
        }
        if let Some(toward) = senses.yaw_toward_point(actor, screen) {
            hold_facing(&mut steering, actor, toward);
        }
        steer(&mut steering, actor, Some(ADVANCE));
    }
}

/// However falling back ends, the bot stops running and faces the fight
/// again.
fn end_falling_back(
    event: On<TaskFinished, TaskWorker<FallBackToAlliesNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<FallBackToAlliesNode>>,
    mut steering: SteeringQuery,
) {
    if let Ok(task) = tasks.get(event.task) {
        steer(&mut steering, task.actor(), None);
        cmd.entity(task.actor()).try_remove::<FallingBack>();
    }
}
