use delira_anim::{AnimationClip, AnimationSystem, PositionKey, RotationKey};
use delira_core::{Antialiasing, CameraRig, ShadowQuality};
use delira_physics::{BodyHandle, BodyParams, PhysicsWorld, Shape};
use delira_ragdoll::{BodyPart, RagdollHandle, RagdollSystem};
use glam::{EulerRot, Quat, Vec3};
use mlua::{Lua, Table, Value};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("lua error: {0}")]
    Lua(#[from] mlua::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct ScriptEngine {
    lua: Lua,
}

fn vec3_to_table(lua: &Lua, v: Vec3) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("x", v.x)?;
    t.set("y", v.y)?;
    t.set("z", v.z)?;
    Ok(t)
}

fn vec3_from_value(value: Value) -> mlua::Result<Vec3> {
    match value {
        Value::Table(t) => {
            let get = |name: &str, index: u32| -> mlua::Result<f32> {
                match t.get::<f32>(name) {
                    Ok(v) => Ok(v),
                    Err(_) => t.get(index),
                }
            };
            Ok(Vec3::new(get("x", 1)?, get("y", 2)?, get("z", 3)?))
        }
        other => Err(mlua::Error::external(format!(
            "expected table for vec3, got {other:?}"
        ))),
    }
}

fn opt_vec3(t: &Table, key: &str, default: Vec3) -> mlua::Result<Vec3> {
    match t.get::<Value>(key)? {
        Value::Nil => Ok(default),
        value => vec3_from_value(value),
    }
}

fn handle_from_value(value: Value) -> mlua::Result<BodyHandle> {
    match value {
        Value::Integer(i) if i >= 0 => Ok(BodyHandle(i as usize)),
        other => Err(mlua::Error::external(format!(
            "expected body handle integer, got {other:?}"
        ))),
    }
}

fn body_part_from_name(name: &str) -> mlua::Result<BodyPart> {
    Ok(match name {
        "pelvis" => BodyPart::Pelvis,
        "torso" => BodyPart::Torso,
        "head" => BodyPart::Head,
        "upperarm_l" => BodyPart::UpperArmL,
        "upperarm_r" => BodyPart::UpperArmR,
        "forearm_l" => BodyPart::ForearmL,
        "forearm_r" => BodyPart::ForearmR,
        "thigh_l" => BodyPart::ThighL,
        "thigh_r" => BodyPart::ThighR,
        "shin_l" => BodyPart::ShinL,
        "shin_r" => BodyPart::ShinR,
        other => {
            return Err(mlua::Error::external(format!("unknown body part '{other}'")))
        }
    })
}

fn quat_from_table(t: &Table) -> mlua::Result<Quat> {
    Ok(Quat::from_xyzw(
        t.get::<f32>("x").unwrap_or(0.0),
        t.get::<f32>("y").unwrap_or(0.0),
        t.get::<f32>("z").unwrap_or(0.0),
        t.get::<f32>("w").unwrap_or(1.0),
    )
    .normalize())
}

fn clip_from_lua(table: &Table) -> mlua::Result<AnimationClip> {
    let name: String = table.get("name").unwrap_or_else(|_| "clip".to_string());
    let duration: f32 = table.get("duration").unwrap_or(1.0);
    let looped: bool = table.get("looped").unwrap_or(true);
    let mut clip = AnimationClip::new(&name, duration);
    clip.looped = looped;
    let tracks: Table = table.get("tracks")?;
    for track_result in tracks.sequence_values::<Table>() {
        let track = track_result?;
        if let Ok(part_name) = track.get::<String>("part") {
            let part = body_part_from_name(&part_name)?;
            let keys_table: Table = track.get("keys")?;
            let mut keys = Vec::new();
            for key_result in keys_table.sequence_values::<Table>() {
                let key = key_result?;
                let time: f32 = key.get("time")?;
                let rotation: Table = key.get("rotation")?;
                keys.push(RotationKey {
                    time,
                    rotation: quat_from_table(&rotation)?,
                });
            }
            clip = clip.with_rotation_track(part, keys);
        } else if track.get::<bool>("root").unwrap_or(false) {
            let keys_table: Table = track.get("keys")?;
            let mut keys = Vec::new();
            for key_result in keys_table.sequence_values::<Table>() {
                let key = key_result?;
                let time: f32 = key.get("time")?;
                let position = opt_vec3(&key, "position", Vec3::ZERO)?;
                keys.push(PositionKey { time, position });
            }
            clip = clip.with_root_position(keys);
        }
    }
    Ok(clip)
}

