//! Physical carry-kit assembly: a belt with hip sheaths for a generated
//! character's sidearms, or for the sidearms a development roster names.

use super::*;
use adventuresim_core::item_references::{
    BELT_ID, BLADE_ATTACHMENT_POINT_ID, BLADE_SHEATH_ID, HAFT_LOOP_ID, WEAPON_CARRY_HIP_PLACEMENTS,
    WORN_PLACEMENT_ID,
};

/// Adds the physical carry kit implied by a generated loadout. A suitable
/// weapon already authored in a hand stays there; a suitable sidearm that was
/// not initially equipped is placed inside the generated sheath.
pub(super) fn provision_generated_weapon_carry(
    ctx: &ReducerContext,
    character_id: u64,
) -> Result<(), String> {
    let sheathable: Vec<_> = ctx
        .db
        .inventory_item()
        .character_id()
        .filter(character_id)
        .filter(|inventory| {
            adventuresim_core::item_catalog::is_sheathable_weapon(&inventory.item_id)
        })
        .collect();
    if sheathable.is_empty() {
        return Ok(());
    }
    if sheathable.len() > 2 {
        return Err(format!(
            "Generated loadout has {} sheathable weapons but the authored belt kit carries at most two",
            sheathable.len()
        ));
    }

    let belt =
        add_inventory_item(ctx, character_id, BELT_ID, 1).ok_or("Could not add generated belt")?;
    wear_belt(ctx, character_id, belt)?;
    for (weapon, hip) in sheathable.iter().zip(WEAPON_CARRY_HIP_PLACEMENTS) {
        sheathe_at_hip(ctx, character_id, belt, weapon, hip)?;
    }
    Ok(())
}

/// Wears a belt, reusing an unworn one the character already owns, and
/// sheathes each named weapon at a hip, reusing unequipped copies. Used by
/// development rosters after their wearables were replaced.
pub(crate) fn sheathe_development_sidearms(
    ctx: &ReducerContext,
    character_id: u64,
    weapon_ids: &[&str],
) -> Result<(), String> {
    if weapon_ids.is_empty() {
        return Ok(());
    }
    if weapon_ids.len() > WEAPON_CARRY_HIP_PLACEMENTS.len() {
        return Err(format!(
            "The belt kit carries at most {} sheathed weapons",
            WEAPON_CARRY_HIP_PLACEMENTS.len()
        ));
    }
    let belt = match unequipped_inventory_item(ctx, character_id, BELT_ID, &[]) {
        Some(belt) => belt.id,
        None => add_inventory_item(ctx, character_id, BELT_ID, 1)
            .ok_or("Could not add development belt")?,
    };
    wear_belt(ctx, character_id, belt)?;
    let mut sheathed = Vec::with_capacity(weapon_ids.len());
    for (weapon_id, hip) in weapon_ids.iter().zip(WEAPON_CARRY_HIP_PLACEMENTS) {
        let weapon = match unequipped_inventory_item(ctx, character_id, weapon_id, &sheathed) {
            Some(weapon) => weapon,
            None => {
                let id = add_inventory_item(ctx, character_id, weapon_id, 1)
                    .ok_or_else(|| format!("Could not add development sidearm {weapon_id}"))?;
                ctx.db
                    .inventory_item()
                    .id()
                    .find(id)
                    .ok_or("Development sidearm disappeared")?
            }
        };
        sheathed.push(weapon.id);
        sheathe_at_hip(ctx, character_id, belt, &weapon, hip)?;
    }
    Ok(())
}

fn wear_belt(ctx: &ReducerContext, character_id: u64, belt: u64) -> Result<(), String> {
    let belt_placement = authored_placement_index(ctx, BELT_ID, WORN_PLACEMENT_ID)?;
    equip_equipment_internal(
        ctx,
        character_id,
        belt,
        belt_placement,
        Vec::new(),
        false,
        false,
    )
}

