//! Melee attack decisions: guarding against and blocking incoming strikes,
//! circling to the target's flank, striking, closing to striking measure, and
//! withdrawing when the bot cannot strike.

use super::*;

mod block_incoming_strike;
mod can_start_melee_strike;
mod flank_target;
mod guard_against_incoming_strike;
mod hold_guard;
mod is_strike_incoming;
mod melee_strike;
mod melee_strike_unavailable;
mod recognizes_incoming_strike;
mod step_to_melee_measure;
mod withdraw;
mod yield_combat;

pub(super) fn register(app: &mut App) {
    block_incoming_strike::register(app);
    can_start_melee_strike::register(app);
    flank_target::register(app);
    guard_against_incoming_strike::register(app);
    hold_guard::register(app);
    is_strike_incoming::register(app);
    melee_strike::register(app);
    melee_strike_unavailable::register(app);
    recognizes_incoming_strike::register(app);
    step_to_melee_measure::register(app);
    withdraw::register(app);
    yield_combat::register(app);
}
