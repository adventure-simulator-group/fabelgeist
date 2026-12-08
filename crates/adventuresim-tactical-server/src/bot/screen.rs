//! Where a combatant stands to be screened from a threat by an ally.
//!
//! The screen lies behind the ally as seen from the threat, so the threat
//! has to get past the ally to reach it. It is turned aside from the
//! threat–ally line just far enough that a shot back at the threat passes
//! the ally with `clearance_metres` to spare: a ranged fighter screened by an
//! ally can still shoot.

use bevy::math::Vec2;

/// How a combatant picks a place behind an ally. Planar distances, in
/// metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ScreenRule {
    /// How far behind the ally, as seen from the threat, the screen lies.
    pub(super) behind_metres: f32,
    /// How far from the ally's centre the line from the screen to the threat
    /// passes.
    pub(super) clearance_metres: f32,
    /// Screens farther than this from the combatant are not worth running
    /// to.
    pub(super) farthest_metres: f32,
    /// A screen is rejected when reaching it means heading more directly
    /// than this toward the threat, in degrees off the line to it: running
    /// past an opponent to reach cover defeats the purpose.
    pub(super) widest_heading_toward_threat_degrees: f32,
}

impl ScreenRule {
    /// Where a combatant at `actor` is screened from `threat` by `ally`.
    /// `None` when the ally stands on the threat, when the screen is farther
    /// than `farthest_metres`, or when the way there leads toward the threat.
    /// Of the two sides of the ally, the one nearer the combatant is taken.
    pub(super) fn position(&self, actor: Vec2, threat: Vec2, ally: Vec2) -> Option<Vec2> {
        let to_ally = ally - threat;
        let ally_distance = to_ally.length();
        let toward_ally = to_ally.try_normalize()?;
        // Turning the line of fire by this angle about the threat moves it
        // `clearance_metres` off the ally's centre; an ally nearer than the
        // clearance leaves only a shot from straight beside it.
        let turn = (self.clearance_metres / ally_distance).min(1.0).asin();
        let reach = ally_distance + self.behind_metres;
        let screen = [turn, -turn]
            .map(|angle| threat + Vec2::from_angle(angle).rotate(toward_ally) * reach)
            .into_iter()
            .min_by(|left, right| {
                actor
                    .distance_squared(*left)
                    .total_cmp(&actor.distance_squared(*right))
            })?;
        if actor.distance(screen) > self.farthest_metres {
            return None;
        }
        let Some(heading) = (screen - actor).try_normalize() else {
            return Some(screen);
        };
        let Some(toward_threat) = (threat - actor).try_normalize() else {
            return Some(screen);
        };
        (heading.dot(toward_threat) < self.widest_heading_toward_threat_degrees.to_radians().cos())
            .then_some(screen)
    }
}

/// The yaw that faces along a planar `offset`, if it has a direction.
pub(super) fn yaw_along(offset: Vec2) -> Option<f32> {
    (offset.length_squared() > 0.0).then(|| (-offset.x).atan2(-offset.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULE: ScreenRule = ScreenRule {
        widest_heading_toward_threat_degrees: 60.0,
        behind_metres: 2.5,
        clearance_metres: 0.9,
        farthest_metres: 10.0,
    };

    /// Single-precision rounding in the rotation, for positions a few metres
    /// from the origin.
    const ROUNDING_METRES: f32 = 1.0e-4;

    /// Distance from `point` to the line through `start` and `end`.
    fn distance_to_line(point: Vec2, start: Vec2, end: Vec2) -> f32 {
        let along = (end - start).normalize();
        (point - start).perp_dot(along).abs()
    }

    #[test]
    fn the_screen_puts_the_ally_between_combatant_and_threat_with_the_shot_clear() {
        let threat = Vec2::new(0.0, 0.0);
        let ally = Vec2::new(0.0, 4.0);
        let actor = Vec2::new(1.0, 3.0);

        let screen = RULE.position(actor, threat, ally).unwrap();

        assert!(screen.distance(threat) > ally.distance(threat) + RULE.behind_metres / 2.0);
        let clearance = distance_to_line(ally, screen, threat);
        assert!((clearance - RULE.clearance_metres).abs() < ROUNDING_METRES);
    }

    #[test]
    fn the_screen_is_on_the_combatants_side_of_the_ally() {
        let threat = Vec2::new(0.0, 0.0);
        let ally = Vec2::new(0.0, 4.0);
        let left = RULE.position(Vec2::new(-2.0, 4.0), threat, ally).unwrap();
        let right = RULE.position(Vec2::new(2.0, 4.0), threat, ally).unwrap();
        assert!(left.x < 0.0);
        assert!(right.x > 0.0);
    }

    #[test]
    fn an_ally_closer_to_the_threat_than_the_clearance_leaves_a_screen_beside_it() {
        let threat = Vec2::new(0.0, 0.0);
        let ally = Vec2::new(0.0, 0.5);
        let screen = RULE.position(Vec2::new(3.0, 1.0), threat, ally).unwrap();
        let clearance = distance_to_line(ally, screen, threat);
        assert!(clearance > ally.distance(threat) - ROUNDING_METRES);
    }

    #[test]
    fn a_screen_farther_than_worth_running_to_is_rejected() {
        let threat = Vec2::new(0.0, 0.0);
        let ally = Vec2::new(0.0, 20.0);
        assert_eq!(RULE.position(Vec2::new(0.0, 3.0), threat, ally), None);
    }

    #[test]
    fn a_screen_reached_by_running_at_the_threat_is_rejected() {
        // The ally stands beyond the threat: its cover lies past the opponent.
        let actor = Vec2::new(0.0, 0.0);
        let threat = Vec2::new(0.0, 3.0);
        let ally = Vec2::new(0.0, 5.0);
        assert_eq!(RULE.position(actor, threat, ally), None);
    }

    #[test]
    fn an_ally_standing_on_the_threat_screens_no_one() {
        let threat = Vec2::new(2.0, 2.0);
        assert_eq!(RULE.position(Vec2::ZERO, threat, threat), None);
    }

    #[test]
    fn already_standing_on_the_screen_keeps_it() {
        let threat = Vec2::new(0.0, 0.0);
        let ally = Vec2::new(0.0, 4.0);
        let screen = RULE.position(Vec2::new(1.0, 3.0), threat, ally).unwrap();
        let again = RULE.position(screen, threat, ally).unwrap();
        assert!(again.distance(screen) < ROUNDING_METRES);
    }
}
