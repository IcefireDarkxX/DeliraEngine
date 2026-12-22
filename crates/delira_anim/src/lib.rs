use delira_physics::PhysicsWorld;
use delira_ragdoll::{BodyPart, RagdollHandle, RagdollSystem};
use glam::{Quat, Vec3};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct RotationKey {
    pub time: f32,
    pub rotation: Quat,
}

#[derive(Debug, Clone, Copy)]
pub struct PositionKey {
    pub time: f32,
    pub position: Vec3,
}

#[derive(Debug, Clone)]
pub enum Track {
    Rotation { part: BodyPart, keys: Vec<RotationKey> },
    RootPosition { keys: Vec<PositionKey> },
}

#[derive(Debug, Clone)]
pub struct AnimationClip {
    pub name: String,
    pub duration: f32,
    pub looped: bool,
    pub tracks: Vec<Track>,
}

impl AnimationClip {
    pub fn new(name: &str, duration: f32) -> Self {
        Self {
            name: name.to_string(),
            duration: duration.max(0.0),
            looped: true,
            tracks: Vec::new(),
        }
    }

    pub fn with_rotation_track(mut self, part: BodyPart, mut keys: Vec<RotationKey>) -> Self {
        keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.tracks.push(Track::Rotation { part, keys });
        self
    }

    pub fn with_root_position(mut self, mut keys: Vec<PositionKey>) -> Self {
        keys.sort_by(|a, b| a.time.total_cmp(&b.time));
        self.tracks.push(Track::RootPosition { keys });
        self
    }

    pub fn sample_rotation(&self, part: BodyPart, time: f32) -> Quat {
        for track in &self.tracks {
            if let Track::Rotation { part: p, keys } = track {
                if *p == part && !keys.is_empty() {
                    return sample_rotation_keys(keys, time);
                }
            }
        }
        Quat::IDENTITY
    }

    pub fn sample_root_position(&self, time: f32, default: Vec3) -> Vec3 {
        for track in &self.tracks {
            if let Track::RootPosition { keys } = track {
                if !keys.is_empty() {
                    return sample_position_keys(keys, time);
                }
            }
        }
        default
    }
}

fn sample_rotation_keys(keys: &[RotationKey], time: f32) -> Quat {
    if time <= keys[0].time {
        return keys[0].rotation;
    }
    let last = keys[keys.len() - 1];
    if time >= last.time {
        return last.rotation;
    }
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if time >= a.time && time <= b.time {
            let span = (b.time - a.time).max(1e-6);
            let t = (time - a.time) / span;
            return a.rotation.slerp(b.rotation, t);
        }
    }
    last.rotation
}

fn sample_position_keys(keys: &[PositionKey], time: f32) -> Vec3 {
    if time <= keys[0].time {
        return keys[0].position;
    }
    let last = keys[keys.len() - 1];
    if time >= last.time {
        return last.position;
    }
    for pair in keys.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if time >= a.time && time <= b.time {
            let span = (b.time - a.time).max(1e-6);
            let t = (time - a.time) / span;
            return a.position.lerp(b.position, t);
        }
    }
    last.position
}

struct AnimationPlayer {
    clip: AnimationClip,
    time: f32,
    root_rest: Vec3,
}

#[derive(Default)]
pub struct AnimationSystem {
    players: HashMap<RagdollHandle, AnimationPlayer>,
}

impl AnimationSystem {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn play(
        &mut self,
        world: &PhysicsWorld,
        ragdolls: &RagdollSystem,
        handle: RagdollHandle,
        clip: AnimationClip,
    ) {
        let root_rest = ragdolls
            .get(handle)
            .and_then(|r| r.body(BodyPart::Pelvis))
            .map(|h| world.body(h).position)
            .unwrap_or(Vec3::new(0.0, 1.0, 0.0));
        self.players.insert(
            handle,
            AnimationPlayer {
                clip,
                time: 0.0,
                root_rest,
            },
        );
    }

