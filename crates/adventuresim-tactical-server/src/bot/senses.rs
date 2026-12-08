//! What a bot can observe: opponents, its current target, and the offensive
//! facts that decide how it can attack that target.

use bevy::ecs::{entity::MapEntities, system::SystemParam};

use super::incoming_strike::{IncomingStrike, strike_pending_against};
use super::offense::FlankPosition;
use super::screen::{ScreenRule, yaw_along};
use super::*;
use crate::combat::PendingMeleeContact;
use crate::equipment::readiness::ReadiedWeapon;

/// A strike past half of its windup is treated as already landing; guarding
/// against it no longer delays the bot's own initiative.
const INCOMING_STRIKE_PHASE_LIMIT: f32 = 0.5;

type BodyQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static Transform,
        &'static TacticalCombatSide,
        &'static TacticalCombatState,
        &'static SkeletonState,
    ),
>;

/// Combatants falling back or fleeing, who screen no one.
type Retreating = Or<(With<Fleeing>, With<super::FallingBack>)>;

type OpponentQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static TacticalCombatSide,
        &'static TacticalCombatState,
        Has<CombatantYielded>,
    ),
    (
        With<Player>,
        Without<crate::player_projection::AwaitingSceneReady>,
    ),
>;

/// The opponent a bot is currently engaging. The `AcquireTargetNode` takes it
/// from the bot's behaviour decision and drops it when no opponent remains.
#[derive(Component, Reflect, Debug, Clone, Copy, PartialEq, Eq, MapEntities)]
#[reflect(Component)]
pub struct BotTarget(#[entities] pub Entity);

/// A bot's view of its current target for one decision.
pub(super) struct Engagement<'a> {
    pub(super) target: Entity,
    pub(super) distance_metres: f32,
    pub(super) facts: OffensiveFacts,
    pub(super) target_skeleton: &'a SkeletonState,
    actor_skeleton: &'a SkeletonState,
}

/// A melee strike the bot can start right now.
pub(super) struct StrikePlan {
    /// Time the lunge needs to arrive; the windup lasts at least this long.
    pub(super) arrival: AnimationElapsed,
    pub(super) recovery: AnimationElapsed,
    pub(super) strike_family: StrikeFamily,
}

#[derive(SystemParam)]
pub(super) struct BotSenses<'w, 's> {
    viewer: TacticalPlayerViewer<'w, 's>,
    bodies: BodyQuery<'w, 's>,
    opponents: OpponentQuery<'w, 's>,
    targets: Query<'w, 's, &'static BotTarget>,
    engaging: Query<'w, 's, (Entity, &'static BotTarget)>,
    incoming: Query<'w, 's, &'static IncomingStrike>,
    contacts: Query<'w, 's, &'static PendingMeleeContact>,
    looks: Query<'w, 's, &'static CharacterLook>,
    decisions: Query<'w, 's, &'static crate::control::AgentState>,
    dimensions: Query<'w, 's, &'static CharacterDimensions>,
    colliders: Query<'w, 's, &'static Collider>,
    yielded: Query<'w, 's, (), With<CombatantYielded>>,
    retreating: Query<'w, 's, (), Retreating>,
    combatants: Query<
        'w,
        's,
        (
            Entity,
            &'static TacticalCombatSide,
            &'static TacticalCombatState,
        ),
    >,
    config: Res<'w, TacticalCombatConfig>,
}

impl BotSenses<'_, '_> {
    pub(super) fn offense_config(&self) -> &AiOffenseConfig {
        &self.config.ai.ordinary.offense
    }

    pub(super) fn is_incapacitated(&self, entity: Entity) -> bool {
        self.bodies
            .get(entity)
            .is_ok_and(|(_, _, state, _)| state.is_incapacitated())
    }

    /// The bot's own live combat condition: the incapacitation wheel its
    /// opponents see, with fatigue as one of its sources.
    pub(super) fn condition(&self, entity: Entity) -> Option<&TacticalCombatState> {
        self.bodies.get(entity).ok().map(|(_, _, state, _)| state)
    }

    /// How many others on the bot's side can still fight: neither
    /// incapacitated nor yielded.
    pub(super) fn fighting_allies(&self, actor: Entity) -> usize {
        let Ok((_, side, ..)) = self.bodies.get(actor) else {
            return 0;
        };
        self.combatants
            .iter()
            .filter(|(other, other_side, state)| {
                *other != actor
                    && *other_side == side
                    && !state.is_incapacitated()
                    && !self.yielded.contains(*other)
            })
            .count()
    }

    /// Planar distance between two bodies, in metres.
    pub(super) fn distance_between(&self, actor: Entity, other: Entity) -> Option<f32> {
        let (transform, ..) = self.bodies.get(actor).ok()?;
        let (other_transform, ..) = self.bodies.get(other).ok()?;
        Some(
            transform
                .translation
                .xz()
                .distance(other_transform.translation.xz()),
        )
    }

    pub(super) fn skeleton(&self, entity: Entity) -> Option<&SkeletonState> {
        self.bodies
            .get(entity)
            .ok()
            .map(|(_, _, _, skeleton)| skeleton)
    }

