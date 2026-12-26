//! The status a mod shows outside the game ([`RichPresence`]).

/// What `set_rich_presence` shows on the player's Discord profile in place of the game's own
/// "Horizon" activity. Images are named by the key they were uploaded under in the application's
/// Rich Presence assets. Every text is cut at Discord's 128 characters, and one under two
/// characters, which Discord refuses, is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct RichPresence {
    /// The application on Discord's developer portal whose name ("Playing ...") and images are
    /// shown: its numeric id. `None` is the game's own.
    pub application: Option<String>,
    /// The first line.
    pub details: Option<String>,
    /// The second line.
    pub state: Option<String>,
    /// The big image's key, and what it says under the mouse.
    pub large_image: Option<(String, String)>,
    /// The small image's key over its corner, and what it says under the mouse.
    pub small_image: Option<(String, String)>,
    /// The size of the player's group and the most it holds, after the second line.
    pub party: Option<(u32, u32)>,
    /// The Unix time in seconds the shown clock counts from. `None` counts from entering the
    /// world, as the game's own does.
    pub start: Option<u64>,
}

impl RichPresence {
    /// An activity with these two lines, under the game's own application.
    pub fn new(details: impl Into<String>, state: impl Into<String>) -> Self {
        Self {
            details: Some(details.into()),
            state: Some(state.into()),
            ..Self::default()
        }
    }

    /// Shows it under the application with this id.
    pub fn with_application(mut self, id: impl Into<String>) -> Self {
        self.application = Some(id.into());
        self
    }

    /// Sets the big image: its key and what it says under the mouse.
    pub fn with_large_image(mut self, key: impl Into<String>, text: impl Into<String>) -> Self {
        self.large_image = Some((key.into(), text.into()));
        self
    }

    /// Sets the small image: its key and what it says under the mouse.
    pub fn with_small_image(mut self, key: impl Into<String>, text: impl Into<String>) -> Self {
        self.small_image = Some((key.into(), text.into()));
        self
    }

    /// Shows a group of `size` players out of `max`.
    pub fn with_party(mut self, size: u32, max: u32) -> Self {
        self.party = Some((size, max));
        self
    }

    /// Counts the shown clock from `start`, in Unix seconds.
    pub fn with_start(mut self, start: u64) -> Self {
        self.start = Some(start);
        self
    }
}
