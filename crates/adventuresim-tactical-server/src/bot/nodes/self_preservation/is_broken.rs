//! Condition: the bot has taken more harm than it will fight on through.

use super::*;

/// Succeeds while the bot's harm is at least `alone` when no one else on its
/// side can still fight, or at least `supported` while someone can. A
/// fighter left alone gives up far sooner than one whose companions still
/// stand; both are visible to its opponents.
///
/// Harm is the part of the incapacitation wheel that wounds and fear put
/// there: pain, blood loss, trauma and fear. Fatigue passes with a breather,
/// lost balance with a step, and the weight carried, hunger, thirst and cold
/// were there before the fight, so none of them breaks a fighter.
#[derive(Debug, Reflect, Clone, Copy)]
pub struct IsBrokenNode {
    pub alone: f32,
    pub supported: f32,
}

impl Default for IsBrokenNode {
    fn default() -> Self {
        Self {
            alone: 0.5,
            supported: 0.85,
        }
    }
}

/// The wounds-and-fear part of `condition`'s incapacitation wheel.
fn harm(condition: &TacticalCombatState) -> f32 {
    let passing = condition.fatigue
        + condition.imbalance
        + condition.encumbrance
        + condition.starting_hunger
        + condition.starting_thirst
        + condition.starting_thermal;
    (condition.incapacitation - passing).max(0.0)
}

/// Task for [`IsBrokenNode`].
#[derive(Debug, Default, Reflect)]
pub struct IsBrokenTask {
    alone: f32,
    supported: f32,
}

impl BehaviourNode for IsBrokenNode {
    type Info<'a> = LeafNodeInfo<'a>;
    type Task = IsBrokenTask;

    fn build_task(&self) -> Self::Task {
        IsBrokenTask {
            alone: self.alone,
            supported: self.supported,
        }
    }
}

pub(super) fn register(app: &mut App) {
    app.add_behaviour_node::<IsBrokenNode>()
        .with_setup_observer(check_broken)
        .register();
}

fn check_broken(
    event: On<TaskAdded, TaskWorker<IsBrokenNode>>,
    mut cmd: Commands,
    tasks: Query<TaskRef<IsBrokenNode>>,
    senses: BotSenses,
) {
    let Ok(task) = tasks.get(event.entity) else {
        return;
    };
    let actor = task.actor();
    let threshold = if senses.fighting_allies(actor) == 0 {
        task.alone
    } else {
        task.supported
    };
    let broken = senses
        .condition(actor)
        .is_some_and(|condition| harm(condition) >= threshold);
    cmd.entity(event.entity).insert(status_for(broken));
}
