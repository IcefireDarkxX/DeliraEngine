use crate::body::{Body, BodyHandle};
use crate::solver::{
    apply_impulse, angular_effect_matrix, joint_effect_matrix, relative_velocity, solve3,

};
use glam::{Quat, Vec3};

const JOINT_BETA: f32 = 0.4;

#[derive(Debug, Clone, Copy)]
pub enum JointKind {
    Spherical,
    Fixed { relative_rotation: Quat },
}

#[derive(Debug, Clone, Copy)]
pub struct Joint {
    pub body1: BodyHandle,
    pub body2: BodyHandle,
    pub anchor1: Vec3,
    pub anchor2: Vec3,
    pub kind: JointKind,
}

impl Joint {
    pub fn spherical(body1: BodyHandle, body2: BodyHandle, anchor1: Vec3, anchor2: Vec3) -> Self {
        Self {
            body1,
            body2,
            anchor1,
            anchor2,
            kind: JointKind::Spherical,
        }
    }

    pub fn fixed(
        bodies: &[Body],
        body1: BodyHandle,
        body2: BodyHandle,
        anchor1: Vec3,
        anchor2: Vec3,
    ) -> Self {
        let relative_rotation = bodies[body1.0].rotation.conjugate() * bodies[body2.0].rotation;
        Self {
            body1,
            body2,
            anchor1,
            anchor2,
            kind: JointKind::Fixed { relative_rotation },
        }
    }

    pub fn solve(&self, bodies: &mut [Body], dt: f32) {
        let (h1, h2) = (self.body1, self.body2);
        let (p1, q1) = (bodies[h1.0].position, bodies[h1.0].rotation);
        let (p2, q2) = (bodies[h2.0].position, bodies[h2.0].rotation);
        let r1 = q1 * self.anchor1;
        let r2 = q2 * self.anchor2;
        let c = (p2 + r2) - (p1 + r1);
        let bias = -JOINT_BETA / dt * c;
        let rhs = {
            let b1 = &bodies[h1.0];
            let b2 = &bodies[h2.0];
            bias - relative_velocity(b1, b2, r1, r2)
        };
        let k = {
            let b1 = &bodies[h1.0];
            let b2 = &bodies[h2.0];
            joint_effect_matrix(b1, b2, r1, r2)
        };
        let lambda = solve3(k, rhs);
        apply_impulse(bodies, h1, h2, r1, r2, lambda);

        if let JointKind::Fixed { relative_rotation } = self.kind {
            let (q1, q2) = (bodies[h1.0].rotation, bodies[h2.0].rotation);
            let desired = q1 * relative_rotation;
            let mut q_err = (q2 * desired.conjugate()).normalize();
            if q_err.w < 0.0 {
                q_err = Quat::from_xyzw(-q_err.x, -q_err.y, -q_err.z, -q_err.w);
            }
            let w = q_err.w.clamp(-1.0, 1.0);
            let angle = 2.0 * w.acos();
            let sin_half = (1.0 - w * w).max(0.0).sqrt();
            let error = if sin_half < 1e-6 {
                Vec3::ZERO
            } else {
                Vec3::new(q_err.x, q_err.y, q_err.z) / sin_half * angle
            };
            let w_rel = bodies[h2.0].ang_vel - bodies[h1.0].ang_vel;
            let w_target = -JOINT_BETA / dt * error;
            let rhs_ang = w_target - w_rel;
            let k_ang = {
                let b1 = &bodies[h1.0];
                let b2 = &bodies[h2.0];
                angular_effect_matrix(b1, b2)
            };
            let lambda_ang = solve3(k_ang, rhs_ang);
            {
                let b1 = &mut bodies[h1.0];
                b1.ang_vel -= b1.apply_inv_inertia_world(lambda_ang);
            }
            {
                let b2 = &mut bodies[h2.0];
                b2.ang_vel += b2.apply_inv_inertia_world(lambda_ang);
            }
        }
    }
}
