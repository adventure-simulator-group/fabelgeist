//! Condition: the bot is winded.

use super::*;

/// Succeeds while the bot's fatigue (the black segment of its
/// incapacitation wheel) is at least `at_least`, and has risen at least
/// `since_rest` above what it was left with after its last rest (see
/// [`CatchBreathNode`](super::catch_breath::CatchBreathNode)). A bot that
/// has not rested yet counts from zero.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct IsWindedNode {
    pub at_least: f32,
    pub since_rest: f32,
}

impl Default for IsWindedNode {
    fn default() -> Self {
        Self {
            at_least: 0.4,
            since_rest: 0.15,
        }
    }
}

/// Task for [`IsWindedNode`].
#[derive(Debug, Default, Reflect)]
pub struct IsWindedTask {
    at_least: f32,
    since_rest: f32,
}

impl BehaviourNode for IsWindedNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = IsWindedTask;

    fn build_task(&self) -> Self::Task {
        IsWindedTask {
            at_least: self.at_least,
            since_rest: self.since_rest,
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<IsWindedNode>()
        .with_setup_observer(check_winded)
        .register();
}

fn check_winded(
    event: On<TaskAdded, TaskWorker<IsWindedNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<IsWindedNode>>,
    senses: BotSenses,
    rests: Query<&BreathCaught>,
) {
    let Ok(task) = tasks.get(event.entity) else {
        return;
    };
    let actor = task.actor();
    let after_rest = rests.get(actor).map_or(0.0, |rested| rested.fatigue);
    let winded = senses.condition(actor).is_some_and(|condition| {
        condition.fatigue >= task.at_least && condition.fatigue >= after_rest + task.since_rest
    });
    cmd.entity(event.entity).insert(status_for(winded));
}
