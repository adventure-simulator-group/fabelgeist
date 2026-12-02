//! Melee strikes a bot has seen launched at it that have not landed yet.
//!
//! Perception reports only attacks the bot can see: from in front of it and in
//! line of sight. A bot therefore never braces against a strike from behind.

use crate::{combat::PendingMeleeContact, control::perception::PerceivedThreat};

use super::*;

/// The latest strike the bot perceived coming at it. Forgotten once that
/// strike makes contact (see [`forget_landed_strikes`]).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IncomingStrike {
    pub(super) attacker: Entity,
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(remember_perceived_strike)
        .add_systems(Update, forget_landed_strikes.in_set(ControlSet::Execute));
}

/// Whether `attacker` still has a strike on its way to `defender`.
pub(super) fn strike_pending_against(
    contacts: &Query<&PendingMeleeContact>,
    attacker: Entity,
    defender: Entity,
) -> bool {
    contacts
        .get(attacker)
        .is_ok_and(|contact| contact.target == Some(defender))
}

/// A strike still on its way to the bot is not displaced by a later one the
/// bot perceives, which may be aimed at someone beside it (and is then
/// forgotten by [`forget_landed_strikes`]).
fn remember_perceived_strike(
    event: On<PerceivedThreat>,
    mut cmd: Commands,
    bots: Query<Option<&IncomingStrike>, With<Behaviour>>,
    contacts: Query<&PendingMeleeContact>,
) {
    let Ok(remembered) = bots.get(event.defender) else {
        return;
    };
    if remembered
        .is_some_and(|strike| strike_pending_against(&contacts, strike.attacker, event.defender))
    {
        return;
    }
    cmd.entity(event.defender).insert(IncomingStrike {
        attacker: event.attacker,
    });
}

/// The attack start and its perception apply together, so a remembered strike
/// without a pending contact has already landed or was turned aside.
fn forget_landed_strikes(
    mut cmd: Commands,
    bots: Query<(Entity, &IncomingStrike)>,
    contacts: Query<&PendingMeleeContact>,
) {
    for (bot, strike) in &bots {
        if !strike_pending_against(&contacts, strike.attacker, bot) {
            cmd.entity(bot).remove::<IncomingStrike>();
        }
    }
}
