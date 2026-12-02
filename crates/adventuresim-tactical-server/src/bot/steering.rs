//! What the tree asks the bot's body to do this frame.
//!
//! `kisya_edbt` runs trees in `Update` without exposing a system set, so the
//! nodes cannot be ordered inside [`ControlSet`]. Nodes therefore write their
//! requests here, and [`apply_bot_steering`] applies them in
//! `ControlSet::Execute`, after behaviour decisions and before navigation
//! turns a permitted advance into a route.

use crate::control::{AgentState, ControlSet, ThreatMemory};

use super::*;

/// The movement, facing, and guard the bot's tree currently requests.
#[derive(Component, Debug, Default)]
pub(crate) struct BotSteering {
    /// Movement intent relative to facing. Held until a node changes it.
    pub(super) movement: Option<Vec2>,
    /// Facing to turn to. Applied once.
    pub(super) yaw: Option<f32>,
    /// Facing that overrides `yaw` in the same frame: squaring up to an
    /// incoming strike, or turning away to flee. Applied once.
    pub(super) held_yaw: Option<f32>,
    /// Guard the bot keeps while able to fight. Held until a node changes it.
    pub(super) guard: Option<GuardStance>,
}

/// A bot running from the fight. It sprints with its guard lowered, and
/// navigation leaves its movement alone instead of routing it back toward its
/// target.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Fleeing;

/// A bot running back behind an ally to be screened from its target. It
/// sprints with its guard lowered, and navigation leaves its movement alone
/// instead of routing it back toward its target.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct FallingBack;

/// A bot catching its breath. It stands with its guard lowered, so its rest is
/// visible.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct Resting;

/// Fatigue a bot was left with after its last rest. It rests again only once
/// it has tired noticeably beyond this, so that a slow recovery does not keep
/// it standing off for good.
#[derive(Component, Debug, Default, Clone, Copy)]
pub(crate) struct BreathCaught {
    pub(super) fatigue: f32,
}

/// When a bot holds its weapon guard raised.
#[derive(Debug, Default, Reflect, Clone, Copy, PartialEq, Eq)]
pub enum GuardStance {
    /// Whenever it is able to fight.
    #[default]
    Always,
    /// While it has a target within closing distance, remembers an attack,
    /// or is attacking or blocking. A bot running in from further away, or
    /// resting, keeps it lowered.
    WhileEngaged,
}

/// Beyond this distance from its target, in metres, a bot jogs to close in
/// with its guard lowered, as a player would; within it, it walks in guard.
/// Only a fleeing bot sprints.
const CLOSING_DISTANCE_METRES: f32 = 4.0;

pub(super) fn plugin(app: &mut App) {
    app.register_required_components::<Behaviour, BotSteering>()
        .register_required_components::<Behaviour, MovementPace>()
        .add_systems(Update, apply_bot_steering.in_set(ControlSet::Execute));
}

type SteeredBots<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut BotSteering,
        &'static mut AuthoritativeMovementIntent,
        &'static mut CharacterLook,
        &'static mut SkeletonState,
        &'static mut MovementPace,
        &'static Transform,
        &'static TacticalCombatState,
        Option<&'static AgentState>,
        Option<&'static ThreatMemory>,
        Has<Fleeing>,
        Has<FallingBack>,
        Has<Resting>,
        Has<IncomingStrike>,
    ),
>;

fn apply_bot_steering(mut bots: SteeredBots, positions: Query<&Transform>) {
    for (
        mut steering,
        mut movement,
        mut look,
        mut skeleton,
        mut pace,
        transform,
        state,
        agent,
        memory,
        fleeing,
        falling_back,
        resting,
        threatened,
    ) in &mut bots
    {
        movement.0 = steering.movement;
        let requested_yaw = steering.yaw.take();
        if let Some(yaw) = steering.held_yaw.take().or(requested_yaw) {
            look.yaw = yaw;
        }
        let acting = matches!(
            skeleton.action_kind(),
            SkeletonAction::Attack | SkeletonAction::Block
        );
        // A strike on its way overrides closing in: the guard stays up.
        let running = fleeing || falling_back;
        let closing = running
            || !acting
                && !threatened
                && agent
                    .and_then(AgentState::target)
                    .and_then(|target| positions.get(target).ok())
                    .is_some_and(|target| {
                        target.translation.distance(transform.translation) > CLOSING_DISTANCE_METRES
                    });
        let next_pace = if running {
            MovementPace::Sprint
        } else if closing {
            MovementPace::Jog
        } else {
            MovementPace::Walk
        };
        if *pace != next_pace {
            *pace = next_pace;
        }
        let Some(stance) = steering.guard else {
            continue;
        };
        let engaged = match stance {
            GuardStance::Always => true,
            GuardStance::WhileEngaged => {
                !closing
                    && !resting
                    && (agent.is_some_and(|agent| agent.target().is_some())
                        || memory.is_some_and(|memory| memory.threat.is_some())
                        || acting)
            }
        };
        let guard = if engaged && !state.is_incapacitated() {
            WeaponGuardState::Raised
        } else {
            WeaponGuardState::Lowered
        };
        set_weapon_guard(&mut skeleton, guard);
    }
}
