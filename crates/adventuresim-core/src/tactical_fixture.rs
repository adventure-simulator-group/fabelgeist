use std::collections::BTreeSet;
use std::num::NonZeroU32;
#[cfg(not(target_family = "wasm"))]
use std::path::Path;

use serde::Deserialize;

use crate::equipment::LoadoutSlot;

const ENEMY_FIXTURE_VERSION: u32 = 1;
const MAX_ENEMY_FIXTURE_BYTES: u64 = 16 * 1024;
const MAX_ENEMY_NAME_BYTES: usize = 64;
const MAX_LOADOUT_ITEMS: usize = 64;
/// The belt kit has two hip sheaths.
const MAX_SHEATHED_WEAPONS: usize = 2;
const MAX_CARRIED_ITEMS: usize = 16;
const MAX_CARRIED_QUANTITY: u32 = 999;
const BEHAVIOR_TREE_EXTENSION: &str = ".bt.ron";

/// A versioned standalone tactical roster. Environment inputs are intentionally
/// absent: callers choose terrain and enemies through independent files.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TacticalEnemyFixture {
    version: u32,
    enemies: Vec<TacticalEnemySpec>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TacticalEnemySpec {
    pub name: String,
    pub behavior_tree: BehaviorTreeFile,
    pub add_basic_clothing: bool,
    pub loadout: Vec<TacticalEnemyItem>,
    /// Sheathable weapons worn sheathed at the hips on a belt, ready to draw.
    #[serde(default)]
    pub sheathed: Vec<String>,
    /// Items carried unequipped, such as arrows.
    #[serde(default)]
    pub carried: Vec<TacticalEnemyCarriedItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TacticalEnemyItem {
    pub item_id: String,
    pub slot: LoadoutSlot,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TacticalEnemyCarriedItem {
    pub item_id: String,
    pub quantity: NonZeroU32,
}

/// File name of a behaviour tree in `content/tactical/ai/`, such as
/// `always_dodge.bt.ron`. Only lowercase ASCII letters, digits, and
/// underscores may precede the `.bt.ron` extension, so the name can never
/// leave that directory.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(try_from = "String")]
pub struct BehaviorTreeFile(String);

impl BehaviorTreeFile {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for BehaviorTreeFile {
    type Error = String;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let valid = name
            .strip_suffix(BEHAVIOR_TREE_EXTENSION)
            .is_some_and(|stem| {
                !stem.is_empty()
                    && stem.bytes().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                    })
            });
        if valid {
            Ok(Self(name))
        } else {
            Err(format!(
                "behavior tree '{name}' must be a lowercase snake_case file name ending in {BEHAVIOR_TREE_EXTENSION}"
            ))
        }
    }
}

