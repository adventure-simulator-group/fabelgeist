//! Shows loosed missiles in flight.
//!
//! The server resolves a shot at once and sends [`MissileLoosed`] with where
//! the missile flew. Each one is drawn as an arrow arcing under gravity from
//! the bow to that point at bow speed, turning to follow its own path. An
//! arrow that strikes a character sticks, tip first, in the bone of its
//! skeleton nearest the struck point and moves with that bone, so it stays in
//! the body when the character turns, falls or lies down. Any other arrow is
//! gone at the end of its flight.

use adventuresim_tactical_netcode::message::MissileLoosed;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;

use crate::combat_effects::GRAVITY_METRES_PER_SECOND_SQUARED;

/// Speed of an arrow from a war bow, in metres per second.
const ARROW_SPEED_METRES_PER_SECOND: f32 = 45.0;

/// Shaft dimensions, in metres: thick enough to read at a distance.
const SHAFT_THICKNESS_METRES: f32 = 0.02;
const SHAFT_LENGTH_METRES: f32 = 0.85;

/// Fletching at the tail, in metres.
const FLETCHING_WIDTH_METRES: f32 = 0.06;
const FLETCHING_LENGTH_METRES: f32 = 0.16;

pub struct MissilePlugin;

impl Plugin for MissilePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MissileAssets>()
            .add_observer(loose_missile)
            .add_systems(Update, fly_missiles);
    }
}

#[derive(Resource)]
struct MissileAssets {
    shaft: Handle<Mesh>,
    fletching: Handle<Mesh>,
    wood: Handle<StandardMaterial>,
    feather: Handle<StandardMaterial>,
}

impl FromWorld for MissileAssets {
    fn from_world(world: &mut World) -> Self {
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let shaft = meshes.add(Cuboid::new(
            SHAFT_THICKNESS_METRES,
            SHAFT_THICKNESS_METRES,
            SHAFT_LENGTH_METRES,
        ));
        let fletching = meshes.add(Cuboid::new(
            FLETCHING_WIDTH_METRES,
            SHAFT_THICKNESS_METRES * 0.5,
            FLETCHING_LENGTH_METRES,
        ));
        let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
        let wood = materials.add(StandardMaterial {
            base_color: Color::srgb(0.78, 0.62, 0.38),
            perceptual_roughness: 0.8,
            ..default()
        });
        let feather = materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.93, 0.88),
            perceptual_roughness: 0.9,
            ..default()
        });
        Self {
            shaft,
            fletching,
            wood,
            feather,
        }
    }
}

/// A missile on its ballistic path from `from` to `to`.
#[derive(Component)]
struct MissileFlight {
    from: Vec3,
    to: Vec3,
    /// Launch velocity that carries the missile through `to` after
    /// `duration_seconds` under gravity, in metres per second.
    launch_velocity: Vec3,
    elapsed_seconds: f32,
    duration_seconds: f32,
    /// The character it sticks in on arrival.
    target: Option<Entity>,
}

/// Where a missile is and which way it points at one moment of its flight.
#[derive(Debug, PartialEq)]
struct MissilePose {
    tip: Vec3,
    heading: Vec3,
}

impl MissileFlight {
    fn new(loosed: &MissileLoosed) -> Option<Self> {
        let distance = loosed.from.distance(loosed.to);
        if distance <= 0.0 {
            return None;
        }
        // Fly for as long as the straight line would take at bow speed, and
        // aim high enough that gravity brings the missile down onto `to`.
        let duration_seconds = distance / ARROW_SPEED_METRES_PER_SECOND;
        let launch_velocity = (loosed.to - loosed.from) / duration_seconds
            + Vec3::Y * (0.5 * GRAVITY_METRES_PER_SECOND_SQUARED * duration_seconds);
        Some(Self {
            from: loosed.from,
            to: loosed.to,
            launch_velocity,
            elapsed_seconds: 0.0,
            duration_seconds,
            target: loosed.target,
        })
    }

    fn pose_at(&self, seconds: f32) -> MissilePose {
        let gravity = Vec3::NEG_Y * GRAVITY_METRES_PER_SECOND_SQUARED;
        let velocity = self.launch_velocity + gravity * seconds;
        MissilePose {
            tip: self.from + self.launch_velocity * seconds + 0.5 * gravity * seconds * seconds,
            heading: velocity.normalize_or(Vec3::NEG_Z),
        }
    }

    /// The pose now, `None` once the missile has arrived.
    fn pose(&self) -> Option<MissilePose> {
        (self.elapsed_seconds < self.duration_seconds).then(|| self.pose_at(self.elapsed_seconds))
    }

    /// The missile come to rest with its tip in `bone`, still pointing the
    /// way it flew in.
    fn embedded_in(&self, bone: Vec3) -> Transform {
        pointing(bone, self.pose_at(self.duration_seconds).heading)
    }
}

/// The arrow's transform with its tip at `tip`. Its mesh runs along +Z from
/// the tip back to the tail, so it looks along `heading`.
fn pointing(tip: Vec3, heading: Vec3) -> Transform {
    Transform::from_translation(tip).looking_to(heading, Vec3::Y)
}

