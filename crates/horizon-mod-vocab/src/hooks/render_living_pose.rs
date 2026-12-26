//! The `render_living_pose` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Where a living entity's whole body is drawn this frame, moved and turned from where vanilla
    /// draws it: asked once a frame for each mob and player in view, this window's own included,
    /// right after `render_living_pre` when neither it nor a player's `render_player_pre` canceled.
    /// `entity` is its render state, as `render_living_pre` has it. `offset` starts at zero:
    /// blocks along the world's axes. `rotation` starts at `[0.0, 0.0, 0.0, 1.0]`: a quaternion
    /// (x, y, z, w) about the entity's feet in the world's axes, applied before `offset` moves
    /// it, over the turn of the body itself. A body that shivers, lies down or spins without a
    /// model of its own. Everything the entity draws moves with it: its armour, held items,
    /// vanilla's and the mods' layers, a registered renderer's model and the post hooks' draws.
    /// Its hitbox, shadow, name tag, flames, leash and the box it is culled by stay, so keep it
    /// near them. A value that is not finite, or a zero `rotation`, leaves the body where it is.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla LivingEntityRenderer.setupRotations; Java mods mix into it, or push the pose stack in RenderLivingEvent.Pre)"
    )]
    fn render_living_pose();
}
