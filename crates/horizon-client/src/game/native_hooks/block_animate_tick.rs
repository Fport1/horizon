use super::*;
use crate::game::api_values::block_state::block_listens;
use horizon_core::position::BlockPos;
use mod_api::__private::{has_scoped_hook, listened};
use mod_api::HookId;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// The client picked the block `state` at `pos` for a random display
    /// tick (vanilla's `Block.animateTick`): told after the tick's vanilla
    /// animate ticks, in pick order. `random` is a copy of the client's
    /// animate random as the pick found it. Client-side.
    pub(in crate::game) fn native_block_animate_tick(
        &mut self,
        state: BlockStateId,
        pos: [i32; 3],
        random: &mut LegacyRandom,
    ) {
        self.fire_block_animate_tick(state, pos, random);
    }

    /// The same pick, for the parts attached to its block.
    pub(in crate::game) fn native_display_tick(
        &mut self,
        call: super::fire::DisplayTickCall<'_>,
    ) {
        self.fire_display_tick(call);
    }

    /// Whether a mod hears any animate pick, so the tick has to record them.
    pub(in crate::game) fn animate_picks_heard() -> bool {
        listened(HookId::BlockAnimateTick) || has_scoped_hook(HookId::DisplayTick)
    }

    /// Tell `block_animate_tick` listeners and the picked blocks' `display_tick` parts the tick's
    /// animate picks, in pick order. Called only when a mod listens; the picks were collected
    /// during `ClientLevel.animateTick`'s selection.
    pub(in crate::game) fn fire_block_animate_picks(
        &mut self,
        picks: Vec<horizon_client::animate_tick::AnimatePick>,
    ) {
        let all = listened(HookId::BlockAnimateTick);
        for mut pick in picks {
            if block_listens(HookId::DisplayTick, pick.state) {
                // Each listener kind draws from the pick's own random.
                let mut random = pick.random.clone();
                let [x, y, z] = pick.pos;
                self.native_display_tick(super::fire::DisplayTickCall {
                    state: pick.state,
                    pos: BlockPos::new(x, y, z),
                    random: &mut random,
                });
            }
            if all {
                self.native_block_animate_tick(pick.state, pick.pos, &mut pick.random);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use horizon_core::random::RandomSource;
    use mod_api::{BlockAnimateTickEvent, ClientHost, Hooks, ModEntry};
    use mod_platform::testing::with_mods;
    use std::sync::{Arc, Mutex};

    /// What the mod heard: (pos, the random's first draw) per pick.
    type Log = Arc<Mutex<Vec<([i32; 3], i64)>>>;

    struct Ambient(Log);
    #[mod_api::__subscriptions]
    impl Hooks for Ambient {
        fn block_animate_tick(
            &self,
            _: &mut dyn ClientHost,
            event: &mut BlockAnimateTickEvent<'_>,
        ) {
            let draw = event.random.next_long();
            self.0.lock().unwrap().push((event.pos, draw));
        }
    }

    /// Picks reach a listening mod in order, each with its own random copy:
    /// drawing from one pick's copy moves no other pick's.
    #[test]
    #[ignore = "daily"]
    fn block_animate_picks_reach_a_listening_mod_in_order() {
        let log: Log = Arc::default();
        let mods: mod_api::Mods =
            vec![ModEntry::new("ambient", Box::new(Ambient(log.clone())))].into();
        with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_game(|game| {
                game.options.execution_role = ExecutionRole::Client;
                let air = game.res.facts().air;
                let picks = vec![
                    horizon_client::animate_tick::AnimatePick {
                        state: air,
                        pos: [1, 64, 2],
                        random: LegacyRandom::new(7),
                    },
                    horizon_client::animate_tick::AnimatePick {
                        state: air,
                        pos: [3, 65, 4],
                        random: LegacyRandom::new(7),
                    },
                ];
                game.fire_block_animate_picks(picks);
            });
        });
        let expected = LegacyRandom::new(7).next_long();
        assert_eq!(
            *log.lock().unwrap(),
            [([1, 64, 2], expected), ([3, 65, 4], expected)]
        );
    }

    /// A part hears the picks of the block it is attached to alone, with the pick's own random,
    /// while no mod listens to every pick.
    #[test]
    fn a_block_part_hears_only_its_own_blocks_display_ticks() {
        use mod_api::{BlockPart, DisplayTickEvent, Registrar};

        struct Smoke(Log);
        #[mod_api::horizon_part]
        impl BlockPart for Smoke {
            fn display_tick(&self, _: &mut dyn ClientHost, event: &mut DisplayTickEvent<'_>) {
                let pos = [event.pos.x, event.pos.y, event.pos.z];
                let draw = event.random.next_long();
                self.0.lock().unwrap().push((pos, draw));
            }
        }
        struct Register(Log);
        #[mod_api::__subscriptions]
        impl Hooks for Register {
            fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
                let stone = r.block_key("minecraft:stone");
                r.block_part(stone, Smoke(self.0.clone()));
            }
        }
        let log: Log = Arc::default();
        let mods: mod_api::Mods =
            vec![ModEntry::new("smoke", Box::new(Register(log.clone())))].into();
        with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                game.options.execution_role = ExecutionRole::Client;
                let state = |name: &str| game.pack.assets.registry.default_state(name).unwrap();
                let pick = |name: &str, pos| horizon_client::animate_tick::AnimatePick {
                    state: state(name),
                    pos,
                    random: LegacyRandom::new(7),
                };
                let picks = vec![
                    pick("minecraft:dirt", [1, 64, 2]),
                    pick("minecraft:stone", [3, 65, 4]),
                    pick("minecraft:air", [5, 66, 6]),
                ];
                assert!(Game::animate_picks_heard());
                game.fire_block_animate_picks(picks);
            });
        });
        let expected = LegacyRandom::new(7).next_long();
        assert_eq!(*log.lock().unwrap(), [([3, 65, 4], expected)]);
    }
}
