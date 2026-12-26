//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::*;

/// The client host's methods of the `rich_presence` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait RichPresenceClientHost {
    /// Side: client.
    /// Shows `presence` on the player's Discord profile in place of the game's own activity, as a
    /// modpack's presence mod does; `None` gives the game's own back. The last call of any mod
    /// wins and stays until the next. Call it when something changes or on a slow timer: only a
    /// change is sent, and Discord takes five in 20 seconds. The player's own switch (Extras,
    /// Discord presence) still turns all of it off, and a mod can't tell. False, changing nothing,
    /// when `application` is no application id, or for a splitscreen player past the first. Say
    /// nothing in it the player would not want everyone to read, such as a server's address.
    #[access(ClientSetup)]
    fn set_rich_presence(&mut self, presence: Option<&RichPresence>) -> bool;
}
