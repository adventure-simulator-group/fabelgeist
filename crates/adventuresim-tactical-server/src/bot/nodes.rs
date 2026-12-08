//! Game-specific behaviour-tree nodes for server-controlled combatants.
//!
//! Condition nodes decide as soon as their task starts. Action nodes either
//! finish at once or work every frame until they are done; a parent that
//! finishes first interrupts them. Every node acts on the bot that runs the
//! tree (the task's actor).
//!
//! - [`capability`]: open-ended behaviours that run alongside everything else.
//! - [`engagement`]: choosing, tracking, and assessing an opponent.
//! - [`ranged`] and [`melee`]: the attack decisions and attacks themselves.
//! - [`weapon`]: changing weapons mid-fight.
//! - [`self_preservation`]: resting, fleeing, and falling back behind allies.

use std::time::Duration;

use super::offense::{
    ADVANCE, InitiativeLost, Orbit, RETREAT, below_preferred_long_weapon_measure,
    committed_threat_recognition_probability, initiative_delay_seconds, ranged_standoff_movement,
};
use super::senses::{BotSenses, StrikePlan, strike_is_incoming};
use super::steering::{BotSteering, GuardStance};
use super::*;

mod capability;
mod engagement;
mod fallback;
mod melee;
mod ranged;
mod self_preservation;
mod weapon;

type SteeringQuery<'w, 's> = Query<'w, 's, &'static mut BotSteering>;

pub(super) struct BotNodesPlugin;

impl Plugin for BotNodesPlugin {
    fn build(&self, app: &mut App) {
        fallback::register(app);
        capability::register(app);
        engagement::register(app);
        ranged::register(app);
        melee::register(app);
        self_preservation::register(app);
        weapon::register(app);
    }
}

/// Finishes a condition: success when it holds.
fn status_for(holds: bool) -> TaskStatus {
    if holds {
        TaskStatus::Success
    } else {
        TaskStatus::Failure
    }
}

/// Requests a movement intent, relative to the bot's facing.
fn steer(steering: &mut SteeringQuery, actor: Entity, intent: Option<Vec2>) {
    if let Ok(mut steering) = steering.get_mut(actor) {
        steering.movement = intent;
    }
}

/// Requests a turn to `yaw`.
fn face(steering: &mut SteeringQuery, actor: Entity, yaw: f32) {
    if let Ok(mut steering) = steering.get_mut(actor) {
        steering.yaw = Some(yaw);
    }
}

/// Requests a turn to `yaw` that overrides any other facing request this
/// frame.
fn hold_facing(steering: &mut SteeringQuery, actor: Entity, yaw: f32) {
    if let Ok(mut steering) = steering.get_mut(actor) {
        steering.held_yaw = Some(yaw);
    }
}

/// A one-shot timer that finishes after `duration`.
fn timer_after(duration: Duration) -> Timer {
    Timer::new(duration, TimerMode::Once)
}
