use super::*;
use std::time::{Duration, Instant};

/// How long after a canceled request a second one closes the game whatever the mods answer.
const INSISTS: Duration = Duration::from_secs(5);

/// Whether a request made at `now` insists on the one a mod canceled at `last`.
fn insists(last: Option<Instant>, now: Instant) -> bool {
    last.is_some_and(|last| now.duration_since(last) < INSISTS)
}

impl Game<'_> {
    /// The player asked to close the game's window: a mod may keep the game open.
    pub(in crate::game) fn native_window_close_request(&mut self, canceled: &mut bool) {
        self.fire_window_close_request(canceled);
    }

    /// Whether a mod keeps the game open. The player's second request in five seconds is not
    /// asked.
    pub(in crate::game) fn window_close_canceled(&mut self) -> bool {
        if !mod_api::__private::listened(mod_api::HookId::WindowCloseRequest) {
            return false;
        }
        let now = Instant::now();
        if insists(self.window_close_canceled_at.take(), now) {
            return false;
        }
        let mut canceled = false;
        self.native_window_close_request(&mut canceled);
        if canceled {
            self.window_close_canceled_at = Some(now);
        }
        canceled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ClientHost, Flow, Hooks, ModEntry, WindowCloseRequestEvent};

    struct Stay;
    #[mod_api::__subscriptions]
    impl Hooks for Stay {
        fn window_close_request(
            &self,
            _: &mut dyn ClientHost,
            _: &mut WindowCloseRequestEvent,
        ) -> Flow {
            Flow::Cancel
        }
    }

    #[test]
    fn a_mod_keeps_the_window_open_until_the_player_insists() {
        let close = || {
            let mut answers = [false; 2];
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                answers = [game.window_close_canceled(), game.window_close_canceled()];
            });
            answers
        };
        assert_eq!(close(), [false, false], "no mod");
        let mods: mod_api::Mods = vec![ModEntry::new("stay", Box::new(Stay))].into();
        mod_platform::testing::with_mods(mods, || assert_eq!(close(), [true, false]));
        let now = Instant::now();
        assert!(!insists(Some(now), now + INSISTS), "a later one is asked again");
    }
}
