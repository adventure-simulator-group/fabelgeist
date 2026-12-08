//! Changing weapons mid-fight: checking and readying what the main hand holds.

use super::*;
use crate::equipment::readiness::{ReadiedWeapon, ReadyingStalled, ReadyingWeapon};

mod is_wielding;
mod ready_weapon;

pub(super) fn register(app: &mut App) {
    is_wielding::register(app);
    ready_weapon::register(app);
}
