//! A block's own random display ticks.
pub trait Hooks {
    /// The client picked a block this part is attached to for a random display tick (vanilla's
    /// `Block.animateTick` override: a torch's flame, a campfire's smoke), after the tick's vanilla
    /// ones. `random` is a copy of the client's animate random as that pick found it; drawing from
    /// it moves no other pick's and no vanilla stream. Add particles with `add_particle` and play
    /// sounds through the `ClientHost`. The picks are vanilla's: up to 667 within 16 blocks and 667
    /// within 32 blocks of the player each client tick, so a block near the player is asked now and
    /// then, never every tick. Only blocks with such a part are told, unlike `block_animate_tick`,
    /// which hears every pick. A screen scene's blocks are not told.
    #[notes = r#"## A block's own display ticks

- **Block Part method `display_tick(host, event)`**: vanilla's `Block.animateTick` for the block the part is
  attached to, a mod's or vanilla's (`registrar.block_part(&block, MyBrazier)`). `event.state`, `event.pos` and
  `event.random` say what was picked. Prefer it to the global `block_animate_tick` for your own blocks: that one
  is told all 1,334 picks of a tick, air included, while this one costs nothing until one of your blocks is picked."#]
    #[hook(
        side = "client",
        contract = "listen",
        scope = "block",
        key = "state",
        cancellable = false,
        neoforge = "Block.animateTick",
        target = "horizon_client::game::native_hooks::block_animate_tick::Game<'_>::native_display_tick"
    )]
    fn display_tick(state: BlockState, pos: BlockPos, random: &mut LegacyRandom);
}