/// Fits a holder to `weapon`, hangs it from `belt` at `hip`, and puts the
/// weapon in it unless the weapon is already equipped (held in a hand).
fn sheathe_at_hip(
    ctx: &ReducerContext,
    character_id: u64,
    belt: u64,
    weapon: &crate::item::InventoryItem,
    hip: &str,
) -> Result<(), String> {
    let holder_id = match adventuresim_weapon_model::recommended_holder(&weapon.item_id) {
        Some(adventuresim_weapon_model::WeaponHolderKind::BladeSheath) => BLADE_SHEATH_ID,
        Some(adventuresim_weapon_model::WeaponHolderKind::HaftLoop) => HAFT_LOOP_ID,
        None => {
            return Err(format!(
                "Sheathable weapon {} has no procedural holder",
                weapon.item_id
            ));
        }
    };
    let holder = add_inventory_item(ctx, character_id, holder_id, 1)
        .ok_or_else(|| format!("Could not add generated {holder_id}"))?;
    crate::weapon_instance::fit_personal_holder(ctx, character_id, holder, weapon.id)?;
    let holder_placement = authored_placement_index(ctx, holder_id, hip)?;
    equip_equipment_internal(
        ctx,
        character_id,
        holder,
        holder_placement,
        vec![EquipmentAttachmentTargetSelection {
            requirement_index: 0,
            parent_inventory_item_id: belt,
            attachment_point_id: hip.into(),
        }],
        false,
        false,
    )?;
    place_unheld_weapon_in_sheath(ctx, character_id, weapon, holder)
}

/// An inventory item of `item_id` that is not equipped and not in `excluded`.
fn unequipped_inventory_item(
    ctx: &ReducerContext,
    character_id: u64,
    item_id: &str,
    excluded: &[u64],
) -> Option<crate::item::InventoryItem> {
    ctx.db
        .inventory_item()
        .character_and_item_id()
        .filter((character_id, item_id))
        .find(|item| {
            !excluded.contains(&item.id)
                && ctx
                    .db
                    .character_equipped_item()
                    .inventory_item_id()
                    .find(item.id)
                    .is_none()
        })
}

pub(super) fn select_sheath_compatible_parent_placement(
    placements: &[crate::item::PersistedEquipmentPlacement],
) -> Option<u16> {
    placements
        .iter()
        .position(|placement| {
            placement.parents.len() == 1
                && placement.parents[0].channel == EquipmentChannel::Containment
                && placement.parents[0].order == 0
        })
        .and_then(|index| u16::try_from(index).ok())
}

fn place_unheld_weapon_in_sheath(
    ctx: &ReducerContext,
    character_id: u64,
    weapon: &crate::item::InventoryItem,
    sheath: u64,
) -> Result<(), String> {
    if ctx
        .db
        .character_equipped_item()
        .inventory_item_id()
        .find(weapon.id)
        .is_some()
    {
        return Ok(());
    }
    let placement = sheath_compatible_parent_placement_index(ctx, &weapon.item_id)?;
    equip_equipment_internal(
        ctx,
        character_id,
        weapon.id,
        placement,
        vec![EquipmentAttachmentTargetSelection {
            requirement_index: 0,
            parent_inventory_item_id: sheath,
            attachment_point_id: BLADE_ATTACHMENT_POINT_ID.into(),
        }],
        false,
        false,
    )
}

fn authored_placement_index(
    ctx: &ReducerContext,
    item_id: &str,
    placement_id: &str,
) -> Result<u16, String> {
    let definition = ctx
        .db
        .item()
        .id()
        .find(item_id.to_owned())
        .ok_or_else(|| format!("Generated carry kit item {item_id} is missing"))?;
    definition
        .equipment_placements
        .iter()
        .position(|placement| placement.id == placement_id)
        .and_then(|index| u16::try_from(index).ok())
        .ok_or_else(|| format!("{item_id} lacks authored placement {placement_id}"))
}

fn sheath_compatible_parent_placement_index(
    ctx: &ReducerContext,
    item_id: &str,
) -> Result<u16, String> {
    let definition = ctx
        .db
        .item()
        .id()
        .find(item_id.to_owned())
        .ok_or_else(|| format!("Generated sidearm {item_id} is missing"))?;
    select_sheath_compatible_parent_placement(&definition.equipment_placements).ok_or_else(|| {
        format!("Sheathable sidearm {item_id} lacks a single containment parent placement")
    })
}

pub(super) fn require_weapon_carry_placement(
    item_id: &str,
    placement: &crate::item::PersistedEquipmentPlacement,
) -> Result<(), String> {
    match adventuresim_core::item_catalog::weapon_carry(item_id) {
        Some(adventuresim_core::item_catalog::WeaponCarry::HandOnly)
            if !hand_only_placement_is_held_root(placement) =>
        {
            return Err(format!(
                "Can't equip hand-only weapon {} anywhere except one held left/right hand root",
                item_id
            ));
        }
        Some(adventuresim_core::item_catalog::WeaponCarry::Sheathable) => {}
        _ if !placement.parents.is_empty() => {
            return Err(format!(
                "Can't attach weapon {} without an authored sheathable carry contract",
                item_id
            ));
        }
        _ => {}
    }
    Ok(())
}
