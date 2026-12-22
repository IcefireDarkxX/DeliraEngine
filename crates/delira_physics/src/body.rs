use crate::shape::Shape;
use glam::{Quat, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BodyHandle(pub usize);

#[derive(Debug, Clone, Copy)]
pub struct BodyParams {
    pub shape: Shape,
    pub position: Vec3,
    pub rotation: Quat,
    pub density: f32,
    pub is_static: bool,
    pub restitution: f32,
    pub friction: f32,
    pub lin_vel: Vec3,
    pub ang_vel: Vec3,
}

impl Default for BodyParams {
    fn default() -> Self {
        Self {
            shape: Shape::Ball { radius: 0.5 },
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            density: 1.0,
            is_static: false,
            restitution: 0.0,
            friction: 0.6,
            lin_vel: Vec3::ZERO,
            ang_vel: Vec3::ZERO,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub shape: Shape,
    pub position: Vec3,
    pub rotation: Quat,
    pub lin_vel: Vec3,
    pub ang_vel: Vec3,
    pub mass: f32,
    pub inv_mass: f32,
    pub inv_inertia_local: Vec3,
    pub restitution: f32,
    pub friction: f32,
    pub is_static: bool,
}

impl Body {
    pub fn new(params: BodyParams) -> Self {
        let mass = params.density * params.shape.volume();
        let inertia = params.shape.inertia_diagonal(mass);
        let inv_inertia_local = if params.is_static || mass <= 0.0 {
            Vec3::ZERO
        } else {
            Vec3::new(
                1.0 / inertia.x.max(1e-9),
                1.0 / inertia.y.max(1e-9),
                1.0 / inertia.z.max(1e-9),
            )
        };
        Self {
            shape: params.shape,
            position: params.position,
            rotation: params.rotation.normalize(),
            lin_vel: params.lin_vel,
            ang_vel: params.ang_vel,
            mass,
            inv_mass: if !params.is_static && mass > 0.0 {
                1.0 / mass
            } else {
                0.0
            },
            inv_inertia_local,
            restitution: params.restitution.clamp(0.0, 1.0),
            friction: params.friction.max(0.0),
            is_static: params.is_static,
        }
    }

    pub fn set_static(&mut self, is_static: bool) {
        self.is_static = is_static;
        self.inv_mass = if is_static || self.mass <= 0.0 {
            0.0
        } else {
            1.0 / self.mass
        };
        self.inv_inertia_local = if is_static || self.mass <= 0.0 {
            Vec3::ZERO
        } else {
            let inertia = self.shape.inertia_diagonal(self.mass);
            Vec3::new(
                1.0 / inertia.x.max(1e-9),
                1.0 / inertia.y.max(1e-9),
                1.0 / inertia.z.max(1e-9),
            )
        };
        if is_static {
            self.lin_vel = Vec3::ZERO;
            self.ang_vel = Vec3::ZERO;
        }
    }

    pub fn apply_inv_inertia_world(&self, v: Vec3) -> Vec3 {
        if self.is_static {
            return Vec3::ZERO;
        }
        let local = self.rotation.conjugate() * v;
        let scaled = Vec3::new(
            local.x * self.inv_inertia_local.x,
            local.y * self.inv_inertia_local.y,
            local.z * self.inv_inertia_local.z,
        );
        self.rotation * scaled
    }

    pub fn aabb(&self) -> (Vec3, Vec3) {
        match self.shape {
            Shape::Ball { radius } => (
                self.position - Vec3::splat(radius),
                self.position + Vec3::splat(radius),
            ),
            Shape::Box { half_extents } => {
                let m = glam::Mat3::from_quat(self.rotation);
                let cols = [m.x_axis, m.y_axis, m.z_axis];
                let he = [half_extents.x, half_extents.y, half_extents.z];
                let mut ext = Vec3::ZERO;
                for i in 0..3 {
                    let mut e = 0.0;
                    for (j, col) in cols.iter().enumerate() {
                        e += col[i].abs() * he[j];
                    }
                    ext[i] = e;
                }
                (self.position - ext, self.position + ext)
            }
        }
    }

    pub fn vertices_world(&self) -> Option<[Vec3; 8]> {
        self.shape.local_vertices().map(|verts| {
            let mut out = [Vec3::ZERO; 8];
            for (i, v) in verts.iter().enumerate() {
                out[i] = self.position + self.rotation * *v;
            }
            out
        })
    }

    pub fn integrate(&mut self, dt: f32) {
        if self.is_static {
            return;
        }
        self.position += self.lin_vel * dt;
        let w = self.ang_vel;
        let wq = Quat::from_xyzw(w.x, w.y, w.z, 0.0);
        let p = wq * self.rotation;
        let h = 0.5 * dt;
        self.rotation = Quat::from_xyzw(
            self.rotation.x + h * p.x,
            self.rotation.y + h * p.y,
            self.rotation.z + h * p.z,
            self.rotation.w + h * p.w,
        )
        .normalize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_body_has_zero_inverse_mass() {
        let body = Body::new(BodyParams {
            is_static: true,
            ..Default::default()
        });
        assert_eq!(body.inv_mass, 0.0);
        assert_eq!(body.apply_inv_inertia_world(Vec3::X), Vec3::ZERO);
    }

    #[test]
    fn dynamic_body_mass_from_density() {
        let body = Body::new(BodyParams {
            shape: Shape::Ball { radius: 1.0 },
            density: 2.0,
            ..Default::default()
        });
        let expected = 2.0 * 4.0 / 3.0 * std::f32::consts::PI;
        assert!((body.mass - expected).abs() < 1e-4);
        assert!((body.inv_mass - 1.0 / expected).abs() < 1e-5);
    }

    #[test]
    fn rotated_box_aabb_conservative() {
        let body = Body::new(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::new(1.0, 2.0, 3.0),
            },
            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            ..Default::default()
        });
        let (min, max) = body.aabb();
        let ext = max - min;
        assert!(ext.x >= 4.0 - 1e-4 && ext.x <= 4.0 + 1e-3);
        assert!(ext.y >= 2.0 - 1e-4 && ext.y <= 2.0 + 1e-3);
    }
}
