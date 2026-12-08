//! Where a loosed missile goes: the shooter's aim error, which part of the
//! targeted body the missile still meets, and the flight clients are shown.
//!
//! Every shot at a character is aimed at the centre of the body part the
//! shooter picked and thrown off that aim by a random angle across and
//! up-and-down. The farther the target, the farther that angle carries the
//! missile from where it was aimed, so long shots miss more often. The
//! missile wounds the first body-part hitbox its deviated line enters, which
//! need not be the one aimed at: a head shot tipped low can take the chest.
//! Clients see the missile fly that line once the shot has resolved: into
//! the body when it wounds, to the shield or weapon that stopped it, or on
//! past when it misses or is dodged.

use super::*;
use adventuresim_tactical_core::combat_config::BodyPartHitboxConfig;
use adventuresim_tactical_netcode::message::MissileLoosed;

/// Missiles leave the bow at shoulder height: this fraction of body height
/// above the body's centre.
const RELEASE_HEIGHT_FRACTION: f32 = 0.25;

/// How far in front of the body the missile leaves the bow.
const RELEASE_FORWARD_METRES: f32 = 0.4;

/// How far a missile that misses is shown flying past its target before it
/// is lost from view.
const MISSED_FLIGHT_METRES: f32 = 40.0;

/// The shooter's body as the missile's release needs it: `Transform` sits
/// at the body's centre.
pub(super) struct MissileShooter<'a> {
    pub(super) transform: &'a Transform,
    pub(super) dimensions: CharacterDimensions,
}

/// The character a shot was aimed at, and the body part aimed at.
pub(super) struct MissileTarget<'a> {
    pub(super) transform: &'a Transform,
    pub(super) body_part: BodyPart,
}

/// How far a shot is thrown off its aim, in radians: `across` turns it
/// sideways, `rise` tips it up.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct AimError {
    pub(super) across: f32,
    pub(super) rise: f32,
}

/// Where a loosed missile's deviated line meets the targeted body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MissileStrike {
    /// The body part whose hitbox the line enters first.
    pub(super) body_part: BodyPart,
    /// Where it enters, in world space.
    pub(super) point: Vec3,
}

/// A loosed missile's line before the shot resolves.
#[derive(Clone, Copy, Debug)]
pub(super) struct MissileShot {
    from: Vec3,
    heading: Vec3,
    /// How far the missile flies to reach the aim point.
    reach_metres: f32,
    /// Where the line meets the targeted body, if it does.
    pub(super) strike: Option<MissileStrike>,
}

/// How the resolved shot ends, as clients are shown it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MissileLanding {
    /// It wounds and sticks in this character.
    Lodged(Entity),
    /// A shield or weapon stopped it where it met the body.
    Stopped,
    /// It missed or was dodged, and flies on past.
    Missed,
}

impl MissileLanding {
    /// How a shot that met `target`'s body and resolved as `result` ends.
    pub(super) fn of(target: Entity, result: &AttackResult) -> Self {
        match result {
            AttackResult::ToDefender { .. } => Self::Lodged(target),
            AttackResult::ToAttacker {
                physical_contact: true,
                ..
            } => Self::Stopped,
            AttackResult::ToAttacker { .. } => Self::Missed,
        }
    }
}

impl AimError {
    /// A random aim error with standard deviation `spread_degrees` in each
    /// direction, drawn from `random`.
    pub(super) fn sample(spread_degrees: f32, random: &mut crate::bot::CombatRandom) -> Self {
        // Box–Muller: two uniform samples give two independent normal ones.
        // `1 - unit` lies in (0, 1], keeping the logarithm finite.
        let radius = (-2.0 * (1.0 - random.unit_f32()).ln()).sqrt();
        let angle = std::f32::consts::TAU * random.unit_f32();
        let spread = spread_degrees.to_radians();
        Self {
            across: spread * radius * angle.cos(),
            rise: spread * radius * angle.sin(),
        }
    }

    /// `aim` thrown off by this error.
    fn deflect(self, aim: Vec3) -> Vec3 {
        let level = Vec3::new(aim.x, 0.0, aim.z).normalize_or(Vec3::NEG_Z);
        let side = level.cross(Vec3::Y);
        Quat::from_axis_angle(Vec3::Y, -self.across) * Quat::from_axis_angle(side, self.rise) * aim
    }
}

impl MissileShot {
    /// The flight clients are shown for a shot that ends as `landing`.
    pub(super) fn flight(&self, landing: MissileLanding) -> MissileLoosed {
        let (to, target) = match (landing, self.strike) {
            (MissileLanding::Lodged(target), Some(strike)) => (strike.point, Some(target)),
            (MissileLanding::Stopped, Some(strike)) => (strike.point, None),
            _ => (
                self.from + self.heading * (self.reach_metres + MISSED_FLIGHT_METRES),
                None,
            ),
        };
        MissileLoosed {
            from: self.from,
            to,
            target,
        }
    }
}

