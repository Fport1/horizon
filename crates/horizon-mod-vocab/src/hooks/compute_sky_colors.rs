//! The `compute_sky_colors` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The colours of the sky this client draws, `partial` ticks past the last tick, after the
    /// dimension, the biome, the time, the weather and a lightning flash have shaped them. `sky` is
    /// the sky's RGB (the fog mixes it in, so the horizon follows); `sun` and `moon` are RGBA tints
    /// their pictures are multiplied by, white as they come in: a blue moon, a sun that fades, a sky
    /// that turns black for a scene. Only finite components in 0..=1 are accepted; any other write
    /// keeps that colour whole. A shader pack that draws its own sky takes `sky` alone. It changes the
    /// picture only: the time, the weather and the server keep theirs. Asked once a frame while a
    /// world is drawn; title panoramas skip it. Later listeners see earlier listeners' writes.
    /// Client-side.
    /// Beyond NeoForge: there is no counterpart (Java mods change `SkyRenderer` with a mixin).
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla SkyRenderer.extractRenderState; NeoForge adds no event for it)"
    )]
    fn compute_sky_colors();
}
