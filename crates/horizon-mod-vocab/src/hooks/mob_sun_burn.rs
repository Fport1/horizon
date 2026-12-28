//! The `mob_sun_burn` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// `entity`, a mob of the `#minecraft:burn_in_daylight` tag, is about to burn in the sun
    /// (`Mob.burnUndead`): it is day, it sees the sky, it is dry, and the draw vanilla makes for the
    /// light it stands in came up. Cancel and it neither catches fire nor wears its helmet this
    /// tick: a cloak against the sun, a season too cold to burn in, an eclipse. A type that never
    /// burns belongs in no such tag instead. Server-side.
    /// Beyond NeoForge: there is no counterpart (Java mods change `Mob.isSunBurnTick` with a mixin).
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        host = "read",
        neoforge = "none (vanilla Mob.isSunBurnTick; NeoForge adds no event for it)",
        cancellable = true
    )]
    fn mob_sun_burn();
}
