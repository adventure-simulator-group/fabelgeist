//! Server-driven weapon changes: a bot readying its ranged weapon or the
//! sidearm sheathed at its belt.
//!
//! A bot's tree asks for a weapon with [`ReadyingWeapon`]; this module makes
//! one transfer per frame toward it through the same authoritative transfers
//! a player's equipment commands use. A ranged weapon gives up the main hand
//! by moving to an empty off hand (hand-only weapons cannot be slung), the
//! sidearm is drawn from its sheath, and the reverse puts them back.

use super::*;

/// Belt locations searched for a sheathed sidearm or an empty sheath.
const BELT_LOCATIONS: [EquipmentLocation; 4] = [
    EquipmentLocation::LeftBelt,
    EquipmentLocation::RightBelt,
    EquipmentLocation::FrontBelt,
    EquipmentLocation::BackBelt,
];

/// The weapon a combatant wants in its main hand.
#[derive(Debug, Default, Reflect, Clone, Copy, PartialEq, Eq)]
pub enum ReadiedWeapon {
    /// A bow, crossbow, or firearm.
    #[default]
    Ranged,
    /// A sheathable melee weapon.
    Sidearm,
}

/// Requests that the combatant ready a weapon in its main hand. Removed by the
/// requester once it no longer wants the change.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadyingWeapon(pub(crate) ReadiedWeapon);

/// Marks a [`ReadyingWeapon`] request that cannot make progress: no sidearm
/// to draw, nowhere to put the weapon in hand, or an occupied off hand.
/// Removed along with the request.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
#[component(immutable)]
pub(crate) struct ReadyingStalled;

/// What a combatant's hands hold, as readying sees it.
#[derive(Clone, Copy, Debug)]
struct Hands {
    /// The readying role of the main-hand item, if it has one.
    main: Option<ReadiedWeapon>,
    /// Whether anything is in the main hand.
    main_held: bool,
    /// Whether anything is in the off hand.
    off_held: bool,
}

/// One transfer toward a readied weapon.
enum ReadyingStep {
    /// Move the main-hand item to the empty off hand.
    MainToOffHand,
    /// Move the off-hand item to the empty main hand.
    OffToMainHand,
    /// Draw a sheathed sidearm into the empty main hand.
    Draw,
    /// Sheathe the main-hand sidearm.
    Sheathe,
}

impl ReadiedWeapon {
    /// The role a catalog item plays in readying, if any.
    pub(crate) fn of_item(item_id: &str) -> Option<Self> {
        match &item_catalog::definition(item_id)?.kind {
            item_catalog::ItemKind::Weapon { ranged: true, .. } => Some(Self::Ranged),
            item_catalog::ItemKind::Weapon {
                melee: true,
                carry: item_catalog::WeaponCarry::Sheathable,
                ..
            } => Some(Self::Sidearm),
            _ => None,
        }
    }

    /// The next transfer toward this weapon, given what `hands` hold, or
    /// `None` when it cannot be readied from here.
    fn next_step(self, hands: Hands) -> Option<ReadyingStep> {
        let Hands {
            main,
            main_held,
            off_held,
        } = hands;
        match (self, main) {
            (Self::Sidearm, Some(Self::Ranged)) if !off_held => Some(ReadyingStep::MainToOffHand),
            (Self::Sidearm, None) if !main_held => Some(ReadyingStep::Draw),
            (Self::Ranged, Some(Self::Sidearm)) => Some(ReadyingStep::Sheathe),
            (Self::Ranged, None) if !main_held && off_held => Some(ReadyingStep::OffToMainHand),
            _ => None,
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, ready_requested_weapons);
}

fn ready_requested_weapons(
    mut commands: Commands,
    mut actors: Query<
        (Entity, &ReadyingWeapon, &mut EquipmentActionState),
        Without<ReadyingStalled>,
    >,
    items: Query<ItemView<'_>>,
) {
    for (actor, requested, mut state) in &mut actors {
        let main = hand_item(actor, EquipmentHand::Right, &items);
        let off = hand_item(actor, EquipmentHand::Left, &items);
        let main_role = main.and_then(|item| item_role(item, &items));
        let off_role = off.and_then(|item| item_role(item, &items));
        if main_role == Some(requested.0) {
            continue;
        }
        let hands = Hands {
            main: main_role,
            main_held: main.is_some(),
            off_held: off.is_some(),
        };
        let changed = match requested.0.next_step(hands) {
            None => false,
            Some(step) => perform(&mut commands, actor, step, off_role, &items),
        };
        if changed {
            state.revision = state.revision.next();
        } else {
            commands.entity(actor).insert(ReadyingStalled);
        }
    }
}

/// Makes one readying transfer; `false` when it cannot be made.
fn perform(
    commands: &mut Commands,
    actor: Entity,
    step: ReadyingStep,
    off_role: Option<ReadiedWeapon>,
    items: &Query<ItemView<'_>>,
) -> bool {
    match step {
        ReadyingStep::MainToOffHand => transfer_hand(
            commands,
            actor,
            EquipmentHand::Right,
            EquipmentHand::Left,
            items,
        ),
        ReadyingStep::OffToMainHand => {
            off_role == Some(ReadiedWeapon::Ranged)
                && transfer_hand(
                    commands,
                    actor,
                    EquipmentHand::Left,
                    EquipmentHand::Right,
                    items,
                )
        }
        ReadyingStep::Draw => draw_sidearm(commands, actor, items),
        ReadyingStep::Sheathe => sheathe_sidearm(commands, actor, items),
    }
}

fn item_role(item: Entity, items: &Query<ItemView<'_>>) -> Option<ReadiedWeapon> {
    let (_, properties, ..) = items.get(item).ok()?;
    ReadiedWeapon::of_item(&properties.id)
}

/// Draws the first sidearm reachable at the belt into the main hand.
fn draw_sidearm(commands: &mut Commands, actor: Entity, items: &Query<ItemView<'_>>) -> bool {
    BELT_LOCATIONS.into_iter().any(|location| {
        ordered_at_location(actor, location, items)
            .iter()
            .enumerate()
            .any(|(depth, target)| {
                matches!(target, ReachableTarget::Occupied(item)
                    if item_role(*item, items) == Some(ReadiedWeapon::Sidearm))
                    && u16::try_from(depth).is_ok_and(|depth| {
                        transfer_slot(
                            commands,
                            actor,
                            EquipmentHand::Right,
                            location,
                            depth,
                            items,
                        )
                    })
            })
    })
}

/// Sheathes the main-hand sidearm in the first empty belt attachment that
/// fits it.
fn sheathe_sidearm(commands: &mut Commands, actor: Entity, items: &Query<ItemView<'_>>) -> bool {
    BELT_LOCATIONS.into_iter().any(|location| {
        ordered_at_location(actor, location, items)
            .iter()
            .enumerate()
            .any(|(depth, target)| {
                matches!(target, ReachableTarget::EmptyAttachment { .. })
                    && u16::try_from(depth).is_ok_and(|depth| {
                        transfer_slot(
                            commands,
                            actor,
                            EquipmentHand::Right,
                            location,
                            depth,
                            items,
                        )
                    })
            })
    })
}

#[cfg(test)]
mod tests;
