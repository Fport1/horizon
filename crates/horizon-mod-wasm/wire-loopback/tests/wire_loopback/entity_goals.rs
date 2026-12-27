//! A module's mob goals: `EntityPart::collect_goals` hands the game each goal's handle and what
//! never changes about it, and every step runs in the module on the mob's own context.
use super::*;
use mod_api::{
    EntityPart, Goal, GoalContext, GoalCxBackend, GoalFlags, GoalRegistrarBackend, GoalStep,
    GoalTraits, LegacyRandom, LentGoal, LivingRef, MobRef, MoveToPathError, PathNode, RandomSource,
    SharedGoal,
};

struct World;
impl mod_api::Host for World {}
mod_api::impl_host_areas!(World);

/// The mob in hand, recording what the goal does to it.
struct Mob {
    random: LegacyRandom,
    seen: Vec<String>,
}
impl GoalCxBackend for Mob {
    fn host(&self) -> &dyn mod_api::Host {
        &World
    }
    fn mob(&self) -> MobRef {
        MobRef::new(mod_api::EntityRef::new(mod_api::WorldEpoch::new(3), 9))
    }
    fn random(&mut self) -> &mut LegacyRandom {
        &mut self.random
    }
    fn random_state(&self) -> LegacyRandom {
        self.random.clone()
    }
    fn set_random_state(&mut self, random: LegacyRandom) {
        self.random = random;
    }
    fn move_to(&mut self, at: [f64; 3], speed: f64) -> bool {
        self.seen.push(format!("move {at:?} {speed}"));
        true
    }
    fn move_to_path(&mut self, path: Vec<PathNode>, _: f64) -> Result<(), MoveToPathError> {
        self.seen.push(format!("path {}", path.len()));
        Err(MoveToPathError::Empty)
    }
    fn set_wanted_position(&mut self, at: [f64; 3], speed: f64) -> bool {
        self.seen.push(format!("fly {at:?} {speed}"));
        true
    }
    fn stop_navigation(&mut self) {
        self.seen.push("stop".into());
    }
    fn look_at(&mut self, at: [f64; 3]) {
        self.seen.push(format!("look {at:?}"));
    }
    fn set_target(&mut self, target: Option<LivingRef>) -> bool {
        self.seen.push(format!("target {}", target.is_some()));
        true
    }
    fn attack(&mut self, target: LivingRef) -> bool {
        self.seen.push(format!("attack {}", target.id()));
        true
    }
    fn jump(&mut self) {
        self.seen.push("jump".into());
    }
    fn delta_movement(&self) -> [f64; 3] {
        [0.0, 0.5, 0.0]
    }
    fn set_delta_movement(&mut self, velocity: [f64; 3]) -> bool {
        self.seen.push(format!("speed {velocity:?}"));
        true
    }
    fn add_delta_movement(&mut self, delta: [f64; 3]) -> bool {
        self.seen.push(format!("push {delta:?}"));
        true
    }
}

/// The game's selectors, as `RegistrarFor` in the client fills them.
#[derive(Default)]
struct Selectors(Vec<(bool, i32, LentGoal)>);
impl GoalRegistrarBackend for Selectors {
    fn add_goal(&mut self, _: i32, _: Box<dyn Goal>) {
        unreachable!("a module's goal is lent");
    }
    fn add_target_goal(&mut self, _: i32, _: Box<dyn Goal>) {
        unreachable!("a module's goal is lent");
    }
    fn add_shared_goal(
        &mut self,
        target: bool,
        priority: i32,
        traits: GoalTraits,
        name: &'static str,
        goal: Arc<dyn SharedGoal>,
    ) {
        (self.0).push((target, priority, LentGoal { traits, name, goal }));
    }
    fn mob_id(&self) -> &str {
        "minecraft:husk"
    }
}

/// Written against the backend: this guest is a native build, where `GoalRegistrar` and
/// `GoalContext` take the native way.
struct Charge(std::sync::atomic::AtomicU32);
impl SharedGoal for Charge {
    fn run_goal(&self, step: GoalStep, cx: &mut dyn GoalCxBackend) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        match step {
            GoalStep::CanUse => {
                let mut random = cx.random_state();
                let rolled = random.next_int_bound(1000).unwrap();
                cx.set_random_state(random);
                self.0.store(rolled as u32, Relaxed);
                cx.mob().entity().id() == 9
            }
            GoalStep::CanContinue => false,
            GoalStep::Start => cx.move_to([1.0, 2.0, 3.0], 1.5),
            GoalStep::Stop => {
                cx.stop_navigation();
                true
            }
            GoalStep::Tick => {
                let [x, y, z] = cx.delta_movement();
                cx.look_at([x, y, z]);
                cx.jump();
                cx.set_wanted_position([4.0, 5.0, 6.0], 0.5);
                cx.attack(LivingRef::new(cx.mob().entity()))
            }
        }
    }
}

struct Husk;
#[mod_api::horizon_part]
impl EntityPart for Husk {
    fn collect_goals(&self, goals: &mut dyn GoalRegistrarBackend) {
        assert_eq!(goals.mob_id(), "minecraft:husk");
        let traits = GoalTraits {
            flags: GoalFlags::MOVE.union(GoalFlags::LOOK),
            every_tick: true,
            interruptable: false,
        };
        let goal = || Arc::new(Charge(Default::default()));
        goals.add_shared_goal(false, 4, traits, "Charge", goal());
        goals.add_shared_goal(true, 1, traits, "Charge", goal());
    }
}

#[test]
fn a_modules_goals_run_on_the_mob_by_handle() {
    install_counter();
    let _phase = mod_api::__private::PhaseOwner::scope(mod_api::__private::ModPhase::World);
    let part = WasmHandler {
        index: guest::add_handler(vec![guest::view::<dyn EntityPart>(Arc::new(Husk))]),
        module: WasmMod::default(),
    };
    let mut selectors = Selectors::default();
    part.collect_goals(&mut selectors);
    let mut added = selectors.0;
    assert_eq!(
        added.iter().map(|(t, p, _)| (*t, *p)).collect::<Vec<_>>(),
        [(false, 4), (true, 1)]
    );
    let goal = &mut added[0].2;
    assert_eq!(goal.name(), "Charge");
    assert!(goal.flags().contains(GoalFlags::LOOK));
    assert!(goal.requires_update_every_tick() && !goal.is_interruptable());

    let mut mob = Mob {
        random: LegacyRandom::new(7),
        seen: Vec::new(),
    };
    let mut expected = LegacyRandom::new(7);
    expected.next_int_bound(1000).unwrap();
    assert!(goal.can_use(&mut GoalContext::new(&mut mob)));
    assert_eq!(mob.random.state(), expected.state(), "the mob's stream went on");
    let mut cx = GoalContext::new(&mut mob);
    assert!(!goal.can_continue(&mut cx));
    goal.start(&mut cx);
    goal.tick(&mut cx);
    goal.stop(&mut cx);
    drop(cx);
    assert_eq!(
        mob.seen,
        [
            "move [1.0, 2.0, 3.0] 1.5",
            "look [0.0, 0.5, 0.0]",
            "jump",
            "fly [4.0, 5.0, 6.0] 0.5",
            "attack 9",
            "stop"
        ]
    );
}
