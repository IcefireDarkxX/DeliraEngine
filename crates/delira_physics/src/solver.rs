use crate::body::{Body, BodyHandle};
use crate::collision::Manifold;
use glam::{Mat3, Vec3};

pub const BAUMGARTE_BETA: f32 = 0.2;
pub const PENETRATION_SLOP: f32 = 0.005;
pub const RESTITUTION_THRESHOLD: f32 = 1.0;

pub fn solve3(m: Mat3, b: Vec3) -> Vec3 {
    let (c0, c1, c2) = (m.x_axis, m.y_axis, m.z_axis);
    let det = c0.dot(c1.cross(c2));
    if !det.is_finite() || det.abs() < 1e-12 {
        return Vec3::ZERO;
    }
    Vec3::new(
        b.dot(c1.cross(c2)) / det,
        c0.dot(b.cross(c2)) / det,
        c0.dot(c1.cross(b)) / det,
    )
}

pub fn apply_impulse(
    bodies: &mut [Body],
    h1: BodyHandle,
    h2: BodyHandle,
    r1: Vec3,
    r2: Vec3,
    impulse: Vec3,
) {
    {
        let b1 = &mut bodies[h1.0];
        b1.lin_vel -= impulse * b1.inv_mass;
        b1.ang_vel -= b1.apply_inv_inertia_world(r1.cross(impulse));
    }
    {
        let b2 = &mut bodies[h2.0];
        b2.lin_vel += impulse * b2.inv_mass;
        b2.ang_vel += b2.apply_inv_inertia_world(r2.cross(impulse));
    }
}

pub fn relative_velocity(b1: &Body, b2: &Body, r1: Vec3, r2: Vec3) -> Vec3 {
    let v1 = b1.lin_vel + b1.ang_vel.cross(r1);
    let v2 = b2.lin_vel + b2.ang_vel.cross(r2);
    v2 - v1
}

pub fn effective_mass(b1: &Body, b2: &Body, r1: Vec3, r2: Vec3, dir: Vec3) -> f32 {
    let rn1 = r1.cross(dir);
    let rn2 = r2.cross(dir);
    let k = b1.inv_mass + b2.inv_mass
        + b1.apply_inv_inertia_world(rn1).cross(r1).dot(dir)
        + b2.apply_inv_inertia_world(rn2).cross(r2).dot(dir);
    if k > 1e-9 {
        1.0 / k
    } else {
        0.0
    }
}

pub fn joint_effect_matrix(b1: &Body, b2: &Body, r1: Vec3, r2: Vec3) -> Mat3 {
    let mut cols = [Vec3::ZERO; 3];
    for (i, col) in cols.iter_mut().enumerate() {
        let e = Vec3::new(
            if i == 0 { 1.0 } else { 0.0 },
            if i == 1 { 1.0 } else { 0.0 },
            if i == 2 { 1.0 } else { 0.0 },
        );
        let rn1 = r1.cross(e);
        let rn2 = r2.cross(e);
        *col = e * (b1.inv_mass + b2.inv_mass)
            + b1.apply_inv_inertia_world(rn1).cross(r1)
            + b2.apply_inv_inertia_world(rn2).cross(r2);
    }
    Mat3::from_cols(cols[0], cols[1], cols[2])
}

pub fn angular_effect_matrix(b1: &Body, b2: &Body) -> Mat3 {
    let mut cols = [Vec3::ZERO; 3];
    for (i, col) in cols.iter_mut().enumerate() {
        let e = Vec3::new(
            if i == 0 { 1.0 } else { 0.0 },
            if i == 1 { 1.0 } else { 0.0 },
            if i == 2 { 1.0 } else { 0.0 },
        );
        *col = b1.apply_inv_inertia_world(e) + b2.apply_inv_inertia_world(e);
    }
    Mat3::from_cols(cols[0], cols[1], cols[2])
}

pub struct ContactConstraint {
    pub body1: BodyHandle,
    pub body2: BodyHandle,
    pub normal: Vec3,
    pub tangent1: Vec3,
    pub tangent2: Vec3,
    pub r1: Vec3,
    pub r2: Vec3,
    pub normal_mass: f32,
    pub tan1_mass: f32,
    pub tan2_mass: f32,
    pub bias: f32,
    pub restitution_bias: f32,
    pub friction: f32,
    pub normal_impulse: f32,
    pub tan1_impulse: f32,
    pub tan2_impulse: f32,
}

