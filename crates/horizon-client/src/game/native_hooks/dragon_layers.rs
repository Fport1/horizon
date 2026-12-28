use super::*;

impl Game<'_> {
    /// The pictures client mods draw over the ender dragon `entity`, each with its tint.
    pub(in crate::game) fn native_dragon_layers(
        &self,
        entity: EntityRef,
        layers: &mut Vec<(mod_api::Identifier, [f32; 4])>,
    ) {
        self.fire_dragon_layers(entity, layers);
    }

    /// The atlas regions and colours of dragon `id`'s layers; none is asked for without a
    /// listener.
    pub(in crate::game) fn dragon_layer_sprites(&self, id: u32) -> Vec<([f32; 4], u32)> {
        /// The most layers drawn, as the hook says.
        const LAYERS: usize = 8;
        if !mod_api::__private::listened(mod_api::HookId::DragonLayers) {
            return Vec::new();
        }
        let Some(epoch) = self.native_lifecycle.epoch() else {
            return Vec::new();
        };
        let mut layers = Vec::new();
        self.native_dragon_layers(EntityRef::new(epoch, id), &mut layers);
        (layers.into_iter().take(LAYERS))
            .filter_map(|(texture, tint)| {
                let sprite = self.gui.atlas.sprites.get(texture.to_string().as_str())?;
                let color = tint.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
                Some((
                    [sprite.u0, sprite.v0, sprite.u1, sprite.v1],
                    u32::from_le_bytes(color),
                ))
            })
            .collect()
    }
}
