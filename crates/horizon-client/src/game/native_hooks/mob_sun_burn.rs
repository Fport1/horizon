use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// Mob `entity` is about to burn in the sun (`Mob.burnUndead`). Set `cancel` and it doesn't
    /// this tick.
    pub(in crate::game) fn native_mob_sun_burn(&self, entity: EntityRef, cancel: &mut bool) {
        self.fire_mob_sun_burn(entity, cancel);
    }
}