    /// The nearest opponent that can still fight. Equal distances resolve by
    /// entity identity so the choice is deterministic.
    pub(super) fn nearest_opponent(&self, actor: Entity) -> Option<Entity> {
        let (transform, side, _, _) = self.bodies.get(actor).ok()?;
        self.opponents
            .iter()
            .filter(|(candidate, _, candidate_side, state, yielded)| {
                *candidate != actor
                    && *candidate_side != side
                    && !state.is_incapacitated()
                    && !*yielded
            })
            .min_by(|(a, a_transform, ..), (b, b_transform, ..)| {
                compare_target(transform, a_transform, *a, b_transform, *b)
            })
            .map(|(candidate, ..)| candidate)
    }

    /// The opponent the bot's behaviour decision (`ControlSet::Decide`)
    /// chose to engage.
    pub(super) fn chosen_target(&self, actor: Entity) -> Option<Entity> {
        self.decisions.get(actor).ok()?.target()
    }

    pub(super) fn target(&self, actor: Entity) -> Option<Entity> {
        self.targets.get(actor).ok().map(|target| target.0)
    }

    /// Instinct shortens a bot's initiative delay. Bots without authored
    /// attributes assess like an ordinary combatant.
    pub(super) fn assessment_instinct(&self, actor: Entity) -> f32 {
        const ORDINARY_INSTINCT: f32 = 3.0;
        self.viewer.get(actor).map_or(ORDINARY_INSTINCT, |view| {
            view.raw_single_body_part_attr(SimpleAttribute::Instinct)
        })
    }

    /// Facts about the current target. Returns `None` when the bot has no
    /// target or its facts cannot be admitted (which is logged).
    pub(super) fn engagement(&self, actor: Entity) -> Option<Engagement<'_>> {
        let target = self.target(actor)?;
        let (transform, _, state, actor_skeleton) = self.bodies.get(actor).ok()?;
        let (target_transform, _, _, target_skeleton) = self.bodies.get(target).ok()?;
        let facts = offensive_facts(
            actor,
            target,
            transform,
            target_transform,
            state,
            &self.viewer,
            &self.dimensions,
            &self.colliders,
            &self.config,
            self.offense_config(),
        )
        .inspect_err(|error| warn!(?actor, %error, "cannot admit bot attack facts"))
        .ok()?;
        Some(Engagement {
            target,
            distance_metres: transform
                .translation
                .xz()
                .distance(target_transform.translation.xz()),
            facts,
            target_skeleton,
            actor_skeleton,
        })
    }

    /// The opponent whose perceived melee strike at `actor` has not made
    /// contact yet.
    pub(super) fn incoming_strike(&self, actor: Entity) -> Option<Entity> {
        let attacker = self.incoming.get(actor).ok()?.attacker;
        (strike_pending_against(&self.contacts, attacker, actor)
            && !self.is_incapacitated(attacker))
        .then_some(attacker)
    }

    /// The way `actor` currently faces.
    pub(super) fn facing_yaw(&self, actor: Entity) -> Option<f32> {
        self.looks.get(actor).ok().map(|look| look.yaw)
    }

    /// Where `actor` stands around `target`, relative to the target's facing.
    pub(super) fn flank_position(&self, actor: Entity, target: Entity) -> Option<FlankPosition> {
        let (transform, ..) = self.bodies.get(actor).ok()?;
        let (target_transform, ..) = self.bodies.get(target).ok()?;
        FlankPosition::new(transform, target_transform, self.facing_yaw(target)?)
    }

    /// The offset from `target` of the nearest ally also engaging it, if any.
    /// Equal distances resolve by entity identity.
    pub(super) fn ally_engaging(&self, actor: Entity, target: Entity) -> Option<Vec2> {
        let (transform, side, ..) = self.bodies.get(actor).ok()?;
        let (target_transform, ..) = self.bodies.get(target).ok()?;
        self.engaging
            .iter()
            .filter(|(ally, engaged)| *ally != actor && engaged.0 == target)
            .filter_map(|(ally, _)| {
                let (ally_transform, ally_side, ally_state, _) = self.bodies.get(ally).ok()?;
                (ally_side == side && !ally_state.is_incapacitated())
                    .then_some((ally, ally_transform))
            })
            .min_by(|(a, a_transform), (b, b_transform)| {
                compare_target(transform, a_transform, *a, b_transform, *b)
            })
            .map(|(_, ally_transform)| {
                ally_transform.translation.xz() - target_transform.translation.xz()
            })
    }

    /// Yaw that faces `target` from `actor`, if they are apart.
    pub(super) fn yaw_toward(&self, actor: Entity, target: Entity) -> Option<f32> {
        let (transform, ..) = self.bodies.get(actor).ok()?;
        let (target_transform, ..) = self.bodies.get(target).ok()?;
        yaw_along(target_transform.translation.xz() - transform.translation.xz())
    }

