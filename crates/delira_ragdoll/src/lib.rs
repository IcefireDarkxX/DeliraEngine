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

#[derive(Debug, Clone, Copy)]
pub struct BoneDef {
    pub part: BodyPart,
    pub parent: Option<BodyPart>,
    pub anchor_parent: Vec3,
    pub anchor_self: Vec3,
}

#[derive(Debug)]
pub struct Ragdoll {
    pub handle: RagdollHandle,
    bodies: Vec<(BodyPart, BodyHandle)>,
    bones: Vec<BoneDef>,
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

    pub fn bones(&self) -> &[BoneDef] {
        &self.bones
    }
}

struct BoneSpec {
    part: BodyPart,
    parent: Option<BodyPart>,
    shape: Shape,
    local: Vec3,
    anchor_parent: Vec3,
    anchor_self: Vec3,
}

fn box_shape(x: f32, y: f32, z: f32) -> Shape {
    Shape::Box {
        half_extents: Vec3::new(x, y, z),
    }
}

fn skeleton_specs() -> Vec<BoneSpec> {
    use BodyPart::*;
    vec![
        BoneSpec {
            part: Pelvis,
            parent: None,
            shape: box_shape(0.15, 0.1, 0.1),
            local: Vec3::new(0.0, 1.0, 0.0),
            anchor_parent: Vec3::ZERO,
            anchor_self: Vec3::ZERO,
        },
        BoneSpec {
            part: Torso,
            parent: Some(Pelvis),
            shape: box_shape(0.2, 0.25, 0.12),
            local: Vec3::new(0.0, 1.35, 0.0),
            anchor_parent: Vec3::new(0.0, 0.1, 0.0),
            anchor_self: Vec3::new(0.0, -0.25, 0.0),
        },
        BoneSpec {
            part: Head,
            parent: Some(Torso),
            shape: Shape::Ball { radius: 0.12 },
            local: Vec3::new(0.0, 1.72, 0.0),
            anchor_parent: Vec3::new(0.0, 0.25, 0.0),
            anchor_self: Vec3::new(0.0, -0.12, 0.0),
        },
        BoneSpec {
            part: UpperArmL,
            parent: Some(Torso),
            shape: box_shape(0.05, 0.15, 0.05),
            local: Vec3::new(-0.25, 1.35, 0.0),
            anchor_parent: Vec3::new(-0.25, 0.15, 0.0),
            anchor_self: Vec3::new(0.0, 0.15, 0.0),
        },
        BoneSpec {
            part: UpperArmR,
            parent: Some(Torso),
            shape: box_shape(0.05, 0.15, 0.05),
            local: Vec3::new(0.25, 1.35, 0.0),
            anchor_parent: Vec3::new(0.25, 0.15, 0.0),
            anchor_self: Vec3::new(0.0, 0.15, 0.0),
        },
        BoneSpec {
            part: ForearmL,
            parent: Some(UpperArmL),
            shape: box_shape(0.04, 0.13, 0.04),
            local: Vec3::new(-0.25, 1.07, 0.0),
            anchor_parent: Vec3::new(0.0, -0.15, 0.0),
            anchor_self: Vec3::new(0.0, 0.13, 0.0),
        },
        BoneSpec {
            part: ForearmR,
            parent: Some(UpperArmR),
            shape: box_shape(0.04, 0.13, 0.04),
            local: Vec3::new(0.25, 1.07, 0.0),
            anchor_parent: Vec3::new(0.0, -0.15, 0.0),
            anchor_self: Vec3::new(0.0, 0.13, 0.0),
        },
        BoneSpec {
            part: ThighL,
            parent: Some(Pelvis),
            shape: box_shape(0.07, 0.2, 0.07),
            local: Vec3::new(-0.1, 0.75, 0.0),
            anchor_parent: Vec3::new(-0.1, -0.05, 0.0),
            anchor_self: Vec3::new(0.0, 0.2, 0.0),
        },
        BoneSpec {
            part: ThighR,
            parent: Some(Pelvis),
            shape: box_shape(0.07, 0.2, 0.07),
            local: Vec3::new(0.1, 0.75, 0.0),
            anchor_parent: Vec3::new(0.1, -0.05, 0.0),
            anchor_self: Vec3::new(0.0, 0.2, 0.0),
        },
        BoneSpec {
            part: ShinL,
            parent: Some(ThighL),
            shape: box_shape(0.06, 0.2, 0.06),
            local: Vec3::new(-0.1, 0.35, 0.0),
            anchor_parent: Vec3::new(0.0, -0.2, 0.0),
            anchor_self: Vec3::new(0.0, 0.2, 0.0),
        },
        BoneSpec {
            part: ShinR,
            parent: Some(ThighR),
            shape: box_shape(0.06, 0.2, 0.06),
            local: Vec3::new(0.1, 0.35, 0.0),
            anchor_parent: Vec3::new(0.0, -0.2, 0.0),
            anchor_self: Vec3::new(0.0, 0.2, 0.0),
        },
    ]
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
        let specs = skeleton_specs();
        let index_of = |part: BodyPart| specs.iter().position(|s| s.part == part).unwrap();
        let mut handles: Vec<BodyHandle> = Vec::new();
        let mut bodies: Vec<(BodyPart, BodyHandle)> = Vec::new();
        for spec in &specs {
            let handle = world.spawn_body(BodyParams {
                shape: spec.shape,
                position: offset + spec.local,
                is_static: true,
                friction: 0.7,
                ..Default::default()
            });
            handles.push(handle);
            bodies.push((spec.part, handle));
        }
        for (index, spec) in specs.iter().enumerate().skip(1) {
            let parent = index_of(spec.parent.unwrap());
            world.add_spherical_joint(
                handles[parent],
                handles[index],
                spec.anchor_parent,
                spec.anchor_self,
            );
        }
        let bones = specs
            .iter()
            .map(|s| BoneDef {
                part: s.part,
                parent: s.parent,
                anchor_parent: s.anchor_parent,
                anchor_self: s.anchor_self,
            })
            .collect();
        let handle = RagdollHandle(self.ragdolls.len());
        self.ragdolls.push(Ragdoll {
            handle,
            bodies,
            bones,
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
        assert_eq!(ragdoll.bones().len(), 11);
        let pelvis = ragdoll.body(BodyPart::Pelvis).unwrap();
        let y0 = world.body(pelvis).position.y;
        for _ in 0..120 {
            world.step(DT);
        }
        assert!((world.body(pelvis).position.y - y0).abs() < 1e-4);
    }

    #[test]
    fn bones_form_a_tree_with_consistent_anchors() {
        let mut world = PhysicsWorld::new();
        let mut system = RagdollSystem::new();
        let handle = system.spawn(&mut world, Vec3::ZERO);
        let ragdoll = system.get(handle).unwrap();
        for bone in ragdoll.bones() {
            if let Some(parent) = bone.parent {
                let parent_handle = ragdoll.body(parent).unwrap();
                let child_handle = ragdoll.body(bone.part).unwrap();
                let p = world.body(parent_handle);
                let c = world.body(child_handle);
                let a_parent = p.position + p.rotation * bone.anchor_parent;
                let a_child = c.position + c.rotation * bone.anchor_self;
                assert!(
                    (a_parent - a_child).length() < 1e-4,
                    "anchor mismatch on {:?}: {:?} vs {:?}",
                    bone.part,
                    a_parent,
                    a_child
                );
            }
        }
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