/// The spread of a shooter whose combat performance is `performance`: the
/// fit spread at full performance, the incapacitated one at none.
pub(super) fn aim_spread_degrees(config: &RangedAuthorityConfig, performance: UnitInterval) -> f32 {
    let impairment = 1.0 - performance.fraction();
    config.aim_spread_degrees
        + (config.incapacitated_aim_spread_degrees - config.aim_spread_degrees) * impairment
}

/// The line of a missile shot by `shooter`, aiming along `yaw` and thrown off
/// by `error`: at `target`'s body, laid out by `hitboxes`, when the shot was
/// aimed at a character.
pub(super) fn loose_missile(
    shooter: &MissileShooter<'_>,
    yaw: f32,
    target: Option<&MissileTarget<'_>>,
    error: AimError,
    hitboxes: &[BodyPartHitboxConfig],
) -> MissileShot {
    let shoulder = shooter.transform.translation
        + Vec3::Y * shooter.dimensions.body_height_metres * RELEASE_HEIGHT_FRACTION;
    let level_aim = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let aim_point = target.map(|target| target.aim_point(hitboxes));
    let aim = aim_point
        .and_then(|point| (point - shoulder).try_normalize())
        .unwrap_or(level_aim);
    let from = shoulder + aim * RELEASE_FORWARD_METRES;
    let heading = error.deflect(aim);
    MissileShot {
        from,
        heading,
        reach_metres: aim_point.map_or(0.0, |point| from.distance(point)),
        strike: target.and_then(|target| target.first_entered(from, heading, hitboxes)),
    }
}

/// Shows every client the missile's flight.
pub(super) fn publish_flight(commands: &mut Commands, flight: MissileLoosed) {
    commands.server_trigger(ToClients {
        targets: SendTargets::All,
        message: flight,
    });
}

impl MissileTarget<'_> {
    /// The centre of the aimed body part, in world space; the body's centre
    /// when the part has no hitbox.
    fn aim_point(&self, hitboxes: &[BodyPartHitboxConfig]) -> Vec3 {
        let centre = hitboxes
            .iter()
            .find(|hitbox| hitbox.body_part == self.body_part)
            .map_or(Vec3::ZERO, |hitbox| Vec3::from_array(hitbox.center_metres));
        self.transform.transform_point(centre)
    }

    /// The first hitbox the line from `from` along `heading` enters.
    fn first_entered(
        &self,
        from: Vec3,
        heading: Vec3,
        hitboxes: &[BodyPartHitboxConfig],
    ) -> Option<MissileStrike> {
        let to_local = self.transform.compute_affine().inverse();
        let origin = to_local.transform_point3(from);
        let direction = to_local.transform_vector3(heading);
        let (body_part, distance) = hitboxes
            .iter()
            .filter_map(|hitbox| {
                let entry = entry_distance(
                    origin,
                    direction,
                    Vec3::from_array(hitbox.center_metres),
                    Vec3::from_array(hitbox.half_extents_metres),
                )?;
                Some((hitbox.body_part, entry))
            })
            .min_by(|(_, left), (_, right)| left.total_cmp(right))?;
        Some(MissileStrike {
            body_part,
            point: self
                .transform
                .transform_point(origin + direction * distance),
        })
    }
}

