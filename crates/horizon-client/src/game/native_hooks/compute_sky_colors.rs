use super::*;

impl Game<'_> {
    /// The sky's colour and the tints of the sun and the moon. A client mod may change them; only
    /// the picture follows.
    pub(in crate::game) fn native_compute_sky_colors(
        &self,
        partial: f32,
        sky: &mut [f32; 3],
        sun: &mut [f32; 4],
        moon: &mut [f32; 4],
    ) {
        self.fire_compute_sky_colors(partial, sky, sun, moon);
    }

    /// Lets the mods change `sky`'s colour, and answers the tints of the sun and the moon. A
    /// colour that isn't finite and in 0..=1 keeps the game's.
    pub(in crate::game) fn mod_sky_colors(
        &self,
        partial: f32,
        sky: &mut horizon_client::environment::Sky,
    ) -> [[f32; 4]; 2] {
        const WHITE: [f32; 4] = [1.0; 4];
        let good = |color: &[f32]| color.iter().all(|c| (0.0..=1.0).contains(c));
        let (mut color, mut sun, mut moon) = (sky.sky_color, WHITE, WHITE);
        self.native_compute_sky_colors(partial, &mut color, &mut sun, &mut moon);
        if good(&color) {
            sky.sky_color = color;
        }
        [sun, moon].map(|tint| if good(&tint) { tint } else { WHITE })
    }
}

#[cfg(test)]
mod tests {
    use mod_api::{ClientHost, ComputeSkyColorsEvent, Hooks, ModEntry};
    use mod_platform::testing::with_mods;

    /// A black sky with a blue moon, and a sun no colour can be.
    struct BlueMoon;
    #[mod_api::__subscriptions]
    impl Hooks for BlueMoon {
        fn compute_sky_colors(&self, _: &dyn ClientHost, event: &mut ComputeSkyColorsEvent<'_>) {
            *event.sky = [0.0; 3];
            *event.sun = [f32::NAN; 4];
            *event.moon = [0.5, 0.8, 1.0, 1.0];
        }
    }

    #[test]
    #[ignore = "daily"]
    fn a_client_mod_colours_the_sky_and_its_bodies() {
        let mods: mod_api::Mods = vec![ModEntry::new("blue_moon", Box::new(BlueMoon))].into();
        with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                let (mut sky, mut sun, mut moon) = ([0.4; 3], [1.0; 4], [1.0; 4]);
                game.native_compute_sky_colors(0.0, &mut sky, &mut sun, &mut moon);
                assert_eq!((sky, moon), ([0.0; 3], [0.5, 0.8, 1.0, 1.0]));
                assert!(sun[0].is_nan(), "`mod_sky_colors` keeps the game's");
            });
        });
    }
}
