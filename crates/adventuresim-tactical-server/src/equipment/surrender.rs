//! A combatant that yields drops its weapon and shield.

use super::*;

/// A combatant that gives up the fight lets go of what it holds, so the
/// surrender is visible: its weapon and shield fall in front of it.
pub(super) fn release_held_items_on_yield(
    yielded: On<Add, crate::bot::CombatantYielded>,
    mut commands: Commands,
    players: Query<(&Transform, &CharacterLook), With<Player>>,
    items: Query<ItemView<'_>>,
    spatial: SpatialQuery,
    mut action_states: Query<&mut EquipmentActionState>,
) {
    let actor = yielded.entity;
    let mut released = false;
    for hand in [EquipmentHand::Right, EquipmentHand::Left] {
        released |= drop_hand(&mut commands, actor, hand, &players, &items, &spatial);
    }
    if released && let Ok(mut state) = action_states.get_mut(actor) {
        state.revision = state.revision.next();
    }
}