impl ContactConstraint {
    pub fn new(bodies: &[Body], manifold: &Manifold, point_index: usize, dt: f32) -> Self {
        let point = manifold.points[point_index];
        let b1 = &bodies[manifold.body1.0];
        let b2 = &bodies[manifold.body2.0];
        let n = manifold.normal.normalize();
        let r1 = point.point - b1.position;
        let r2 = point.point - b2.position;
        let tangent1 = if n.x.abs() < 0.9 {
            n.cross(Vec3::X).normalize()
        } else {
            n.cross(Vec3::Y).normalize()
        };
        let tangent2 = n.cross(tangent1).normalize();
        let v_rel = relative_velocity(b1, b2, r1, r2);
        let vn = v_rel.dot(n);
        let restitution = b1.restitution.max(b2.restitution);
        let restitution_bias = if vn < -RESTITUTION_THRESHOLD {
            -restitution * vn
        } else {
            0.0
        };
        let bias = BAUMGARTE_BETA / dt * (point.penetration - PENETRATION_SLOP).max(0.0);
        Self {
            body1: manifold.body1,
            body2: manifold.body2,
            normal: n,
            tangent1,
            tangent2,
            r1,
            r2,
            normal_mass: effective_mass(b1, b2, r1, r2, n),
            tan1_mass: effective_mass(b1, b2, r1, r2, tangent1),
            tan2_mass: effective_mass(b1, b2, r1, r2, tangent2),
            bias,
            restitution_bias,
            friction: (b1.friction * b2.friction).sqrt(),
            normal_impulse: 0.0,
            tan1_impulse: 0.0,
            tan2_impulse: 0.0,
        }
    }

    pub fn solve(&mut self, bodies: &mut [Body]) {
        {
            let b1 = &bodies[self.body1.0];
            let b2 = &bodies[self.body2.0];
            let vn = relative_velocity(b1, b2, self.r1, self.r2).dot(self.normal);
            let lambda = -self.normal_mass * (vn - self.restitution_bias - self.bias);
            let old = self.normal_impulse;
            self.normal_impulse = (old + lambda).max(0.0);
            let applied = self.normal_impulse - old;
            if applied != 0.0 {
                apply_impulse(
                    bodies,
                    self.body1,
                    self.body2,
                    self.r1,
                    self.r2,
                    self.normal * applied,
                );
            }
        }
        let max_friction = self.friction * self.normal_impulse;
        let mut new_t1 = self.tan1_impulse;
        let mut new_t2 = self.tan2_impulse;
        {
            let b1 = &bodies[self.body1.0];
            let b2 = &bodies[self.body2.0];
            let v_rel = relative_velocity(b1, b2, self.r1, self.r2);
            new_t1 -= self.tan1_mass * v_rel.dot(self.tangent1);
            new_t2 -= self.tan2_mass * v_rel.dot(self.tangent2);
        }
        let mag = (new_t1 * new_t1 + new_t2 * new_t2).sqrt();
        if mag > max_friction && mag > 1e-9 {
            let scale = max_friction / mag;
            new_t1 *= scale;
            new_t2 *= scale;
        }
        let applied1 = new_t1 - self.tan1_impulse;
        let applied2 = new_t2 - self.tan2_impulse;
        self.tan1_impulse = new_t1;
        self.tan2_impulse = new_t2;
        if applied1 != 0.0 {
            apply_impulse(
                bodies,
                self.body1,
                self.body2,
                self.r1,
                self.r2,
                self.tangent1 * applied1,
            );
        }
        if applied2 != 0.0 {
            apply_impulse(
                bodies,
                self.body1,
                self.body2,
                self.r1,
                self.r2,
                self.tangent2 * applied2,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::BodyParams;
    use crate::shape::Shape;

    #[test]
    fn solve3_recovers_known_solution() {
        let m = Mat3::from_cols(Vec3::new(2.0, 0.5, 0.0), Vec3::new(0.5, 3.0, 0.2), Vec3::new(0.0, 0.2, 4.0));
        let expected = Vec3::new(1.0, -2.0, 0.5);
        let b = m * expected;
        let result = solve3(m, b);
        assert!(result.abs_diff_eq(expected, 1e-4));
    }

    #[test]
    fn impulse_changes_relative_velocity_along_normal() {
        let mut bodies = vec![
            Body::new(BodyParams {
                shape: Shape::Ball { radius: 1.0 },
                position: Vec3::ZERO,
                ..Default::default()
            }),
            Body::new(BodyParams {
                shape: Shape::Ball { radius: 1.0 },
                position: Vec3::new(2.0, 0.0, 0.0),
                ..Default::default()
            }),
        ];
        let h1 = BodyHandle(0);
        let h2 = BodyHandle(1);
        let r1 = Vec3::new(1.0, 0.0, 0.0);
        let r2 = Vec3::new(-1.0, 0.0, 0.0);
        apply_impulse(&mut bodies, h1, h2, r1, r2, Vec3::X);
        assert!(bodies[0].lin_vel.x < 0.0);
        assert!(bodies[1].lin_vel.x > 0.0);
    }
}
