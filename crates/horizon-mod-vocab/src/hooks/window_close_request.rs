//! The `window_close_request` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The player asked to close the game's window (its close button, or the system's shortcut),
    /// before the game saves and exits. `Flow::Cancel` keeps the game open: tell the player why,
    /// on a screen or in a toast, since the button does nothing they can see. Not asked for
    /// the menus' own Quit Game button, a `/stop`, a shutdown of the system or a window that
    /// closes while the game is still loading, and a second request made within five seconds of a
    /// canceled one closes the game anyway, so no mod can hold a player in it.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        cancellable = true,
        neoforge = "none (Java mods mix into Window.shouldClose)"
    )]
    fn window_close_request();
}