fn loose_missile(event: On<MissileLoosed>, mut commands: Commands, assets: Res<MissileAssets>) {
    let Some(flight) = MissileFlight::new(&event) else {
        return;
    };
    let start = flight.pose_at(0.0);
    commands
        .spawn((
            Name::new("Arrow"),
            pointing(start.tip, start.heading),
            flight,
            Visibility::default(),
        ))
        .with_children(|arrow| {
            arrow.spawn((
                Mesh3d(assets.shaft.clone()),
                MeshMaterial3d(assets.wood.clone()),
                Transform::from_xyz(0.0, 0.0, SHAFT_LENGTH_METRES * 0.5),
            ));
            arrow.spawn((
                Mesh3d(assets.fletching.clone()),
                MeshMaterial3d(assets.feather.clone()),
                Transform::from_xyz(
                    0.0,
                    0.0,
                    SHAFT_LENGTH_METRES - FLETCHING_LENGTH_METRES * 0.5,
                ),
            ));
        });
}

fn fly_missiles(
    mut commands: Commands,
    time: Res<Time>,
    mut missiles: Query<(Entity, &mut MissileFlight, &mut Transform)>,
    bodies: StrikableBodies,
) {
    for (entity, mut flight, mut transform) in &mut missiles {
        flight.elapsed_seconds += time.delta_secs();
        if let Some(pose) = flight.pose() {
            *transform = pointing(pose.tip, pose.heading);
            continue;
        }
        let Some((bone, bone_transform)) = flight
            .target
            .and_then(|target| bodies.nearest_bone(target, flight.to))
        else {
            commands.entity(entity).despawn();
            continue;
        };
        let stuck = GlobalTransform::from(flight.embedded_in(bone_transform.translation()))
            .reparented_to(bone_transform);
        commands
            .entity(entity)
            .remove::<MissileFlight>()
            .insert((stuck, ChildOf(bone)));
    }
}

/// The skeletons an arrow can stick in.
#[derive(bevy::ecs::system::SystemParam)]
struct StrikableBodies<'w, 's> {
    skins: Query<'w, 's, (Entity, &'static SkinnedMesh)>,
    parents: Query<'w, 's, &'static ChildOf>,
    transforms: Query<'w, 's, &'static GlobalTransform>,
}

impl StrikableBodies<'_, '_> {
    /// The bone of `character`'s skeleton nearest `point`, with its
    /// transform. `None` when the character has no skinned body (yet).
    fn nearest_bone(&self, character: Entity, point: Vec3) -> Option<(Entity, &GlobalTransform)> {
        self.skins
            .iter()
            .filter(|(mesh, _)| self.descends_from(*mesh, character))
            .flat_map(|(_, skin)| skin.joints.iter().copied())
            .filter_map(|joint| Some((joint, self.transforms.get(joint).ok()?)))
            .min_by(|(_, left), (_, right)| {
                left.translation()
                    .distance_squared(point)
                    .total_cmp(&right.translation().distance_squared(point))
            })
    }

    fn descends_from(&self, mut entity: Entity, ancestor: Entity) -> bool {
        while let Ok(parent) = self.parents.get(entity) {
            entity = parent.parent();
            if entity == ancestor {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Single-precision error of the ballistic terms over a one-second flight.
    const ROUNDING_METRES: f32 = 1.0e-4;

    fn flight(to: Vec3, target: Option<Entity>) -> MissileFlight {
        MissileFlight::new(&MissileLoosed {
            from: Vec3::ZERO,
            to,
            target,
        })
        .unwrap()
    }

    #[test]
    fn an_arrow_arcs_above_the_line_and_comes_down_on_the_struck_point() {
        let to = Vec3::new(0.0, 0.0, -ARROW_SPEED_METRES_PER_SECOND);
        let flight = flight(to, None);
        assert_eq!(flight.duration_seconds, 1.0);

        let midway = flight.pose_at(0.5);
        assert!(midway.tip.y > 1.0, "it rises above the straight line");
        assert!(
            (midway.heading.y).abs() < ROUNDING_METRES,
            "level at the top"
        );
        assert!(flight.pose_at(0.0).heading.y > 0.0, "it leaves rising");
        let arrival = flight.pose_at(1.0);
        assert!(arrival.tip.distance(to) < ROUNDING_METRES);
        assert!(arrival.heading.y < 0.0, "it arrives falling");
    }

    #[test]
    fn the_arrow_has_arrived_once_its_flight_time_is_spent() {
        let mut flight = flight(Vec3::new(0.0, 0.0, -10.0), None);
        assert!(flight.pose().is_some());
        flight.elapsed_seconds = flight.duration_seconds;
        assert_eq!(flight.pose(), None);
    }

    #[test]
    fn a_striking_arrow_rests_tip_first_in_the_bone_pointing_the_way_it_flew() {
        let to = Vec3::new(0.0, 0.0, -20.0);
        let flight = flight(to, Some(Entity::from_bits(9)));
        let bone = Vec3::new(0.1, -0.3, -20.1);
        let embedded = flight.embedded_in(bone);
        assert_eq!(embedded.translation, bone);
        let arrival = flight.pose_at(flight.duration_seconds).heading;
        assert!(embedded.forward().dot(arrival) > 1.0 - ROUNDING_METRES);
    }

    #[test]
    fn a_missile_loosed_on_the_spot_shows_nothing() {
        let loosed = MissileLoosed {
            from: Vec3::ONE,
            to: Vec3::ONE,
            target: None,
        };
        assert!(MissileFlight::new(&loosed).is_none());
    }
}
