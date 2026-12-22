use delira_physics::{BodyHandle, BodyParams, PhysicsWorld, Shape};
use glam::Vec3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RagdollHandle(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyPart {
    Pelvis,
    Torso,
    Head,
    UpperArmL,
    UpperArmR,
    ForearmL,
    ForearmR,
    ThighL,
    ThighR,
    ShinL,
    ShinR,
}

#[derive(Debug)]
pub struct Ragdoll {
    pub handle: RagdollHandle,
    bodies: Vec<(BodyPart, BodyHandle)>,
    active: bool,
}

impl Ragdoll {
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn body(&self, part: BodyPart) -> Option<BodyHandle> {
        self.bodies
            .iter()
            .find(|(p, _)| *p == part)
            .map(|(_, h)| *h)
    }

    pub fn bodies(&self) -> &[(BodyPart, BodyHandle)] {
        &self.bodies
    }
}

#[derive(Debug, Default)]
pub struct RagdollSystem {
    ragdolls: Vec<Ragdoll>,
}

impl RagdollSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self, world: &mut PhysicsWorld, offset: Vec3) -> RagdollHandle {
        let mut bodies: Vec<(BodyPart, BodyHandle)> = Vec::new();
        let mut add = |world: &mut PhysicsWorld,
                       part: BodyPart,
                       shape: Shape,
                       local: Vec3| {
            let handle = world.spawn_body(BodyParams {
                shape,
                position: offset + local,
                is_static: true,
                friction: 0.7,
                ..Default::default()
            });
            bodies.push((part, handle));
            handle
        };
        let b = |x, y, z| Shape::Box {
            half_extents: Vec3::new(x, y, z),
        };
        let pelvis = add(
            world,
            BodyPart::Pelvis,
            b(0.15, 0.1, 0.1),
            Vec3::new(0.0, 1.0, 0.0),
        );
        let torso = add(
            world,
            BodyPart::Torso,
            b(0.2, 0.25, 0.12),
            Vec3::new(0.0, 1.35, 0.0),
        );
        let head = add(
            world,
            BodyPart::Head,
            Shape::Ball { radius: 0.12 },
            Vec3::new(0.0, 1.72, 0.0),
        );
        let upperarm_l = add(
            world,
            BodyPart::UpperArmL,
            b(0.05, 0.15, 0.05),
            Vec3::new(-0.25, 1.35, 0.0),
        );
        let upperarm_r = add(
            world,
            BodyPart::UpperArmR,
            b(0.05, 0.15, 0.05),
            Vec3::new(0.25, 1.35, 0.0),
        );
        let forearm_l = add(
            world,
            BodyPart::ForearmL,
            b(0.04, 0.13, 0.04),
            Vec3::new(-0.25, 1.07, 0.0),
        );
        let forearm_r = add(
            world,
            BodyPart::ForearmR,
            b(0.04, 0.13, 0.04),
            Vec3::new(0.25, 1.07, 0.0),
        );
        let thigh_l = add(
            world,
            BodyPart::ThighL,
            b(0.07, 0.2, 0.07),
            Vec3::new(-0.1, 0.75, 0.0),
        );
        let thigh_r = add(
            world,
            BodyPart::ThighR,
            b(0.07, 0.2, 0.07),
            Vec3::new(0.1, 0.75, 0.0),
        );
        let shin_l = add(
            world,
            BodyPart::ShinL,
            b(0.06, 0.2, 0.06),
            Vec3::new(-0.1, 0.35, 0.0),
        );
        let shin_r = add(
            world,
            BodyPart::ShinR,
            b(0.06, 0.2, 0.06),
            Vec3::new(0.1, 0.35, 0.0),
        );
        world.add_spherical_joint(pelvis, torso, Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.0, -0.25, 0.0));
        world.add_spherical_joint(torso, head, Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.0, -0.12, 0.0));
        for (upperarm, sign) in [(upperarm_l, -1.0), (upperarm_r, 1.0)] {
            world.add_spherical_joint(
                torso,
                upperarm,
                Vec3::new(sign * 0.25, 0.15, 0.0),
                Vec3::new(0.0, 0.15, 0.0),
            );
        }
        world.add_spherical_joint(upperarm_l, forearm_l, Vec3::new(0.0, -0.15, 0.0), Vec3::new(0.0, 0.13, 0.0));
        world.add_spherical_joint(upperarm_r, forearm_r, Vec3::new(0.0, -0.15, 0.0), Vec3::new(0.0, 0.13, 0.0));
        for (thigh, sign) in [(thigh_l, -1.0), (thigh_r, 1.0)] {
            world.add_spherical_joint(
                pelvis,
                thigh,
                Vec3::new(sign * 0.1, -0.05, 0.0),
                Vec3::new(0.0, 0.2, 0.0),
            );
        }
        world.add_spherical_joint(thigh_l, shin_l, Vec3::new(0.0, -0.2, 0.0), Vec3::new(0.0, 0.2, 0.0));
        world.add_spherical_joint(thigh_r, shin_r, Vec3::new(0.0, -0.2, 0.0), Vec3::new(0.0, 0.2, 0.0));
        let handle = RagdollHandle(self.ragdolls.len());
        self.ragdolls.push(Ragdoll {
            handle,
            bodies,
            active: false,
        });
        handle
    }

    pub fn set_active(&mut self, world: &mut PhysicsWorld, handle: RagdollHandle, active: bool) {
        if let Some(ragdoll) = self.ragdolls.get_mut(handle.0) {
            if ragdoll.active != active {
                ragdoll.active = active;
                for (_, body) in &ragdoll.bodies {
                    world.body_mut(*body).set_static(!active);
                }
                if active {
                    if let Some(torso) = ragdoll.body(BodyPart::Torso) {
                        world.body_mut(torso).ang_vel += Vec3::new(0.8, 0.0, 0.4);
                    }
                }
            }
        }
    }

    pub fn get(&self, handle: RagdollHandle) -> Option<&Ragdoll> {
        self.ragdolls.get(handle.0)
    }

    pub fn len(&self) -> usize {
        self.ragdolls.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ragdolls.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn add_ground(world: &mut PhysicsWorld) {
        world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::new(50.0, 0.5, 50.0),
            },
            position: Vec3::new(0.0, -0.5, 0.0),
            is_static: true,
            friction: 0.8,
            ..Default::default()
        });
    }

    #[test]
    fn spawn_creates_posed_skeleton() {
        let mut world = PhysicsWorld::new();
        let mut system = RagdollSystem::new();
        let handle = system.spawn(&mut world, Vec3::ZERO);
        assert_eq!(world.bodies().len(), 11);
        assert_eq!(world.joints().len(), 10);
        let ragdoll = system.get(handle).unwrap();
        assert!(!ragdoll.is_active());
        let pelvis = ragdoll.body(BodyPart::Pelvis).unwrap();
        let y0 = world.body(pelvis).position.y;
        for _ in 0..120 {
            world.step(DT);
        }
        assert!((world.body(pelvis).position.y - y0).abs() < 1e-4);
    }

    #[test]
    fn activation_makes_ragdoll_collapse_on_ground() {
        let mut world = PhysicsWorld::new();
        add_ground(&mut world);
        let mut system = RagdollSystem::new();
        let handle = system.spawn(&mut world, Vec3::ZERO);
        system.set_active(&mut world, handle, true);
        assert!(system.get(handle).unwrap().is_active());
        for _ in 0..600 {
            world.step(DT);
        }
        let ragdoll = system.get(handle).unwrap();
        let pelvis = world.body(ragdoll.body(BodyPart::Pelvis).unwrap()).position;
        assert!(pelvis.y < 0.9, "pelvis did not collapse: {pelvis:?}");
        for (_, body) in ragdoll.bodies() {
            let p = world.body(*body).position;
            assert!(p.x.is_finite() && p.y.is_finite() && p.z.is_finite());
            assert!(p.y > -0.5, "body fell through the ground: {p:?}");
        }
        let head = world.body(ragdoll.body(BodyPart::Head).unwrap()).position;
        assert!(
            (head - pelvis).length() < 1.5,
            "skeleton fell apart: head {head:?} pelvis {pelvis:?}"
        );
    }

    #[test]
    fn deactivation_freezes_the_pose() {
        let mut world = PhysicsWorld::new();
        let mut system = RagdollSystem::new();
        let handle = system.spawn(&mut world, Vec3::ZERO);
        system.set_active(&mut world, handle, true);
        for _ in 0..60 {
            world.step(DT);
        }
        system.set_active(&mut world, handle, false);
        assert!(!system.get(handle).unwrap().is_active());
        let pelvis = system
            .get(handle)
            .unwrap()
            .body(BodyPart::Pelvis)
            .unwrap();
        let p0 = world.body(pelvis).position;
        for _ in 0..60 {
            world.step(DT);
        }
        assert!((world.body(pelvis).position - p0).length() < 1e-4);
    }

    #[test]
    fn offset_moves_the_whole_skeleton() {
        let mut world = PhysicsWorld::new();
        let mut system = RagdollSystem::new();
        let offset = Vec3::new(3.0, 0.5, -2.0);
        let handle = system.spawn(&mut world, offset);
        let ragdoll = system.get(handle).unwrap();
        let pelvis = world.body(ragdoll.body(BodyPart::Pelvis).unwrap()).position;
        assert!((pelvis - (offset + Vec3::new(0.0, 1.0, 0.0))).length() < 1e-5);
    }
}
