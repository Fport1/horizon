use super::*;

impl Game<'_> {
    /// Where a living entity's whole body is drawn this frame: once a frame for each mob and
    /// player in view, right after its uncanceled `render_living_pre`, with its render state,
    /// `offset` (blocks along the world's axes, zero) and `rotation` (a quaternion about its feet,
    /// the identity).
    pub(in crate::game) fn native_render_living_pose(
        &self,
        entity: &MobRender<'_>,
        offset: &mut [f32; 3],
        rotation: &mut [f32; 4],
    ) {
        self.fire_render_living_pose(entity, offset, rotation);
    }
}
