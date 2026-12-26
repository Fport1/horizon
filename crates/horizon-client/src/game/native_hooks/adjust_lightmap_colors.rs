use super::*;

impl Game<'_> {
    /// The colours this client lights the world with, sky light by block light. A client mod may
    /// change them; only the picture follows.
    pub(in crate::game) fn native_adjust_lightmap_colors(
        &self,
        partial: f32,
        colors: &mut Vec<[f32; 3]>,
    ) {
        self.fire_adjust_lightmap_colors(partial, colors);
    }

    /// Gives the renderer the mods' lightmap for the frame lit by `sky`, or none: with no
    /// listener, and where the renderer has no table of its own to change.
    pub(in crate::game) fn mod_lightmap(
        &mut self,
        sky: &horizon_client::environment::Sky,
        partial: f32,
    ) {
        let Some(renderer) = self.renderer.as_ref() else {
            return;
        };
        let colors = mod_api::__private::listened(mod_api::HookId::AdjustLightmapColors)
            .then(|| {
                renderer.lightmap_colors(
                    sky,
                    self.darkness_lighting(partial),
                    self.night_vision_intensity(partial),
                    self.fog.block_light_flicker,
                    self.boss_overlay
                        .darken_amount(self.clock.fraction() as f32),
                )
            })
            .flatten()
            .and_then(|own| {
                let mut colors = own.clone();
                self.native_adjust_lightmap_colors(partial, &mut colors);
                (colors != own).then_some(colors)
            });
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_lightmap_colors(colors.as_deref());
        }
    }
}

#[cfg(test)]
mod tests {
    use mod_api::{AdjustLightmapColorsEvent, ClientHost, Hooks, ModEntry};
    use mod_platform::testing::with_mods;

    /// Keeps the light of blocks alone.
    struct NoSky;
    #[mod_api::__subscriptions]
    impl Hooks for NoSky {
        fn adjust_lightmap_colors(
            &self,
            _: &dyn ClientHost,
            event: &mut AdjustLightmapColorsEvent<'_>,
        ) {
            for sky in 1..16 {
                event.colors.copy_within(0..16, sky * 16);
            }
        }
    }

    #[test]
    #[ignore = "daily"]
    fn a_client_mod_changes_the_lightmaps_colours() {
        let mods: mod_api::Mods = vec![ModEntry::new("no_sky", Box::new(NoSky))].into();
        with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                let mut colors: Vec<_> = (0..256).map(|i| [i as f32 / 255.0; 3]).collect();
                game.native_adjust_lightmap_colors(0.0, &mut colors);
                assert!((0..256).all(|i| colors[i] == [(i % 16) as f32 / 255.0; 3]));
            });
        });
    }
}
