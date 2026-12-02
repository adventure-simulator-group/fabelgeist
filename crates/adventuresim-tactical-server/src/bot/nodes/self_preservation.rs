//! Self-preservation: reading the bot's own condition, catching its breath,
//! and running from a fight it can no longer win.
//!
//! Every decision here reads the bot's incapacitation wheel, which its
//! opponents see, so a bot backing off or fleeing is legible from its wheel.

use super::*;

mod catch_breath;
mod flee;
mod is_broken;
mod is_winded;

pub(super) fn register(app: &mut App) {
    catch_breath::register(app);
    flee::register(app);
    is_broken::register(app);
    is_winded::register(app);
}
