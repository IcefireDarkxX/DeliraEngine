use crate::body::{Body, BodyHandle, BodyParams};
use crate::collision::{generate_manifolds, Manifold};
use crate::joint::Joint;
use crate::solver::ContactConstraint;
use glam::Vec3;
use std::collections::HashSet;

pub struct PhysicsWorld {
    bodies: Vec<Body>,
    joints: Vec<Joint>,
    connected_pairs: HashSet<(usize, usize)>,
    pub gravity: Vec3,
    pub velocity_iterations: usize,
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsWorld {
    pub fn new() -> Self {
        Self {
            bodies: Vec::new(),
            joints: Vec::new(),
            connected_pairs: HashSet::new(),
            gravity: Vec3::new(0.0, -9.81, 0.0),
            velocity_iterations: 8,
        }
    }

    pub fn spawn_body(&mut self, params: BodyParams) -> BodyHandle {
        let handle = BodyHandle(self.bodies.len());
        self.bodies.push(Body::new(params));
        handle
    }

    fn register_connection(&mut self, body1: BodyHandle, body2: BodyHandle) {
        let pair = if body1.0 < body2.0 {
            (body1.0, body2.0)
        } else {
            (body2.0, body1.0)
        };
        self.connected_pairs.insert(pair);
    }

    pub fn add_spherical_joint(
        &mut self,
        body1: BodyHandle,
        body2: BodyHandle,
        anchor1: Vec3,
        anchor2: Vec3,
    ) {
        self.joints
            .push(Joint::spherical(body1, body2, anchor1, anchor2));
        self.register_connection(body1, body2);
    }

    pub fn add_fixed_joint(
        &mut self,
        body1: BodyHandle,
        body2: BodyHandle,
        anchor1: Vec3,
        anchor2: Vec3,
    ) {
        self.joints
            .push(Joint::fixed(&self.bodies, body1, body2, anchor1, anchor2));
        self.register_connection(body1, body2);
    }

    pub fn body(&self, handle: BodyHandle) -> &Body {
        &self.bodies[handle.0]
    }

    pub fn body_mut(&mut self, handle: BodyHandle) -> &mut Body {
        &mut self.bodies[handle.0]
    }

    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }

    pub fn joints(&self) -> &[Joint] {
        &self.joints
    }

    pub fn step(&mut self, dt: f32) {
        for body in &mut self.bodies {
            if !body.is_static {
                body.lin_vel += self.gravity * dt;
            }
        }
        let mut manifolds = generate_manifolds(&self.bodies);
        manifolds.retain(|m| {
            let a = m.body1.0.min(m.body2.0);
            let b = m.body1.0.max(m.body2.0);
            !self.connected_pairs.contains(&(a, b))
        });
        let mut constraints = build_constraints(&self.bodies, &manifolds, dt);
        for _ in 0..self.velocity_iterations {
            for c in &mut constraints {
                c.solve(&mut self.bodies);
            }
            for joint in &self.joints {
                joint.solve(&mut self.bodies, dt);
            }
        }
        for body in &mut self.bodies {
            body.integrate(dt);
        }
    }
}

