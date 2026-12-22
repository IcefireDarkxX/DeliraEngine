use glam::{Mat4, Vec3};

#[allow(non_upper_case_globals)]
pub const OPENGL_TO_WGPU_MATRIX: Mat4 = Mat4::from_cols_array(&[
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 1.0,
]);

#[derive(Debug, Clone, Copy)]
pub struct CameraRig {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            yaw: 0.6,
            pitch: 0.35,
            distance: 12.0,
            target: Vec3::new(0.0, 1.0, 0.0),
            fov_y: 60.0f32.to_radians(),
            near: 0.1,
            far: 500.0,
        }
    }
}

impl CameraRig {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        self.target
            + self.distance
                * Vec3::new(cp * self.yaw.sin(), self.pitch.sin(), cp * self.yaw.cos())
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.eye(), self.target, Vec3::Y)
    }

    pub fn projection(&self, aspect: f32) -> Mat4 {
        OPENGL_TO_WGPU_MATRIX * Mat4::perspective_rh(self.fov_y, aspect, self.near, self.far)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.projection(aspect) * self.view()
    }

    pub fn set_orbit(&mut self, yaw: f32, pitch: f32, distance: f32) {
        self.yaw = yaw;
        self.pitch = pitch.clamp(-1.5, 1.5);
        self.distance = distance.max(0.1);
    }

    pub fn look_at(&mut self, target: Vec3) {
        self.target = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eye_stays_at_distance_from_target() {
        let rig = CameraRig::default();
        let d = (rig.eye() - rig.target).length();
        assert!((d - rig.distance).abs() < 1e-4);
    }

    #[test]
    fn orbit_clamps_pitch_and_distance() {
        let mut rig = CameraRig::default();
        rig.set_orbit(0.0, 3.0, -5.0);
        assert!(rig.pitch <= 1.5);
        assert!(rig.distance >= 0.1);
    }
}