/// How far along `direction` the ray from `origin` enters the box at
/// `centre` with `half_extents`, `None` when it passes the box by. A
/// direction with no component along an axis divides to infinities, which
/// keep the ray in the slab when it starts inside it and out otherwise.
fn entry_distance(origin: Vec3, direction: Vec3, centre: Vec3, half_extents: Vec3) -> Option<f32> {
    let (mut near, mut far) = (0.0_f32, f32::INFINITY);
    for axis in 0..3 {
        let (start, step) = (origin[axis] - centre[axis], direction[axis]);
        let half = half_extents[axis];
        let (a, b) = ((-half - start) / step, (half - start) / step);
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some(near)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Single-precision rounding for positions within 50 m of the origin.
    const ROUNDING_METRES: f32 = 1.0e-3;

    const FIT: RangedAuthorityConfig = RangedAuthorityConfig {
        cooldown_seconds: AnimationElapsed::ZERO,
        completion_allowance_seconds: AnimationElapsed::ZERO,
        range_latency_tolerance_metres: 0.0,
        aim_half_angle_degrees: 20.0,
        aim_spread_degrees: 1.5,
        incapacitated_aim_spread_degrees: 4.0,
    };

    fn hitboxes() -> Vec<BodyPartHitboxConfig> {
        TacticalCombatConfig::default().targeting.body_part_hitboxes
    }

    fn shoot(distance: f32, body_part: BodyPart, error: AimError) -> MissileShot {
        let shooter = Transform::from_xyz(0.0, 0.95, 0.0);
        let target = Transform::from_xyz(0.0, 0.95, -distance);
        loose_missile(
            &MissileShooter {
                transform: &shooter,
                dimensions: CharacterDimensions::default(),
            },
            0.0,
            Some(&MissileTarget {
                transform: &target,
                body_part,
            }),
            error,
            &hitboxes(),
        )
    }

    fn hitbox(body_part: BodyPart) -> BodyPartHitboxConfig {
        hitboxes()
            .into_iter()
            .find(|hitbox| hitbox.body_part == body_part)
            .unwrap()
    }

    #[test]
    fn a_true_shot_strikes_the_aimed_part_on_its_near_face() {
        let shot = shoot(10.0, BodyPart::Chest, AimError::default());
        let strike = shot.strike.expect("a true shot strikes");
        assert_eq!(strike.body_part, BodyPart::Chest);
        let chest = hitbox(BodyPart::Chest);
        let near_face = -10.0 + chest.half_extents_metres[2];
        assert!((strike.point.z - near_face).abs() < 0.05);
        let flight = shot.flight(MissileLanding::Lodged(Entity::from_bits(7)));
        assert_eq!(flight.to, strike.point);
        assert_eq!(flight.target, Some(Entity::from_bits(7)));
    }

    #[test]
    fn a_head_shot_tipped_low_takes_the_chest() {
        let error = AimError {
            across: 0.0,
            rise: (-0.4_f32 / 10.0).atan(),
        };
        let strike = shoot(10.0, BodyPart::Head, error).strike.unwrap();
        assert_eq!(strike.body_part, BodyPart::Chest);
    }

    #[test]
    fn the_same_aim_error_that_grazes_close_misses_far() {
        // 0.7 m off sideways at 15 m, clear of the arms; a fifth of that at
        // 3 m.
        let error = AimError {
            across: (0.7_f32 / 15.0).atan(),
            rise: 0.0,
        };
        assert!(shoot(3.0, BodyPart::Chest, error).strike.is_some());
        let far = shoot(15.0, BodyPart::Chest, error);
        assert_eq!(far.strike, None);
        let flight = far.flight(MissileLanding::Missed);
        assert_eq!(flight.target, None);
        assert!(flight.to.z < -15.0, "a miss flies on past the target");
    }

    #[test]
    fn a_shot_tipped_high_flies_over_the_head() {
        let error = AimError {
            across: 0.0,
            rise: 5.0_f32.to_radians(),
        };
        let shot = shoot(20.0, BodyPart::Chest, error);
        assert_eq!(shot.strike, None);
        assert!(shot.flight(MissileLanding::Missed).to.y > 3.0);
    }

    #[test]
    fn a_stopped_shot_ends_where_it_met_the_body_and_a_dodged_one_flies_on() {
        let shot = shoot(10.0, BodyPart::Chest, AimError::default());
        let point = shot.strike.unwrap().point;
        let stopped = shot.flight(MissileLanding::Stopped);
        assert_eq!((stopped.to, stopped.target), (point, None));
        let dodged = shot.flight(MissileLanding::Missed);
        assert!(dodged.to.z < -10.0 - MISSED_FLIGHT_METRES + 1.0);
        assert_eq!(dodged.target, None);
    }

    #[test]
    fn a_missile_loosed_at_nothing_flies_along_the_aim() {
        let shooter = Transform::from_xyz(0.0, 0.95, 0.0);
        // Facing +X: yaw is measured from -Z toward -X.
        let shot = loose_missile(
            &MissileShooter {
                transform: &shooter,
                dimensions: CharacterDimensions::default(),
            },
            -std::f32::consts::FRAC_PI_2,
            None,
            AimError::default(),
            &hitboxes(),
        );
        assert_eq!(shot.strike, None);
        let flight = shot.flight(MissileLanding::Missed);
        let along = flight.to - flight.from;
        assert!(along.x > MISSED_FLIGHT_METRES - ROUNDING_METRES);
        assert!(along.y.abs() < ROUNDING_METRES);
    }

    #[test]
    fn impairment_widens_the_spread_from_fit_to_incapacitated() {
        let fit = aim_spread_degrees(&FIT, UnitInterval::ONE);
        let broken = aim_spread_degrees(&FIT, UnitInterval::ZERO);
        assert_eq!(fit, FIT.aim_spread_degrees);
        assert_eq!(broken, FIT.incapacitated_aim_spread_degrees);
    }

    #[test]
    fn sampled_errors_scatter_around_the_aim_with_the_configured_spread() {
        let mut random =
            crate::bot::CombatRandom::seeded(fabelgeist_determinism::Seed::from_u64(3));
        const SAMPLES: usize = 4000;
        let spread = 2.0_f32;
        let errors: Vec<_> = (0..SAMPLES)
            .map(|_| AimError::sample(spread, &mut random))
            .collect();
        let mean = errors.iter().map(|error| error.across).sum::<f32>() / SAMPLES as f32;
        let variance = errors
            .iter()
            .map(|error| error.across * error.across)
            .sum::<f32>()
            / SAMPLES as f32;
        // Sampling error of the mean and of the deviation is about
        // spread / sqrt(SAMPLES), roughly 1.6 % of the spread.
        let tolerance = spread.to_radians() * 0.08;
        assert!(mean.abs() < tolerance);
        assert!((variance.sqrt() - spread.to_radians()).abs() < tolerance);
    }
}
