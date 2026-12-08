//! Self-preservation: reading the bot's own condition, catching its breath,
//! falling back behind allies, and running from a fight it can no longer win.
//!
//! Resting and fleeing read the bot's incapacitation wheel, which its
//! opponents see, so a bot backing off or fleeing is legible from its wheel.

use super::*;

mod catch_breath;
mod fall_back_to_allies;
mod flee;
mod is_broken;
mod is_winded;

pub(super) fn register(app: &mut App) {
    catch_breath::register(app);
    fall_back_to_allies::register(app);
    flee::register(app);
    is_broken::register(app);
    is_winded::register(app);
}
