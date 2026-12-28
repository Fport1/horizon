//! The `dragon_layers` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The pictures drawn over the ender dragon `entity` this frame, in order, after its skin and
    /// under its glowing eyes: push the texture of each (`mymod:entity/dragon/frost`, a file of the
    /// dragon's own layout among the entity textures), with a colour that tints it. Clear texels
    /// leave what is below; they take the light and the red flash of the body and none is drawn while
    /// it dies. At most 8 are drawn, and one the game did not load is left out. Entity layers
    /// (`register_entity_layers`) refuse the dragon, which draws through a route of its own.
    /// Client-side.
    /// Beyond NeoForge: there is no counterpart (Java mods add to `EnderDragonRenderer` with a mixin).
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (EntityRenderersEvent.AddLayers takes living renderers only, and the dragon's is none)"
    )]
    fn dragon_layers();
}