fn build_constraints(bodies: &[Body], manifolds: &[Manifold], dt: f32) -> Vec<ContactConstraint> {
    let mut constraints = Vec::new();
    for manifold in manifolds {
        for point_index in 0..manifold.points.len() {
            constraints.push(ContactConstraint::new(bodies, manifold, point_index, dt));
        }
    }
    constraints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Shape;
    use glam::Quat;

    const DT: f32 = 1.0 / 60.0;

    fn ground(world: &mut PhysicsWorld) -> BodyHandle {
        world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::new(50.0, 0.5, 50.0),
            },
            position: Vec3::new(0.0, -0.5, 0.0),
            is_static: true,
            friction: 0.8,
            ..Default::default()
        })
    }

    #[test]
    fn body_falls_and_rests_on_ground() {
        let mut world = PhysicsWorld::new();
        ground(&mut world);
        let ball = world.spawn_body(BodyParams {
            shape: Shape::Ball { radius: 0.5 },
            position: Vec3::new(0.0, 5.0, 0.0),
            restitution: 0.1,
            ..Default::default()
        });
        for _ in 0..600 {
            world.step(DT);
        }
        let b = world.body(ball);
        assert!((b.position.y - 0.5).abs() < 0.05, "y = {}", b.position.y);
        assert!(b.lin_vel.length() < 0.1, "vel = {}", b.lin_vel);
    }

    #[test]
    fn ball_bounces_with_restitution() {
        let mut world = PhysicsWorld::new();
        ground(&mut world);
        let ball = world.spawn_body(BodyParams {
            shape: Shape::Ball { radius: 0.5 },
            position: Vec3::new(0.0, 2.0, 0.0),
            restitution: 0.8,
            ..Default::default()
        });
        let mut max_height_after_hit = 0.0f32;
        let mut hit = false;
        for _ in 0..300 {
            world.step(DT);
            let y = world.body(ball).position.y;
            if world.body(ball).lin_vel.y > 0.1 {
                hit = true;
            }
            if hit {
                max_height_after_hit = max_height_after_hit.max(y);
            }
        }
        assert!(hit, "ball never bounced");
        assert!(
            max_height_after_hit > 0.8,
            "bounce too small: {max_height_after_hit}"
        );
    }

    #[test]
    fn box_stack_settles() {
        let mut world = PhysicsWorld::new();
        ground(&mut world);
        let first = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::new(0.0, 0.5, 0.0),
            friction: 0.9,
            ..Default::default()
        });
        let second = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::new(0.0, 1.6, 0.0),
            friction: 0.9,
            ..Default::default()
        });
        for _ in 0..600 {
            world.step(DT);
        }
        let y1 = world.body(first).position.y;
        let y2 = world.body(second).position.y;
        assert!((y1 - 0.5).abs() < 0.08, "first box y = {y1}");
        assert!((y2 - 1.5).abs() < 0.08, "second box y = {y2}");
    }

    #[test]
    fn spherical_joint_preserves_anchor_distance() {
        let mut world = PhysicsWorld::new();
        let anchor = world.spawn_body(BodyParams {
            shape: Shape::Ball { radius: 0.2 },
            position: Vec3::new(0.0, 5.0, 0.0),
            is_static: true,
            ..Default::default()
        });
        let bob = world.spawn_body(BodyParams {
            shape: Shape::Ball { radius: 0.5 },
            position: Vec3::new(2.0, 5.0, 0.0),
            ..Default::default()
        });
        world.add_spherical_joint(anchor, bob, Vec3::ZERO, Vec3::new(-2.0, 0.0, 0.0));
        for _ in 0..240 {
            world.step(DT);
        }
        let a = world.body(anchor).position;
        let b = world.body(bob);
        let anchor_world = b.position + b.rotation * Vec3::new(-2.0, 0.0, 0.0);
        assert!(
            (anchor_world - a).length() < 0.05,
            "joint error: {}",
            (anchor_world - a).length()
        );
        assert!(b.position.y < 4.0, "pendulum did not swing: {:?}", b.position);
    }

    #[test]
    fn fixed_joint_preserves_relative_pose() {
        let mut world = PhysicsWorld::new();
        let base = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::new(0.0, 5.0, 0.0),
            rotation: Quat::from_rotation_y(0.3),
            is_static: true,
            ..Default::default()
        });
        let attached = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.3),
            },
            position: Vec3::new(1.5, 5.0, 0.0),
            rotation: Quat::from_rotation_y(0.8),
            ..Default::default()
        });
        let q_base = world.body(base).rotation;
        let q_att = world.body(attached).rotation;
        let p_base = world.body(base).position;
        let p_att = world.body(attached).position;
        let anchor2 = q_att.conjugate() * (p_base - p_att);
        world.add_fixed_joint(base, attached, Vec3::ZERO, anchor2);
        let rel = q_base.conjugate() * q_att;
        for _ in 0..300 {
            world.step(DT);
        }
        let q_base2 = world.body(base).rotation;
        let q_att2 = world.body(attached).rotation;
        let rel2 = q_base2.conjugate() * q_att2;
        let dot = rel.w * rel2.w + rel.x * rel2.x + rel.y * rel2.y + rel.z * rel2.z;
        assert!(dot.abs() > 0.999, "relative rotation drifted: {dot}");
        let p_base2 = world.body(base).position;
        let p_att2 = world.body(attached).position;
        let expected = p_base2 + q_att2 * (-anchor2);
        assert!(
            (p_att2 - expected).length() < 0.05,
            "anchor drift: {}",
            (p_att2 - expected).length()
        );
    }

    #[test]
    fn friction_slows_sliding_box() {
        let mut world = PhysicsWorld::new();
        ground(&mut world);
        let bbox = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::new(0.0, 0.5, 0.0),
            lin_vel: Vec3::new(5.0, 0.0, 0.0),
            friction: 0.9,
            ..Default::default()
        });
        for _ in 0..120 {
            world.step(DT);
        }
        assert!(
            world.body(bbox).lin_vel.x < 5.0,
            "friction had no effect"
        );
    }

    #[test]
    fn set_static_toggles_body_dynamics() {
        let mut world = PhysicsWorld::new();
        let body = world.spawn_body(BodyParams {
            shape: Shape::Ball { radius: 0.5 },
            position: Vec3::new(0.0, 5.0, 0.0),
            ..Default::default()
        });
        world.body_mut(body).set_static(true);
        for _ in 0..60 {
            world.step(DT);
        }
        assert!((world.body(body).position.y - 5.0).abs() < 1e-4);
        world.body_mut(body).set_static(false);
        for _ in 0..60 {
            world.step(DT);
        }
        assert!(world.body(body).position.y < 4.0);
    }

    #[test]
    fn joint_connected_bodies_do_not_collide() {
        let mut world = PhysicsWorld::new();
        world.gravity = Vec3::ZERO;
        let a = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::ZERO,
            ..Default::default()
        });
        let b = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::new(0.5, 0.0, 0.0),
            ..Default::default()
        });
        world.add_spherical_joint(a, b, Vec3::new(0.25, 0.0, 0.0), Vec3::new(-0.25, 0.0, 0.0));
        for _ in 0..60 {
            world.step(DT);
        }
        let pa = world.body(a).position;
        let pb = world.body(b).position;
        assert!(pa.length() < 0.05, "body a moved: {pa:?}");
        assert!(
            (pb - Vec3::new(0.5, 0.0, 0.0)).length() < 0.05,
            "body b moved: {pb:?}"
        );
    }
}