    pub fn stop(&mut self, handle: RagdollHandle) {
        self.players.remove(&handle);
    }

    pub fn is_playing(&self, handle: RagdollHandle) -> bool {
        self.players.contains_key(&handle)
    }

    pub fn update(&mut self, dt: f32, world: &mut PhysicsWorld, ragdolls: &RagdollSystem) {
        for (handle, player) in &mut self.players {
            let Some(ragdoll) = ragdolls.get(*handle) else {
                continue;
            };
            if ragdoll.is_active() {
                continue;
            }
            player.time += dt;
            if player.clip.looped && player.clip.duration > 0.0 {
                player.time %= player.clip.duration;
            } else if player.time > player.clip.duration {
                player.time = player.clip.duration;
            }
            let time = player.time;
            let root_pos = player.clip.sample_root_position(time, player.root_rest);
            let mut world_rotations: HashMap<BodyPart, Quat> = HashMap::new();
            let mut world_positions: HashMap<BodyPart, Vec3> = HashMap::new();
            for bone in ragdoll.bones() {
                let local = player.clip.sample_rotation(bone.part, time);
                let (position, rotation) = match bone.parent {
                    None => (root_pos, local),
                    Some(parent) => {
                        let parent_position = world_positions[&parent];
                        let parent_rotation = world_rotations[&parent];
                        let anchor_world = parent_position + parent_rotation * bone.anchor_parent;
                        let rotation = parent_rotation * local;
                        let position = anchor_world - rotation * bone.anchor_self;
                        (position, rotation)
                    }
                };
                world_rotations.insert(bone.part, rotation);
                world_positions.insert(bone.part, position);
                if let Some(body_handle) = ragdoll.body(bone.part) {
                    let body = world.body_mut(body_handle);
                    body.position = position;
                    body.rotation = rotation;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use delira_physics::{BodyParams, Shape};

    const DT: f32 = 1.0 / 60.0;

    fn make_system() -> (PhysicsWorld, RagdollSystem, RagdollHandle) {
        let mut world = PhysicsWorld::new();
        world.gravity = Vec3::ZERO;
        let mut ragdolls = RagdollSystem::new();
        let handle = ragdolls.spawn(&mut world, Vec3::ZERO);
        (world, ragdolls, handle)
    }

    fn wave_clip() -> AnimationClip {
        AnimationClip::new("wave", 2.0)
            .with_rotation_track(
                BodyPart::UpperArmR,
                vec![
                    RotationKey {
                        time: 0.0,
                        rotation: Quat::IDENTITY,
                    },
                    RotationKey {
                        time: 1.0,
                        rotation: Quat::from_rotation_z(1.0),
                    },
                    RotationKey {
                        time: 2.0,
                        rotation: Quat::IDENTITY,
                    },
                ],
            )
            .with_root_position(vec![
                PositionKey {
                    time: 0.0,
                    position: Vec3::new(0.0, 1.0, 0.0),
                },
                PositionKey {
                    time: 2.0,
                    position: Vec3::new(2.0, 1.0, 0.0),
                },
            ])
    }

    #[test]
    fn rotation_keys_are_slerped() {
        let clip = AnimationClip::new("t", 1.0).with_rotation_track(
            BodyPart::Torso,
            vec![
                RotationKey {
                    time: 0.0,
                    rotation: Quat::IDENTITY,
                },
                RotationKey {
                    time: 1.0,
                    rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
                },
            ],
        );
        let mid = clip.sample_rotation(BodyPart::Torso, 0.5);
        let expected = Quat::from_rotation_z(std::f32::consts::FRAC_PI_4);
        let dot = mid.w * expected.w + mid.x * expected.x + mid.y * expected.y + mid.z * expected.z;
        assert!(dot.abs() > 0.999, "slerp mismatch: {dot}");
        let other = clip.sample_rotation(BodyPart::Head, 0.5);
        assert_eq!(other, Quat::IDENTITY);
    }

    #[test]
    fn root_position_is_lerped() {
        let clip = wave_clip();
        let mid = clip.sample_root_position(1.0, Vec3::ZERO);
        assert!((mid - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-4);
        let before = clip.sample_root_position(-1.0, Vec3::ZERO);
        assert_eq!(before, Vec3::new(0.0, 1.0, 0.0));
    }

    #[test]
    fn animation_poses_skeleton_keeping_anchors_consistent() {
        let (mut world, ragdolls, handle) = make_system();
        let mut anims = AnimationSystem::new();
        anims.play(&world, &ragdolls, handle, wave_clip());
        for _ in 0..30 {
            anims.update(DT, &mut world, &ragdolls);
        }
        let ragdoll = ragdolls.get(handle).unwrap();
        for joint in world.joints() {
            let b1 = world.body(joint.body1);
            let b2 = world.body(joint.body2);
            let a1 = b1.position + b1.rotation * joint.anchor1;
            let a2 = b2.position + b2.rotation * joint.anchor2;
            assert!(
                (a1 - a2).length() < 1e-3,
                "joint anchor drift: {:?} vs {:?}",
                a1,
                a2
            );
        }
        let upperarm = world.body(ragdoll.body(BodyPart::UpperArmR).unwrap());
        let angle = 2.0 * upperarm.rotation.w.abs().min(1.0).acos();
        assert!(angle > 0.1, "arm did not animate: angle {angle}");
        let pelvis = world.body(ragdoll.body(BodyPart::Pelvis).unwrap()).position;
        assert!(pelvis.x > 0.05, "root motion not applied: {pelvis:?}");
    }

    #[test]
    fn animator_skips_active_ragdoll() {
        let (mut world, mut ragdolls, handle) = make_system();
        let mut anims = AnimationSystem::new();
        anims.play(&world, &ragdolls, handle, wave_clip());
        ragdolls.set_active(&mut world, handle, true);
        let ragdoll = ragdolls.get(handle).unwrap();
        let torso = world.body(ragdoll.body(BodyPart::Torso).unwrap());
        let position_before = torso.position;
        let rotation_before = torso.rotation;
        anims.update(0.5, &mut world, &ragdolls);
        let torso = world.body(ragdoll.body(BodyPart::Torso).unwrap());
        assert_eq!(torso.position, position_before);
        assert_eq!(torso.rotation, rotation_before);
    }

    #[test]
    fn stop_removes_player() {
        let (world, ragdolls, handle) = make_system();
        let mut anims = AnimationSystem::new();
        anims.play(&world, &ragdolls, handle, wave_clip());
        assert!(anims.is_playing(handle));
        anims.stop(handle);
        assert!(!anims.is_playing(handle));
    }

    #[test]
    fn rest_pose_is_preserved_without_tracks() {
        let (mut world, ragdolls, handle) = make_system();
        let ragdoll = ragdolls.get(handle).unwrap();
        let rest: Vec<Vec3> = ragdoll
            .bodies()
            .iter()
            .map(|(_, h)| world.body(*h).position)
            .collect();
        let mut anims = AnimationSystem::new();
        anims.play(&world, &ragdolls, handle, AnimationClip::new("empty", 1.0));
        anims.update(DT, &mut world, &ragdolls);
        for (index, (_, h)) in ragdoll.bodies().iter().enumerate() {
            let p = world.body(*h).position;
            assert!((p - rest[index]).length() < 1e-3, "rest pose changed: {p:?}");
        }
    }

    #[test]
    fn ground_body_not_touched_by_animator() {
        let (mut world, ragdolls, handle) = make_system();
        let ground = world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::new(10.0, 0.5, 10.0),
            },
            position: Vec3::new(0.0, -0.5, 0.0),
            is_static: true,
            ..Default::default()
        });
        let mut anims = AnimationSystem::new();
        anims.play(&world, &ragdolls, handle, wave_clip());
        anims.update(DT, &mut world, &ragdolls);
        assert_eq!(world.body(ground).position, Vec3::new(0.0, -0.5, 0.0));
    }
}