    /// Yaw that faces the planar `point` from `actor`, if they are apart.
    pub(super) fn yaw_toward_point(&self, actor: Entity, point: Vec2) -> Option<f32> {
        let (transform, ..) = self.bodies.get(actor).ok()?;
        yaw_along(point - transform.translation.xz())
    }

    /// Planar distance from `actor` to `point`, in metres.
    pub(super) fn distance_to_point(&self, actor: Entity, point: Vec2) -> Option<f32> {
        let (transform, ..) = self.bodies.get(actor).ok()?;
        Some(transform.translation.xz().distance(point))
    }

    /// Whether `actor` carries at least one arrow.
    pub(super) fn carries_arrows(&self, actor: Entity) -> bool {
        self.viewer.inventory.get(actor).has_item_id(ARROW_ID)
    }

    /// The weapon role of what `actor` holds in its main hand: any melee
    /// weapon counts as a sidearm. `None` when unarmed or holding no weapon.
    pub(super) fn wielded(&self, actor: Entity) -> Option<ReadiedWeapon> {
        let view = self.viewer.get(actor).ok()?;
        if view.weapon_is_ranged() {
            Some(ReadiedWeapon::Ranged)
        } else if !view.weapon_is_unarmed() && view.weapon_is_melee() {
            Some(ReadiedWeapon::Sidearm)
        } else {
            None
        }
    }

    /// The nearest place behind an ally, following `rule`, where `actor` is
    /// screened from `threat`. Allies that cannot fight, are themselves
    /// retreating, or wield ranged weapons screen no one. Equal distances
    /// resolve by ally identity.
    pub(super) fn screen_from(
        &self,
        actor: Entity,
        threat: Entity,
        rule: &ScreenRule,
    ) -> Option<Vec2> {
        let (transform, side, ..) = self.bodies.get(actor).ok()?;
        let (threat_transform, ..) = self.bodies.get(threat).ok()?;
        let actor_position = transform.translation.xz();
        self.combatants
            .iter()
            .filter(|(ally, ally_side, state)| {
                *ally != actor
                    && *ally_side == side
                    && !state.is_incapacitated()
                    && !self.yielded.contains(*ally)
                    && !self.retreating.contains(*ally)
                    && self.wielded(*ally) != Some(ReadiedWeapon::Ranged)
            })
            .filter_map(|(ally, ..)| {
                let (ally_transform, ..) = self.bodies.get(ally).ok()?;
                let position = rule.position(
                    actor_position,
                    threat_transform.translation.xz(),
                    ally_transform.translation.xz(),
                )?;
                Some((ally, position))
            })
            .min_by(|(a, a_position), (b, b_position)| {
                actor_position
                    .distance_squared(*a_position)
                    .total_cmp(&actor_position.distance_squared(*b_position))
                    .then_with(|| a.to_bits().cmp(&b.to_bits()))
            })
            .map(|(_, position)| position)
    }
}

impl Engagement<'_> {
    pub(super) fn melee_target_reachable(&self) -> bool {
        matches!(
            self.facts.melee_lunge_delay,
            Some(MeleeLungeArrival::NotNeeded | MeleeLungeArrival::ArrivesIn(_))
        )
    }

    /// The strike the bot can start now: its weapon allows one, the lunge
    /// arrives, and the skeleton has a strike family available.
    pub(super) fn strike_plan(&self) -> Option<StrikePlan> {
        if !self.can_start_melee_strike() {
            return None;
        }
        let arrival = match self.facts.melee_lunge_delay? {
            MeleeLungeArrival::ArrivesIn(arrival) => arrival,
            MeleeLungeArrival::NotNeeded => AnimationElapsed::ZERO,
            MeleeLungeArrival::CannotArrive => return None,
        };
        let Some(RecoveryTime::After(recovery)) = self.facts.melee_recovery_seconds else {
            return None;
        };
        Some(StrikePlan {
            arrival,
            recovery,
            strike_family: self
                .actor_skeleton
                .available_strike_family(self.facts.strike_family)?,
        })
    }

    /// Movement during a melee windup: a long weapon backs off while the
    /// target is inside its preferred measure, otherwise the bot holds.
    pub(super) fn windup_movement(&self, config: &AiOffenseConfig) -> Option<Vec2> {
        long_weapon_windup_movement(
            self.facts.weapon_reach,
            self.facts.preferred_melee_measure,
            self.distance_metres,
            config.long_weapon_measure_threshold_metres,
        )
    }

    /// Whether the bot's weapon allows a melee strike at the target, with a
    /// lunge if needed.
    pub(super) fn can_start_melee_strike(&self) -> bool {
        self.facts.weapon_is_melee
            && self.facts.melee_attack_available
            && matches!(
                self.facts.melee_recovery_seconds,
                Some(RecoveryTime::After(_))
            )
            && self.facts.dimensions.arm_reach_metres > 0.0
            && self.melee_target_reachable()
    }
}

/// Whether `skeleton` is in the first half of a committed strike.
pub(super) fn strike_is_incoming(skeleton: &SkeletonState) -> bool {
    skeleton.action_kind() == SkeletonAction::Attack
        && skeleton.action_phase().fraction() < INCOMING_STRIKE_PHASE_LIMIT
}
