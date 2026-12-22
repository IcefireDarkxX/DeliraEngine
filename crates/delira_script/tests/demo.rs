use delira_anim::AnimationSystem;
use delira_core::{Antialiasing, CameraRig, ShadowQuality};
use delira_physics::PhysicsWorld;
use delira_ragdoll::{BodyPart, RagdollHandle, RagdollSystem};
use delira_script::ScriptEngine;
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn demo_script_runs_and_simulates() {
    let world = Rc::new(RefCell::new(PhysicsWorld::new()));
    let camera = Rc::new(RefCell::new(CameraRig::default()));
    let ragdolls = Rc::new(RefCell::new(RagdollSystem::new()));
    let anims = Rc::new(RefCell::new(AnimationSystem::new()));
    let shadow = Rc::new(RefCell::new(ShadowQuality::default()));
    let aa = Rc::new(RefCell::new(Antialiasing::default()));
    let engine = ScriptEngine::new(
        Rc::clone(&world),
        Rc::clone(&camera),
        Rc::clone(&ragdolls),
        Rc::clone(&anims),
        Rc::clone(&shadow),
        Rc::clone(&aa),
    )
    .unwrap();
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/demo.lua");
    engine.run_file(path).unwrap();
    assert_eq!(world.borrow().bodies().len(), 27);
    assert_eq!(world.borrow().joints().len(), 12);
    let arm = ragdolls
        .borrow()
        .get(RagdollHandle(0))
        .unwrap()
        .body(BodyPart::UpperArmR)
        .unwrap();
    for frame in 0..600 {
        world.borrow_mut().step(1.0 / 60.0);
        engine.tick(1.0 / 60.0).unwrap();
        anims
            .borrow_mut()
            .update(1.0 / 60.0, &mut world.borrow_mut(), &ragdolls.borrow());
        if frame == 30 {
            let q = world.borrow().body(arm).rotation;
            let angle = 2.0 * q.w.abs().min(1.0).acos();
            assert!(angle > 0.05, "wave animation not applied: {angle}");
        }
    }
    assert!(camera.borrow().yaw > 0.8);
    assert_eq!(*shadow.borrow(), ShadowQuality::High);
    assert_eq!(*aa.borrow(), Antialiasing::Msaa8);
    for body in world.borrow().bodies() {
        assert!(
            body.position.y > -5.0,
            "body fell through the world: {:?}",
            body.position
        );
        assert!(body.position.length() < 100.0);
    }
}