impl ScriptEngine {
    pub fn new(
        world: Rc<RefCell<PhysicsWorld>>,
        camera: Rc<RefCell<CameraRig>>,
        ragdolls: Rc<RefCell<RagdollSystem>>,
        anims: Rc<RefCell<AnimationSystem>>,
        shadow: Rc<RefCell<ShadowQuality>>,
        aa: Rc<RefCell<Antialiasing>>,
    ) -> mlua::Result<Self> {
        let lua = Lua::new();
        let engine = lua.create_table()?;

        {
            let world = Rc::clone(&world);
            engine.set(
                "spawn_body",
                lua.create_function(move |_lua, opts: Table| {
                    let shape_name: String = opts.get("shape")?;
                    let shape = match shape_name.as_str() {
                        "ball" => Shape::Ball {
                            radius: opts.get::<f32>("radius").unwrap_or(0.5),
                        },
                        "box" => {
                            let he = opt_vec3(&opts, "half_extents", Vec3::splat(0.5))?;
                            Shape::Box { half_extents: he }
                        }
                        other => {
                            return Err(mlua::Error::external(format!(
                                "unknown shape '{other}', expected 'ball' or 'box'"
                            )))
                        }
                    };
                    let position = opt_vec3(&opts, "position", Vec3::ZERO)?;
                    let rotation = match opts.get::<Value>("rotation")? {
                        Value::Nil => Quat::IDENTITY,
                        Value::Table(t) => Quat::from_xyzw(
                            t.get::<f32>("x").unwrap_or(0.0),
                            t.get::<f32>("y").unwrap_or(0.0),
                            t.get::<f32>("z").unwrap_or(0.0),
                            t.get::<f32>("w").unwrap_or(1.0),
                        )
                        .normalize(),
                        _ => return Err(mlua::Error::external("rotation must be a table")),
                    };
                    let params = BodyParams {
                        shape,
                        position,
                        rotation,
                        density: opts.get::<f32>("density").unwrap_or(1.0),
                        is_static: opts.get::<bool>("static").unwrap_or(false),
                        restitution: opts.get::<f32>("restitution").unwrap_or(0.0),
                        friction: opts.get::<f32>("friction").unwrap_or(0.6),
                        lin_vel: opt_vec3(&opts, "lin_vel", Vec3::ZERO)?,
                        ang_vel: opt_vec3(&opts, "ang_vel", Vec3::ZERO)?,
                    };
                    let handle = world.borrow_mut().spawn_body(params);
                    Ok(handle.0 as i64)
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "spawn_joint",
                lua.create_function(move |_lua, opts: Table| {
                    let kind: String = opts.get("type")?;
                    let body1 = handle_from_value(opts.get("body1")?)?;
                    let body2 = handle_from_value(opts.get("body2")?)?;
                    let anchor1 = opt_vec3(&opts, "anchor1", Vec3::ZERO)?;
                    let anchor2 = opt_vec3(&opts, "anchor2", Vec3::ZERO)?;
                    let mut world = world.borrow_mut();
                    match kind.as_str() {
                        "spherical" => world.add_spherical_joint(body1, body2, anchor1, anchor2),
                        "fixed" => world.add_fixed_joint(body1, body2, anchor1, anchor2),
                        other => {
                            return Err(mlua::Error::external(format!(
                                "unknown joint type '{other}', expected 'spherical' or 'fixed'"
                            )))
                        }
                    }
                    Ok(())
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "set_gravity",
                lua.create_function(move |_lua, value: Value| {
                    let g = vec3_from_value(value)?;
                    world.borrow_mut().gravity = g;
                    Ok(())
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "get_position",
                lua.create_function(move |lua, value: Value| {
                    let handle = handle_from_value(value)?;
                    let world = world.borrow();
                    vec3_to_table(lua, world.body(handle).position)
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "get_rotation",
                lua.create_function(move |lua, value: Value| {
                    let handle = handle_from_value(value)?;
                    let world = world.borrow();
                    let q = world.body(handle).rotation;
                    let t = lua.create_table()?;
                    t.set("x", q.x)?;
                    t.set("y", q.y)?;
                    t.set("z", q.z)?;
                    t.set("w", q.w)?;
                    Ok(t)
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "get_linear_velocity",
                lua.create_function(move |lua, value: Value| {
                    let handle = handle_from_value(value)?;
                    let world = world.borrow();
                    vec3_to_table(lua, world.body(handle).lin_vel)
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "set_position",
                lua.create_function(move |_lua, (value, pos): (Value, Value)| {
                    let handle = handle_from_value(value)?;
                    let pos = vec3_from_value(pos)?;
                    world.borrow_mut().body_mut(handle).position = pos;
                    Ok(())
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "set_linear_velocity",
                lua.create_function(move |_lua, (value, vel): (Value, Value)| {
                    let handle = handle_from_value(value)?;
                    let vel = vec3_from_value(vel)?;
                    world.borrow_mut().body_mut(handle).lin_vel = vel;
                    Ok(())
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "set_angular_velocity",
                lua.create_function(move |_lua, (value, vel): (Value, Value)| {
                    let handle = handle_from_value(value)?;
                    let vel = vec3_from_value(vel)?;
                    world.borrow_mut().body_mut(handle).ang_vel = vel;
                    Ok(())
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            engine.set(
                "body_count",
                lua.create_function(move |_lua, ()| Ok(world.borrow().bodies().len() as i64))?,
            )?;
        }

        {
            engine.set(
                "set_camera",
                lua.create_function(move |_lua, opts: Table| {
                    let yaw: f32 = opts.get("yaw").unwrap_or(0.6);
                    let pitch: f32 = opts.get("pitch").unwrap_or(0.35);
                    let distance: f32 = opts.get("distance").unwrap_or(12.0);
                    let target = opt_vec3(&opts, "target", Vec3::new(0.0, 1.0, 0.0))?;
                    let mut camera = camera.borrow_mut();
                    camera.set_orbit(yaw, pitch, distance);
                    camera.look_at(target);
                    Ok(())
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            let ragdolls = Rc::clone(&ragdolls);
            engine.set(
                "spawn_ragdoll",
                lua.create_function(move |_lua, value: Value| {
                    let offset = vec3_from_value(value)?;
                    let handle = {
                        let mut world = world.borrow_mut();
                        let mut ragdolls = ragdolls.borrow_mut();
                        ragdolls.spawn(&mut world, offset)
                    };
                    Ok(handle.0 as i64)
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            let ragdolls = Rc::clone(&ragdolls);
            engine.set(
                "set_ragdoll_active",
                lua.create_function(move |_lua, (value, active): (Value, bool)| {
                    let handle = handle_from_value(value)?;
                    let mut world = world.borrow_mut();
                    let mut ragdolls = ragdolls.borrow_mut();
                    ragdolls.set_active(&mut world, RagdollHandle(handle.0), active);
                    Ok(())
                })?,
            )?;
        }

        {
            let ragdolls = Rc::clone(&ragdolls);
            engine.set(
                "ragdoll_count",
                lua.create_function(move |_lua, ()| Ok(ragdolls.borrow().len() as i64))?,
            )?;
        }

        {
            engine.set(
                "quat_from_euler",
                lua.create_function(|lua, value: Value| {
                    let e = vec3_from_value(value)?;
                    let q = Quat::from_euler(EulerRot::XYZ, e.x, e.y, e.z);
                    let t = lua.create_table()?;
                    t.set("x", q.x)?;
                    t.set("y", q.y)?;
                    t.set("z", q.z)?;
                    t.set("w", q.w)?;
                    Ok(t)
                })?,
            )?;
        }

        {
            let world = Rc::clone(&world);
            let ragdolls = Rc::clone(&ragdolls);
            let anims = Rc::clone(&anims);
            engine.set(
                "play_animation",
                lua.create_function(move |_lua, (value, clip_table): (Value, Table)| {
                    let handle = handle_from_value(value)?;
                    let clip = clip_from_lua(&clip_table)?;
                    let world = world.borrow();
                    let ragdolls = ragdolls.borrow();
                    anims
                        .borrow_mut()
                        .play(&world, &ragdolls, RagdollHandle(handle.0), clip);
                    Ok(())
                })?,
            )?;
        }

        {
            let anims = Rc::clone(&anims);
            engine.set(
                "stop_animation",
                lua.create_function(move |_lua, value: Value| {
                    let handle = handle_from_value(value)?;
                    anims.borrow_mut().stop(RagdollHandle(handle.0));
                    Ok(())
                })?,
            )?;
        }

        {
            let shadow = Rc::clone(&shadow);
            engine.set(
                "set_shadow_quality",
                lua.create_function(move |_lua, name: String| {
                    let quality = ShadowQuality::from_name(&name).ok_or_else(|| {
                        mlua::Error::external(format!(
                            "unknown shadow quality '{name}', expected low, medium, high or ultra"
                        ))
                    })?;
                    *shadow.borrow_mut() = quality;
                    Ok(())
                })?,
            )?;
        }

        {
            let shadow = Rc::clone(&shadow);
            engine.set(
                "get_shadow_quality",
                lua.create_function(move |_lua, ()| Ok(shadow.borrow().name()))?,
            )?;
        }

        {
            let aa = Rc::clone(&aa);
            engine.set(
                "set_antialiasing",
                lua.create_function(move |_lua, name: String| {
                    let quality = Antialiasing::from_name(&name).ok_or_else(|| {
                        mlua::Error::external(format!(
                            "unknown antialiasing '{name}', expected off, msaa2, msaa4 or msaa8"
                        ))
                    })?;
                    *aa.borrow_mut() = quality;
                    Ok(())
                })?,
            )?;
        }

        {
            let aa = Rc::clone(&aa);
            engine.set(
                "get_antialiasing",
                lua.create_function(move |_lua, ()| Ok(aa.borrow().name()))?,
            )?;
        }

        engine.set(
            "log",
            lua.create_function(|_lua, message: String| {
                log::info!("[lua] {message}");
                Ok(())
            })?,
        )?;

        lua.globals().set("engine", engine)?;
        Ok(Self { lua })
    }

    pub fn run_str(&self, code: &str) -> Result<(), ScriptError> {
        self.lua.load(code).exec()?;
        Ok(())
    }

    pub fn run_file(&self, path: &str) -> Result<(), ScriptError> {
        let code = std::fs::read_to_string(path)?;
        self.lua.load(code).set_name(path.to_string()).exec()?;
        Ok(())
    }

    pub fn tick(&self, dt: f32) -> Result<(), ScriptError> {
        let globals = self.lua.globals();
        if let Ok(function) = globals.get::<mlua::Function>("tick") {
            function.call::<()>(dt)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_engine() -> (ScriptEngine, Rc<RefCell<PhysicsWorld>>, Rc<RefCell<CameraRig>>) {
        let world = Rc::new(RefCell::new(PhysicsWorld::new()));
        let camera = Rc::new(RefCell::new(CameraRig::default()));
        let ragdolls = Rc::new(RefCell::new(RagdollSystem::new()));
        let anims = Rc::new(RefCell::new(AnimationSystem::new()));
        let shadow = Rc::new(RefCell::new(ShadowQuality::default()));
        let aa = Rc::new(RefCell::new(Antialiasing::default()));
        let engine = ScriptEngine::new(
            Rc::clone(&world),
            Rc::clone(&camera),
            ragdolls,
            anims,
            shadow,
            aa,
        )
        .unwrap();
        (engine, world, camera)
    }

    #[test]
    fn script_spawns_bodies_and_joint() {
        let (engine, world, _camera) = make_engine();
        engine
            .run_str(
                r#"
                engine.set_gravity({x = 0, y = -9.81, z = 0})
                local ground = engine.spawn_body({
                    shape = "box", half_extents = {x = 10, y = 0.5, z = 10},
                    position = {x = 0, y = -0.5, z = 0}, static = true,
                })
                local ball = engine.spawn_body({
                    shape = "ball", radius = 0.5, position = {x = 0, y = 3, z = 0},
                })
                engine.spawn_joint({
                    type = "spherical", body1 = ground, body2 = ball,
                    anchor1 = {x = 0, y = 0.5, z = 0}, anchor2 = {x = 0, y = 0, z = 0},
                })
                assert(engine.body_count() == 2)
                "#,
            )
            .unwrap();
        assert_eq!(world.borrow().bodies().len(), 2);
        assert_eq!(world.borrow().joints().len(), 1);
        assert_eq!(world.borrow().gravity, Vec3::new(0.0, -9.81, 0.0));
        for _ in 0..60 {
            world.borrow_mut().step(1.0 / 60.0);
        }
        let ball = world.borrow().body(BodyHandle(1)).position;
        assert!(ball.y < 3.0, "ball did not move: {ball:?}");
    }

    #[test]
    fn script_controls_camera_and_bodies() {
        let (engine, world, camera) = make_engine();
        engine
            .run_str(
                r#"
                engine.set_camera({yaw = 1.0, pitch = 0.5, distance = 20, target = {x = 1, y = 2, z = 3}})
                local b = engine.spawn_body({shape = "box"})
                engine.set_position(b, {x = 5, y = 6, z = 7})
                engine.set_linear_velocity(b, {x = 1, y = 2, z = 3})
                engine.set_angular_velocity(b, {x = 0.1, y = 0.2, z = 0.3})
                local p = engine.get_position(b)
                assert(math.abs(p.x - 5) < 0.001)
                "#,
            )
            .unwrap();
        let cam = camera.borrow();
        assert!((cam.yaw - 1.0).abs() < 1e-5);
        assert!((cam.distance - 20.0).abs() < 1e-5);
        assert_eq!(cam.target, Vec3::new(1.0, 2.0, 3.0));
        let world = world.borrow();
        let body = world.body(BodyHandle(0));
        assert_eq!(body.position, Vec3::new(5.0, 6.0, 7.0));
        assert_eq!(body.lin_vel, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn tick_function_is_called() {
        let (engine, _world, _camera) = make_engine();
        engine
            .run_str(
                r#"
                ticks = 0
                total = 0
                function tick(dt)
                    ticks = ticks + 1
                    total = total + dt
                end
                "#,
            )
            .unwrap();
        for _ in 0..10 {
            engine.tick(1.0 / 60.0).unwrap();
        }
        let globals = engine.lua.globals();
        let ticks: i64 = globals.get("ticks").unwrap();
        let total: f32 = globals.get("total").unwrap();
        assert_eq!(ticks, 10);
        assert!((total - 10.0 / 60.0).abs() < 1e-4);
    }

    #[test]
    fn invalid_script_returns_error() {
        let (engine, _world, _camera) = make_engine();
        assert!(engine.run_str("this is not lua").is_err());
        assert!(engine
            .run_str("engine.spawn_body({shape = 'cylinder'})")
            .is_err());
    }

    #[test]
    fn script_controls_ragdoll() {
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
        engine
            .run_str(
                r#"
                local rd = engine.spawn_ragdoll({x = 0, y = 0, z = 0})
                assert(engine.ragdoll_count() == 1)
                assert(engine.body_count() == 11)
                engine.set_ragdoll_active(rd, true)
                "#,
            )
            .unwrap();
        assert!(ragdolls
            .borrow()
            .get(RagdollHandle(0))
            .unwrap()
            .is_active());
        for _ in 0..60 {
            world.borrow_mut().step(1.0 / 60.0);
        }
        let ragdoll = ragdolls.borrow();
        let pelvis = ragdoll
            .get(RagdollHandle(0))
            .unwrap()
            .body(delira_ragdoll::BodyPart::Pelvis)
            .unwrap();
        let y = world.borrow().body(pelvis).position.y;
        assert!(y < 0.0, "ragdoll did not fall: pelvis y = {y}");
    }

    #[test]
    fn script_plays_animation_on_character() {
        let world = Rc::new(RefCell::new(PhysicsWorld::new()));
        world.borrow_mut().gravity = Vec3::ZERO;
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
        engine
            .run_str(
                r#"
                local rd = engine.spawn_ragdoll({x = 0, y = 0, z = 0})
                local clip = {
                    name = "wave",
                    duration = 2.0,
                    tracks = {
                        {
                            part = "upperarm_r",
                            keys = {
                                { time = 0.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 0}) },
                                { time = 1.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 1.0}) },
                                { time = 2.0, rotation = engine.quat_from_euler({x = 0, y = 0, z = 0}) },
                            },
                        },
                    },
                }
                engine.play_animation(rd, clip)
                "#,
            )
            .unwrap();
        let arm = ragdolls
            .borrow()
            .get(RagdollHandle(0))
            .unwrap()
            .body(BodyPart::UpperArmR)
            .unwrap();
        assert_eq!(world.borrow().body(arm).rotation, Quat::IDENTITY);
        for _ in 0..30 {
            anims
                .borrow_mut()
                .update(1.0 / 60.0, &mut world.borrow_mut(), &ragdolls.borrow());
        }
        let q = world.borrow().body(arm).rotation;
        let angle = 2.0 * q.w.abs().min(1.0).acos();
        assert!(angle > 0.1, "animation not applied: angle {angle}");
        engine.run_str("engine.stop_animation(0)").unwrap();
        assert!(!anims.borrow().is_playing(RagdollHandle(0)));
    }

    #[test]
    fn script_controls_shadow_quality() {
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
        assert_eq!(*shadow.borrow(), ShadowQuality::Medium);
        engine
            .run_str(
                r#"
                engine.set_shadow_quality("ultra")
                assert(engine.get_shadow_quality() == "ultra")
                engine.set_shadow_quality("low")
                assert(engine.get_shadow_quality() == "low")
                "#,
            )
            .unwrap();
        assert_eq!(*shadow.borrow(), ShadowQuality::Low);
        assert!(engine.run_str("engine.set_shadow_quality('nightmare')").is_err());
    }

    #[test]
    fn script_controls_antialiasing() {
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
        assert_eq!(*aa.borrow(), Antialiasing::Msaa4);
        engine
            .run_str(
                r#"
                engine.set_antialiasing("msaa8")
                assert(engine.get_antialiasing() == "msaa8")
                engine.set_antialiasing("off")
                assert(engine.get_antialiasing() == "off")
                "#,
            )
            .unwrap();
        assert_eq!(*aa.borrow(), Antialiasing::Off);
        assert!(engine.run_str("engine.set_antialiasing('fxaa')").is_err());
    }
}
