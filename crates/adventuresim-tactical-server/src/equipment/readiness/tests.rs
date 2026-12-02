use bevy::ecs::system::RunSystemOnce;

use super::*;

/// The archer's kit: a self bow in the main hand and a messer sheathed in a
/// scabbard hanging from the left of a worn belt.
struct ArcherKit {
    actor: Entity,
    bow: Entity,
    scabbard: Entity,
    messer: Entity,
}

impl ArcherKit {
    fn spawn(world: &mut World) -> Self {
        let actor = world.spawn(EquipmentActionState::default()).id();
        let belt = spawn_item(
            world,
            actor,
            "belt",
            placement_topology("belt", EquipmentLocation::LeftBelt).unwrap(),
        );
        let scabbard = attach(
            world,
            actor,
            "scabbard",
            ReachableTarget::EmptyAttachment {
                parent: belt,
                attachment_point_id: "left".into(),
                channel: EquipmentChannel::Mount,
                capacity_index: 0,
            },
        );
        let messer = attach(
            world,
            actor,
            "messer",
            ReachableTarget::EmptyAttachment {
                parent: scabbard,
                attachment_point_id: "blade".into(),
                channel: EquipmentChannel::Containment,
                capacity_index: 0,
            },
        );
        let bow = spawn_item(
            world,
            actor,
            "self_bow",
            hand_topology(EquipmentHand::Right),
        );
        world.entity_mut(bow).insert(EquipmentHand::Right.slot());
        Self {
            actor,
            bow,
            scabbard,
            messer,
        }
    }

    fn in_hand(&self, world: &mut World, hand: EquipmentHand) -> Option<Entity> {
        let actor = self.actor;
        world
            .run_system_once(move |items: Query<ItemView<'_>>| hand_item(actor, hand, &items))
            .unwrap()
    }

    fn sheathed(&self, world: &World) -> bool {
        world
            .get::<EquipmentTopology>(self.messer)
            .unwrap()
            .occupancies
            .iter()
            .any(|occupancy| {
                matches!(&occupancy.anchor, TacticalEquipmentAnchor::ItemAttachment { parent, .. }
                    if *parent == self.scabbard)
            })
    }

    fn revision(&self, world: &World) -> EquipmentRevision {
        world
            .get::<EquipmentActionState>(self.actor)
            .unwrap()
            .revision
    }
}

fn spawn_item(world: &mut World, actor: Entity, id: &str, topology: EquipmentTopology) -> Entity {
    world
        .spawn((
            ItemProperties {
                id: id.into(),
                weight: 1.0,
            },
            ItemOf(actor),
            topology,
            Transform::default(),
        ))
        .id()
}

fn attach(world: &mut World, actor: Entity, id: &'static str, target: ReachableTarget) -> Entity {
    let topology = world
        .run_system_once(move |items: Query<ItemView<'_>>| {
            attachment_topology(id, &target, actor, &items)
        })
        .unwrap()
        .unwrap_or_else(|| panic!("{id} attaches"));
    spawn_item(world, actor, id, topology)
}

/// Runs readying until it makes no further transfer, returning how many it
/// made.
fn ready_until_settled(world: &mut World) -> usize {
    const MOST_TRANSFERS: usize = 4;
    for transfers in 0..=MOST_TRANSFERS {
        let before: Vec<_> = world
            .query::<&EquipmentActionState>()
            .iter(world)
            .map(|state| state.revision)
            .collect();
        world.run_system_once(ready_requested_weapons).unwrap();
        let after: Vec<_> = world
            .query::<&EquipmentActionState>()
            .iter(world)
            .map(|state| state.revision)
            .collect();
        if before == after {
            return transfers;
        }
    }
    panic!("readying kept transferring");
}

#[test]
fn drawing_the_sidearm_moves_the_bow_to_the_off_hand_and_readying_the_bow_sheathes_it() {
    let mut world = World::new();
    let kit = ArcherKit::spawn(&mut world);
    assert!(kit.sheathed(&world));
    let unchanged = kit.revision(&world);

    world
        .entity_mut(kit.actor)
        .insert(ReadyingWeapon(ReadiedWeapon::Sidearm));
    assert_eq!(ready_until_settled(&mut world), 2);
    assert_eq!(
        kit.in_hand(&mut world, EquipmentHand::Right),
        Some(kit.messer)
    );
    assert_eq!(kit.in_hand(&mut world, EquipmentHand::Left), Some(kit.bow));
    assert!(!kit.sheathed(&world));
    assert_ne!(kit.revision(&world), unchanged);

    world
        .entity_mut(kit.actor)
        .insert(ReadyingWeapon(ReadiedWeapon::Ranged));
    assert_eq!(ready_until_settled(&mut world), 2);
    assert_eq!(kit.in_hand(&mut world, EquipmentHand::Right), Some(kit.bow));
    assert_eq!(kit.in_hand(&mut world, EquipmentHand::Left), None);
    assert!(kit.sheathed(&world));
}

#[test]
fn readying_the_weapon_already_in_hand_changes_nothing() {
    let mut world = World::new();
    let kit = ArcherKit::spawn(&mut world);
    world
        .entity_mut(kit.actor)
        .insert(ReadyingWeapon(ReadiedWeapon::Ranged));
    assert_eq!(ready_until_settled(&mut world), 0);
    assert_eq!(kit.in_hand(&mut world, EquipmentHand::Right), Some(kit.bow));
    assert!(kit.sheathed(&world));
    assert!(world.get::<ReadyingStalled>(kit.actor).is_none());
}

#[test]
fn an_occupied_off_hand_keeps_the_bow_in_the_main_hand() {
    let mut world = World::new();
    let kit = ArcherKit::spawn(&mut world);
    let shield = spawn_item(
        &mut world,
        kit.actor,
        "heater_shield",
        hand_topology(EquipmentHand::Left),
    );
    world.entity_mut(shield).insert(EquipmentHand::Left.slot());

    world
        .entity_mut(kit.actor)
        .insert(ReadyingWeapon(ReadiedWeapon::Sidearm));
    assert_eq!(ready_until_settled(&mut world), 0);
    assert_eq!(kit.in_hand(&mut world, EquipmentHand::Right), Some(kit.bow));
    assert_eq!(kit.in_hand(&mut world, EquipmentHand::Left), Some(shield));
    assert!(kit.sheathed(&world));
    assert!(
        world.get::<ReadyingStalled>(kit.actor).is_some(),
        "a change that cannot be made is reported at once"
    );
}
