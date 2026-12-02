//! Sidestepping around the target before striking.

use super::*;

/// Sidesteps around the target, keeping measure, until a strike from here
/// would carry at least `goal` flanking (see `flanking_from_dir`: zero head on,
/// one from 135 degrees around) or `duration` passes. Succeeds at once when
/// the bot already stands that far around.
///
/// The bot circles away from an ally engaging the same target, so the two
/// close on it from opposite sides; alone, it circles toward whichever side
/// it already favours. The target can always turn to face it again, which is
/// why the attempt is bounded.
///
/// Fails if an opponent's strike is incoming, the target is gone, or it moves
/// out of striking reach.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct FlankTargetNode {
    pub duration: Duration,
    pub goal: f32,
}

/// Task for [`FlankTargetNode`].
#[derive(Debug, Default, Reflect)]
pub struct FlankTargetTask {
    remaining: Timer,
    goal: f32,
    /// Chosen when the attempt starts, so the bot does not dither.
    orbit: Option<Orbit>,
}

/// What a flank attempt does this frame.
enum FlankProgress {
    Circling(Vec2),
    Reached,
    Interrupted,
}

impl Default for FlankTargetNode {
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(1),
            goal: 0.25,
        }
    }
}

impl BehaviourNode for FlankTargetNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = FlankTargetTask;

    fn build_task(&self) -> Self::Task {
        FlankTargetTask {
            remaining: timer_after(self.duration),
            goal: self.goal,
            orbit: None,
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<FlankTargetNode>()
        .with_setup_observer(begin_flank)
        .with_system(flank)
        .register();
}

fn begin_flank(
    event: On<TaskAdded, TaskWorker<FlankTargetNode>>,
    mut cmd: Commands,
    mut tasks: Query<TaskMut<FlankTargetNode>>,
    senses: BotSenses,
    mut random: ResMut<CombatRandom>,
    mut steering: SteeringQuery,
) {
    let Ok(mut task) = tasks.get_mut(event.entity) else {
        return;
    };
    let actor = task.actor();
    task.orbit = choose_orbit(&senses, actor, &mut random);
    let status = match flank_progress(&senses, actor, &task) {
        FlankProgress::Circling(intent) => {
            steer(&mut steering, actor, Some(intent));
            return;
        }
        FlankProgress::Reached => TaskStatus::Success,
        FlankProgress::Interrupted => TaskStatus::Failure,
    };
    steer(&mut steering, actor, None);
    cmd.entity(event.entity).insert(status);
}

fn flank(
    mut cmd: Commands,
    time: Res<Time<()>>,
    mut tasks: Query<TaskMut<FlankTargetNode>>,
    senses: BotSenses,
    mut steering: SteeringQuery,
) {
    for mut task in &mut tasks {
        let actor = task.actor();
        let entity = task.entity();
        task.remaining.tick(time.delta());
        let status = match flank_progress(&senses, actor, &task) {
            FlankProgress::Circling(_) if task.remaining.is_finished() => TaskStatus::Success,
            FlankProgress::Circling(intent) => {
                steer(&mut steering, actor, Some(intent));
                continue;
            }
            FlankProgress::Reached => TaskStatus::Success,
            FlankProgress::Interrupted => TaskStatus::Failure,
        };
        steer(&mut steering, actor, None);
        cmd.entity(entity).insert(status);
    }
}

/// Away from an ally on the same target, otherwise further around the side
/// the bot already stands on; a coin flip when it stands dead ahead.
fn choose_orbit(senses: &BotSenses, actor: Entity, random: &mut CombatRandom) -> Option<Orbit> {
    let target = senses.target(actor)?;
    let position = senses.flank_position(actor, target)?;
    let preferred = senses
        .ally_engaging(actor, target)
        .and_then(|ally| position.orbit_away_from(ally))
        .or_else(|| position.widening_orbit());
    Some(preferred.unwrap_or_else(|| {
        if random.coin_flip() {
            Orbit::Positive
        } else {
            Orbit::Negative
        }
    }))
}

fn flank_progress(senses: &BotSenses, actor: Entity, task: &FlankTargetTask) -> FlankProgress {
    if senses.incoming_strike(actor).is_some() {
        return FlankProgress::Interrupted;
    }
    let Some(target) = senses.target(actor) else {
        return FlankProgress::Interrupted;
    };
    let reachable = senses
        .engagement(actor)
        .is_some_and(|engagement| engagement.melee_target_reachable());
    let (Some(orbit), Some(position), Some(yaw), true) = (
        task.orbit,
        senses.flank_position(actor, target),
        senses.facing_yaw(actor),
        reachable,
    ) else {
        return FlankProgress::Interrupted;
    };
    if position.flanking() >= task.goal {
        FlankProgress::Reached
    } else {
        FlankProgress::Circling(position.orbit_intent(orbit, yaw))
    }
}