impl TacticalEnemyFixture {
    pub fn parse(yaml: &str) -> Result<Self, String> {
        if yaml.is_empty() || yaml.len() as u64 > MAX_ENEMY_FIXTURE_BYTES {
            return Err("enemy fixture must contain between 1 byte and 16 KiB".into());
        }
        let fixture: Self = serde_saphyr::from_str(yaml)
            .map_err(|error| format!("enemy fixture is not valid YAML: {error}"))?;
        fixture.validate()?;
        Ok(fixture)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn load(path: &Path) -> Result<Self, String> {
        let length = std::fs::metadata(path)
            .map_err(|error| format!("could not inspect {}: {error}", path.display()))?
            .len();
        if length == 0 || length > MAX_ENEMY_FIXTURE_BYTES {
            return Err("enemy fixture must contain between 1 byte and 16 KiB".into());
        }
        let yaml = std::fs::read_to_string(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        Self::parse(&yaml).map_err(|error| format!("{}: {error}", path.display()))
    }

    #[must_use]
    pub fn enemies(&self) -> &[TacticalEnemySpec] {
        &self.enemies
    }

    #[must_use]
    pub fn enemy_count(&self) -> u32 {
        u32::try_from(self.enemies.len()).expect("validated enemy fixtures fit in u32")
    }

    #[must_use]
    pub fn enemy_named(&self, name: &str) -> Option<&TacticalEnemySpec> {
        self.enemies.iter().find(|enemy| enemy.name == name)
    }

    fn validate(&self) -> Result<(), String> {
        if self.version != ENEMY_FIXTURE_VERSION {
            return Err(format!(
                "enemy fixture version must be {ENEMY_FIXTURE_VERSION}, got {}",
                self.version
            ));
        }
        if self.enemies.is_empty()
            || self.enemies.len() > crate::threat_escalation::MAX_MOB_COUNT as usize
        {
            return Err(format!(
                "enemy fixture must define between 1 and {} enemies",
                crate::threat_escalation::MAX_MOB_COUNT
            ));
        }
        let mut names = BTreeSet::new();
        for enemy in &self.enemies {
            if enemy.name.trim() != enemy.name
                || enemy.name.is_empty()
                || enemy.name.len() > MAX_ENEMY_NAME_BYTES
            {
                return Err(format!(
                    "enemy names must contain 1 through {MAX_ENEMY_NAME_BYTES} bytes without surrounding whitespace"
                ));
            }
            if !names.insert(enemy.name.as_str()) {
                return Err(format!("enemy name '{}' is duplicated", enemy.name));
            }
            if enemy.loadout.len() > MAX_LOADOUT_ITEMS {
                return Err(format!(
                    "enemy '{}' has more than {MAX_LOADOUT_ITEMS} loadout items",
                    enemy.name
                ));
            }
            enemy.validate_items()?;
        }
        Ok(())
    }
}

impl TacticalEnemySpec {
    fn validate_items(&self) -> Result<(), String> {
        if self.sheathed.len() > MAX_SHEATHED_WEAPONS {
            return Err(format!(
                "enemy '{}' sheathes more than {MAX_SHEATHED_WEAPONS} weapons",
                self.name
            ));
        }
        if self.carried.len() > MAX_CARRIED_ITEMS {
            return Err(format!(
                "enemy '{}' carries more than {MAX_CARRIED_ITEMS} item stacks",
                self.name
            ));
        }
        let item_ids = self
            .loadout
            .iter()
            .map(|item| item.item_id.as_str())
            .chain(self.sheathed.iter().map(String::as_str))
            .chain(self.carried.iter().map(|item| item.item_id.as_str()));
        for item_id in item_ids {
            if item_id.is_empty()
                || !item_id
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
            {
                return Err(format!(
                    "enemy '{}' has invalid item ID '{item_id}'",
                    self.name
                ));
            }
        }
        if let Some(weapon) = self
            .sheathed
            .iter()
            .find(|weapon| !crate::item_catalog::is_sheathable_weapon(weapon))
        {
            return Err(format!(
                "enemy '{}' cannot sheathe '{weapon}', which is not a sheathable weapon",
                self.name
            ));
        }
        if let Some(item) = self
            .carried
            .iter()
            .find(|item| item.quantity.get() > MAX_CARRIED_QUANTITY)
        {
            return Err(format!(
                "enemy '{}' carries more than {MAX_CARRIED_QUANTITY} of '{}'",
                self.name, item.item_id
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enemy_fixture_parses_a_declarative_roster() {
        let fixture = TacticalEnemyFixture::parse(
            r#"
version: 1
enemies:
  - name: Dodger
    behavior_tree: always_dodge.bt.ron
    add_basic_clothing: true
    loadout:
      - item_id: morion
        slot: head
"#,
        )
        .unwrap();

        assert_eq!(fixture.enemies().len(), 1);
        assert_eq!(
            fixture
                .enemy_named("Dodger")
                .unwrap()
                .behavior_tree
                .as_str(),
            "always_dodge.bt.ron"
        );
        assert_eq!(fixture.enemies()[0].loadout[0].slot, LoadoutSlot::Head);
    }

    #[test]
    fn enemy_fixture_rejects_duplicate_names_and_unknown_fields() {
        let duplicate = r#"
version: 1
enemies:
  - &enemy
    name: Duplicate
    behavior_tree: passive.bt.ron
    add_basic_clothing: false
    loadout: []
  - *enemy
"#;
        assert!(TacticalEnemyFixture::parse(duplicate).is_err());

        let unknown = r#"
version: 1
environment: dense-woodland
enemies: []
"#;
        assert!(TacticalEnemyFixture::parse(unknown).is_err());

        let escaping = r#"
version: 1
enemies:
  - name: Escapee
    behavior_tree: ../passive.bt.ron
    add_basic_clothing: false
    loadout: []
"#;
        assert!(TacticalEnemyFixture::parse(escaping).is_err());
    }

    #[test]
    fn committed_enemy_fixtures_are_valid_and_keep_animation_roster_in_yaml() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tactical-enemies");
        for name in ["passive-bandit.yaml", "standard-bandit.yaml"] {
            let fixture = TacticalEnemyFixture::load(&root.join(name)).unwrap();
            assert_eq!(fixture.enemies().len(), 1);
        }
        let animation = TacticalEnemyFixture::load(&root.join("animation-demo.yaml")).unwrap();
        assert_eq!(animation.enemies().len(), 5);
        assert_eq!(
            animation
                .enemy_named("Munition Dodger")
                .unwrap()
                .behavior_tree
                .as_str(),
            "always_dodge.bt.ron"
        );
    }
}
