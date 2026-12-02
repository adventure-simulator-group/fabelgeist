//! Where an attacker stands around its target, measured with the same
//! flanking the combat resolution applies to the target's defense.

use adventuresim_core::combat::flanking_from_dir;

use super::*;

/// An attacker's position around a defender, relative to the defender's
/// facing. Planar vectors are world `(x, z)`.
pub(in crate::bot) struct FlankPosition {
    /// From the defender to the attacker.
    offset: Vec2,
    /// The way the defender faces.
    defender_forward: Vec2,
}

/// A direction of travel around the defender, seen from above.
#[derive(Debug, Reflect, Clone, Copy, PartialEq, Eq)]
pub enum Orbit {
    /// Toward `+z` when standing on the defender's `+x` side.
    Positive,
    /// Toward `-z` when standing on the defender's `+x` side.
    Negative,
}

impl FlankPosition {
    /// `None` when the attacker stands on the defender.
    pub(in crate::bot) fn new(
        attacker: &Transform,
        defender: &Transform,
        defender_yaw: f32,
    ) -> Option<Self> {
        let offset = attacker.translation.xz() - defender.translation.xz();
        (offset.length_squared() > 0.0).then(|| Self {
            offset,
            defender_forward: planar_forward(defender_yaw),
        })
    }

    /// Flanking of a strike delivered from here while facing the defender:
    /// zero head on, rising past 45 degrees off the defender's facing, and one
    /// from 135 degrees around.
    pub(in crate::bot) fn flanking(&self) -> f32 {
        let toward_defender = -self.offset.normalize();
        flanking_from_dir(
            (toward_defender.x, toward_defender.y),
            (self.defender_forward.x, self.defender_forward.y),
        )
    }

    /// The orbit that carries the attacker further around the defender's
    /// side. `None` when it stands exactly in front of or behind the defender.
    pub(in crate::bot) fn widening_orbit(&self) -> Option<Orbit> {
        let side = self.defender_forward.perp_dot(self.offset);
        if side > 0.0 {
            Some(Orbit::Positive)
        } else if side < 0.0 {
            Some(Orbit::Negative)
        } else {
            None
        }
    }

    /// The orbit that leads away from an ally standing at `ally_offset` from
    /// the same defender, so the two close on it from opposite sides.
    pub(in crate::bot) fn orbit_away_from(&self, ally_offset: Vec2) -> Option<Orbit> {
        let ally_side = self.offset.perp_dot(ally_offset);
        if ally_side > 0.0 {
            Some(Orbit::Negative)
        } else if ally_side < 0.0 {
            Some(Orbit::Positive)
        } else {
            None
        }
    }

    /// Movement intent, relative to an attacker facing `attacker_yaw`, that
    /// travels along `orbit`: a pure sidestep, so the measure is unchanged.
    pub(in crate::bot) fn orbit_intent(&self, orbit: Orbit, attacker_yaw: f32) -> Vec2 {
        let travel = match orbit {
            Orbit::Positive => self.offset.perp(),
            Orbit::Negative => -self.offset.perp(),
        };
        if travel.dot(planar_right(attacker_yaw)) >= 0.0 {
            STEP_RIGHT
        } else {
            STEP_LEFT
        }
    }
}

/// World `(x, z)` direction a character with `yaw` faces.
fn planar_forward(yaw: f32) -> Vec2 {
    (Quat::from_rotation_y(yaw) * Vec3::NEG_Z).xz()
}

/// World `(x, z)` direction to the right of a character with `yaw`.
fn planar_right(yaw: f32) -> Vec2 {
    (Quat::from_rotation_y(yaw) * Vec3::X).xz()
}
