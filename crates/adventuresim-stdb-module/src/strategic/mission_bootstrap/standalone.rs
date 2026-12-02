//! Standalone mission identity and the location of its diagnostic case site.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum StandaloneMissionFamily {
    Animation,
    /// The supervised combat test (`just tactical-play combat`, or
    /// `just tactical-wasm` in the browser).
    Combat,
    Diagnostic,
    General,
}

const ANIMATION_MISSION_COORDINATE_PREFIX: &str = "animation-";
/// The supervised combat test, on desktop and in the browser.
const COMBAT_MISSION_COORDINATE_PREFIXES: [&str; 2] = ["combat-", "browser-"];
const DIAGNOSTIC_MISSION_COORDINATE_PREFIX: &str = "diagnostic-";
const STANDALONE_DIAGNOSTIC_SITE_DISTANCE_M: u64 = 2_000;
const METERS_PER_GEOGRAPHIC_LATITUDE_DEGREE: f64 = 111_000.0;
const METERS_PER_UNBOUNDED_COORDINATE_UNIT: f64 = 1_000.0;

impl StandaloneMissionFamily {
    pub(super) fn from_mission_id(mission_id: &str) -> Result<Self, String> {
        let mission_id = adventuresim_core::mission::MissionId::new(mission_id)
            .map_err(|_| "Standalone mission ID has an invalid domain coordinate".to_owned())?;
        let (_, coordinate) = mission_id
            .as_str()
            .split_once(':')
            .expect("validated mission IDs contain a domain separator");
        if let Some(animation_coordinate) =
            coordinate.strip_prefix(ANIMATION_MISSION_COORDINATE_PREFIX)
        {
            if animation_coordinate.is_empty() {
                return Err("Animation mission ID has no coordinate".into());
            }
            Ok(Self::Animation)
        } else if let Some(combat_coordinate) = COMBAT_MISSION_COORDINATE_PREFIXES
            .iter()
            .find_map(|prefix| coordinate.strip_prefix(prefix))
        {
            if combat_coordinate.is_empty() {
                return Err("Combat mission ID has no coordinate".into());
            }
            Ok(Self::Combat)
        } else if let Some(diagnostic_coordinate) =
            coordinate.strip_prefix(DIAGNOSTIC_MISSION_COORDINATE_PREFIX)
        {
            if diagnostic_coordinate.is_empty() {
                return Err("Diagnostic mission ID has no coordinate".into());
            }
            Ok(Self::Diagnostic)
        } else {
            Ok(Self::General)
        }
    }

    pub(super) fn case_site_distance_m(self) -> u64 {
        match self {
            Self::Diagnostic => STANDALONE_DIAGNOSTIC_SITE_DISTANCE_M,
            Self::Animation | Self::Combat | Self::General => 0,
        }
    }
}

impl StandaloneMissionFamily {
    /// Equips the mission's player for the test it runs; ordinary and
    /// animation missions keep the character's own equipment.
    pub(super) fn equip_player(
        self,
        ctx: &spacetimedb::ReducerContext,
        character_id: u64,
    ) -> Result<(), String> {
        match self {
            Self::Combat => configure_combat_test_player(ctx, character_id),
            Self::Diagnostic => configure_diagnostic_player(ctx, character_id),
            Self::Animation | Self::General => Ok(()),
        }
    }
}

/// Gives the native diagnostic the two-handed weapon path its scripted attack
/// validates: a longsword, in plate. The standalone database is disposable, so
/// this may replace the seeded character's equipped roots without affecting
/// strategic state or player data.
fn configure_diagnostic_player(
    ctx: &spacetimedb::ReducerContext,
    character_id: u64,
) -> Result<(), String> {
    use adventuresim_core::equipment::LoadoutSlot;

    const LONGSWORD_LOADOUT: &[(&str, LoadoutSlot)] = &[
        ("linen_tunic", LoadoutSlot::Chest),
        ("linen_breeches", LoadoutSlot::LeftLeg),
        ("leather_boot", LoadoutSlot::LeftFoot),
        ("leather_boot", LoadoutSlot::RightFoot),
        ("morion", LoadoutSlot::Head),
        ("breastplate", LoadoutSlot::Chest),
        ("vambrace", LoadoutSlot::LeftArm),
        ("vambrace", LoadoutSlot::RightArm),
        ("longsword", LoadoutSlot::RightHand),
    ];

    crate::character::replace_development_loadout(ctx, character_id, LONGSWORD_LOADOUT)
}

/// Arms the combat test's player as the test's bandits are protected: padded
/// cloth, which a sword can cut through, and a longsword. Plate would turn
/// every bandit blade and leave the fight one-sided.
fn configure_combat_test_player(
    ctx: &spacetimedb::ReducerContext,
    character_id: u64,
) -> Result<(), String> {
    use adventuresim_core::equipment::LoadoutSlot;

    const PADDED_LONGSWORD_LOADOUT: &[(&str, LoadoutSlot)] = &[
        ("arming_cap", LoadoutSlot::Head),
        ("arming_doublet", LoadoutSlot::Chest),
        ("padded_chausses", LoadoutSlot::LeftLeg),
        ("padded_chausses", LoadoutSlot::RightLeg),
        ("leather_boot", LoadoutSlot::LeftFoot),
        ("leather_boot", LoadoutSlot::RightFoot),
        ("longsword", LoadoutSlot::RightHand),
    ];

    crate::character::replace_development_loadout(ctx, character_id, PADDED_LONGSWORD_LOADOUT)
}

pub(super) fn standalone_case_site_northward_offset(
    distance_m: u64,
    coordinates_are_geographic: bool,
) -> f64 {
    let coordinate_unit_m = if coordinates_are_geographic {
        METERS_PER_GEOGRAPHIC_LATITUDE_DEGREE
    } else {
        METERS_PER_UNBOUNDED_COORDINATE_UNIT
    };
    distance_m as f64 / coordinate_unit_m
}

pub(super) fn standalone_case_id(mission_id: &str) -> String {
    format!("case:standalone:{mission_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_mission_family_uses_an_exact_mission_tag() {
        assert_eq!(
            StandaloneMissionFamily::from_mission_id("mission:animation-demo").unwrap(),
            StandaloneMissionFamily::Animation
        );
        assert_eq!(
            StandaloneMissionFamily::from_mission_id("mission:ordinary").unwrap(),
            StandaloneMissionFamily::General
        );
        assert_eq!(
            StandaloneMissionFamily::from_mission_id("mission:diagnostic-demo").unwrap(),
            StandaloneMissionFamily::Diagnostic
        );
        for invalid in [
            "mission:",
            "mission:animation-",
            "mission:diagnostic-",
            "case:animation-demo",
            "animation-demo",
        ] {
            assert!(StandaloneMissionFamily::from_mission_id(invalid).is_err());
        }
    }

    #[test]
    fn diagnostic_standalone_missions_create_wilderness_case_sites() {
        assert_eq!(
            StandaloneMissionFamily::Diagnostic.case_site_distance_m(),
            STANDALONE_DIAGNOSTIC_SITE_DISTANCE_M
        );
        assert_eq!(StandaloneMissionFamily::Animation.case_site_distance_m(), 0);
        assert_eq!(
            standalone_case_site_northward_offset(
                STANDALONE_DIAGNOSTIC_SITE_DISTANCE_M,
                true,
            ),
            STANDALONE_DIAGNOSTIC_SITE_DISTANCE_M as f64
                / METERS_PER_GEOGRAPHIC_LATITUDE_DEGREE
        );
    }
}
