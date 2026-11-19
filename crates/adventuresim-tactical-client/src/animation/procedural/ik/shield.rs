//! Shields ride strapped along the forearm instead of jutting out of the fist
//! like a blade.

use super::*;

/// How far the shield's centre sits from the grip toward the elbow, in
/// metres. The forearm strap lies nearer the elbow than the hand grip, so the
/// boards centre between the two.
const SHIELD_CENTRE_TOWARD_ELBOW_METRES: f32 = 0.10;
/// How far the shield's centre stands off the grip on the knuckle side, in
/// metres: clear of the clenched fist (about 0.09 m deep) and half the
/// boards' thickness.
const SHIELD_STANDOFF_METRES: f32 = 0.10;

/// How a held item sits in its hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeldMount {
    /// In the fist, local `+Y` out along the weapon's tip direction.
    Grip,
    /// Strapped along the forearm with its face outward: local `+X` follows
    /// the forearm, `+Y` (the shield's height) stands as upright as the
    /// forearm allows, and `+Z` faces away from the torso.
    Forearm,
}

impl HeldMount {
    /// Shields are strapped along the forearm; everything else is gripped.
    pub(crate) fn for_item(shield: bool) -> Self {
        if shield { Self::Forearm } else { Self::Grip }
    }
}

/// World transform of a forearm-mounted shield, from the grip socket and the
/// world positions of the elbow, wrist and torso. `None` when the forearm has
/// no length, or points straight up or down along the grip handle.
pub(super) fn forearm_shield_world_transform(
    grip: GlobalTransform,
    elbow: Vec3,
    wrist: Vec3,
    torso: Vec3,
) -> Option<Transform> {
    let forearm = (wrist - elbow).try_normalize()?;
    // Upright where the forearm allows; along the grip handle when the forearm
    // itself points straight up or down.
    let height = Vec3::Y
        .reject_from_normalized(forearm)
        .try_normalize()
        .or_else(|| {
            (grip.rotation() * Vec3::Y)
                .reject_from_normalized(forearm)
                .try_normalize()
        })?;
    let outward = grip.translation() - torso;
    let face = forearm.cross(height);
    let face = if face.dot(outward) < 0.0 { -face } else { face };
    let width = height.cross(face);
    Some(Transform {
        translation: grip.translation() + face * SHIELD_STANDOFF_METRES
            - forearm * SHIELD_CENTRE_TOWARD_ELBOW_METRES,
        rotation: Quat::from_mat3(&Mat3::from_cols(width, height, face)),
        scale: Vec3::ONE,
    })
}
