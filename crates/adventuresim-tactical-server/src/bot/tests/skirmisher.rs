//! The skirmisher tree's choice between shooting, falling back behind an
//! ally, and fighting hand to hand with its sidearm. These run the tree
//! without the equipment plugin, so a weapon change shows as the request the
//! tree makes, not as items moving between hands.

use super::*;
use crate::equipment::readiness::{ReadiedWeapon, ReadyingWeapon};

const SKIRMISHER_TREE: &str = "skirmisher.bt.ron";

/// Frames to let the tree reach a decision; long enough to outlast a failed
/// weapon change (`longest: 1 s`) and try again.
const DECISION_FRAMES: usize = 30;

/// Frames that end before an unanswered weapon change gives up (`longest:
/// 1 s` at 100 ms a frame).
const BEFORE_CHANGE_GIVES_UP: usize = 8;

/// What a bot did over a run of frames.
#[derive(Default)]
struct Observed {
    readied: Vec<ReadiedWeapon>,
    fell_back: bool,
}

impl Observed {
    fn record(&mut self, world: &World, actor: Entity) {
        if let Some(ReadyingWeapon(weapon)) = world.get::<ReadyingWeapon>(actor)
            && self.readied.last() != Some(weapon)
        {
            self.readied.push(*weapon);
        }
        self.fell_back |= world.entity(actor).contains::<FallingBack>();
    }
}

fn run(app: &mut App, actor: Entity) -> Observed {
    run_for(app, actor, DECISION_FRAMES)
}

fn run_for(app: &mut App, actor: Entity, frames: usize) -> Observed {
    let mut observed = Observed::default();
    for _ in 0..frames {
        advance_frame(app);
        observed.record(app.world(), actor);
    }
    observed
}

fn shots(app: &App) -> &[(Entity, Entity)] {
    &app.world().resource::<RecordedRangedAttacks>().0
}

fn spawn_archer(app: &mut App, position: Vec3) -> (Entity, Entity) {
    spawn_test_ranged_ai(
        app.world_mut(),
        SKIRMISHER_TREE,
        TacticalCombatSide::Enemy,
        position,
    )
}

fn spawn_target(app: &mut App, position: Vec3) -> Entity {
    spawn_test_target(app.world_mut(), TacticalCombatSide::Party, position)
}

#[test]
fn pressed_with_a_swordsman_nearby_the_archer_falls_back_behind_the_swordsman() {
    let mut app = test_app();
    let (archer, _) = spawn_archer(&mut app, Vec3::new(0.0, 0.0, 2.0));
    spawn_test_ai(
        app.world_mut(),
        TacticalCombatSide::Enemy,
        Vec3::new(2.0, 0.0, 0.0),
    );
    spawn_target(&mut app, Vec3::new(0.0, 0.0, -2.0));

    let observed = run(&mut app, archer);

    assert!(observed.fell_back);
    assert!(shots(&app).is_empty(), "it runs instead of shooting");
    assert!(observed.readied.is_empty());
}

#[test]
fn a_swordsman_too_far_off_to_reach_leaves_the_archer_shooting() {
    let mut app = test_app();
    let (archer, _) = spawn_archer(&mut app, Vec3::new(0.0, 0.0, 2.0));
    spawn_test_ai(
        app.world_mut(),
        TacticalCombatSide::Enemy,
        Vec3::new(30.0, 0.0, 0.0),
    );
    let target = spawn_target(&mut app, Vec3::new(0.0, 0.0, -2.0));

    let observed = run(&mut app, archer);

    assert!(!observed.fell_back);
    assert!(shots(&app).contains(&(archer, target)));
}

#[test]
fn pressed_with_no_one_to_hide_behind_the_archer_shoots_where_it_stands() {
    let mut app = test_app();
    let (archer, _) = spawn_archer(&mut app, Vec3::new(0.0, 0.0, 2.0));
    // An archer cannot screen another archer.
    spawn_archer(&mut app, Vec3::new(2.0, 0.0, 0.0));
    let target = spawn_target(&mut app, Vec3::new(0.0, 0.0, -2.0));

    let observed = run(&mut app, archer);

    assert!(!observed.fell_back);
    assert!(shots(&app).contains(&(archer, target)));
    assert!(observed.readied.is_empty(), "the bow is already in hand");
}

#[test]
fn an_opponent_within_arms_reach_makes_the_archer_draw_its_sidearm() {
    let mut app = test_app();
    let (archer, _) = spawn_archer(&mut app, Vec3::new(0.0, 0.0, 1.0));
    spawn_target(&mut app, Vec3::new(0.0, 0.0, -1.0));

    // Without the equipment plugin the sidearm never arrives; were it
    // missing, the archer would give up after a second and shoot point-blank.
    let observed = run_for(&mut app, archer, BEFORE_CHANGE_GIVES_UP);

    assert_eq!(observed.readied, [ReadiedWeapon::Sidearm]);
    assert!(shots(&app).is_empty());
}

#[test]
fn out_of_arrows_the_archer_draws_its_sidearm_instead_of_shooting() {
    let mut app = test_app();
    let (archer, arrows) = spawn_archer(&mut app, Vec3::new(0.0, 0.0, 3.0));
    app.world_mut().despawn(arrows);
    spawn_target(&mut app, Vec3::new(0.0, 0.0, -3.0));

    let observed = run(&mut app, archer);

    assert_eq!(observed.readied, [ReadiedWeapon::Sidearm]);
    assert!(!observed.fell_back);
    assert!(shots(&app).is_empty());
}

#[test]
fn a_drawn_sidearm_stays_out_until_the_opponent_backs_beyond_four_metres() {
    let mut app = test_app();
    // Mid-melee: sidearm in hand, arrows still carried.
    let archer = spawn_test_ai_running(
        app.world_mut(),
        SKIRMISHER_TREE,
        TacticalCombatSide::Enemy,
        Vec3::new(0.0, 0.0, 1.75),
    );
    give_arrows(app.world_mut(), archer);
    let target = spawn_target(&mut app, Vec3::new(0.0, 0.0, -1.75));

    let observed = run(&mut app, archer);
    assert!(
        observed.readied.is_empty(),
        "at 3.5 m it keeps fighting hand to hand"
    );

    app.world_mut()
        .get_mut::<Transform>(target)
        .unwrap()
        .translation = Vec3::new(0.0, 0.0, -4.0);
    let observed = run(&mut app, archer);
    assert_eq!(observed.readied, [ReadiedWeapon::Ranged]);
}
