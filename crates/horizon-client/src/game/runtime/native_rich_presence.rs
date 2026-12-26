//! `host.set_rich_presence(presence)`: a mod's words in place of the activity the hooks above the
//! engine show outside the game (Discord's).
use super::Game;
use horizon_hooks::ActivityCard;
use mod_api::RichPresence;

/// A Discord application id: a snowflake, 17 to 20 digits.
fn is_application(id: &str) -> bool {
    (17..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

fn card(presence: &RichPresence) -> Option<ActivityCard> {
    if !presence.application.as_deref().is_none_or(is_application) {
        return None;
    }
    Some(ActivityCard {
        application: presence.application.clone(),
        details: presence.details.clone(),
        state: presence.state.clone(),
        large_image: presence.large_image.clone(),
        small_image: presence.small_image.clone(),
        party: presence.party,
        start: presence.start,
    })
}

impl Game<'_> {
    pub(in crate::game) fn set_rich_presence(&mut self, presence: Option<&RichPresence>) -> bool {
        // One status per computer: P1's, as `report_activity`.
        if self.options.split_guest {
            return false;
        }
        let card = match presence.map(card) {
            Some(None) => return false,
            card => card.flatten(),
        };
        horizon_hooks::engine::activity_card(card);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_application_id_reaches_the_presence() {
        let presence = RichPresence::new("Day 7", "Exploring");
        assert_eq!(card(&presence).unwrap().details.as_deref(), Some("Day 7"));
        let named = |id: &str| card(&presence.clone().with_application(id));
        assert!(named("123456789012345678").is_some());
        for id in ["", "horizon", "12345678901234567x", "123456789012345678901"] {
            assert!(named(id).is_none(), "{id}");
        }
    }
}
