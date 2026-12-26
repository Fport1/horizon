//! The `adjust_lightmap_colors` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The colours this client lights the world with, once a frame while a world is drawn, after
    /// the sky, night vision, the darkness effect, a boss bar and the Brightness option have
    /// shaped them. `colors` holds 256 RGB colours from 0 to 1: the one of sky light `s` and
    /// block light `b` (0 to 15 each) is `colors[s * 16 + b]`. Write them to make a night darker,
    /// keep only what torches light, or tint a place: blocks, entities, particles and items take
    /// them alike. A component is clamped to 0..=1, and one that isn't finite, or a list no longer
    /// 256 long, keeps the game's own colours. It changes the picture only: light levels, mob
    /// spawning and the server keep theirs. Not asked with fullbright on, or while a resource
    /// pack's own `core/lightmap` shader draws the light. Later listeners see earlier listeners'
    /// writes. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "IDimensionSpecialEffects.adjustLightmapColors"
    )]
    fn adjust_lightmap_colors();
}
