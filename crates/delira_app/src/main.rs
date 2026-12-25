use delira_anim::AnimationSystem;
use delira_core::{Antialiasing, CameraRig, FixedStep, ShadowQuality};
use delira_editor::Editor;
use delira_physics::{BodyHandle, PhysicsWorld, Shape};
use delira_ragdoll::RagdollSystem;
use delira_render::{Mesh, MeshHandle, Renderer};
use delira_script::ScriptEngine;
use glam::{Mat4, Vec3, Vec4};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const PALETTE: [(f32, f32, f32); 6] = [
    (0.85, 0.35, 0.30),
    (0.30, 0.55, 0.90),
    (0.90, 0.70, 0.25),
    (0.40, 0.80, 0.45),
    (0.70, 0.45, 0.90),
    (0.90, 0.50, 0.20),
];

struct App {
    renderer: Option<Renderer>,
    world: Rc<RefCell<PhysicsWorld>>,
    camera: Rc<RefCell<CameraRig>>,
    ragdolls: Rc<RefCell<RagdollSystem>>,
    anims: Rc<RefCell<AnimationSystem>>,
    shadow_quality: Rc<RefCell<ShadowQuality>>,
    antialiasing: Rc<RefCell<Antialiasing>>,
    editor: Editor,
    script: Option<ScriptEngine>,
    body_meshes: HashMap<BodyHandle, MeshHandle>,
    sphere_mesh: Mesh,
    cube_mesh: Mesh,
    fixed_step: FixedStep,
    last_frame: Option<Instant>,
    script_path: String,
}

impl App {
    fn new(script_path: String) -> Self {
        Self {
            renderer: None,
            world: Rc::new(RefCell::new(PhysicsWorld::new())),
            camera: Rc::new(RefCell::new(CameraRig::default())),
            ragdolls: Rc::new(RefCell::new(RagdollSystem::new())),
            anims: Rc::new(RefCell::new(AnimationSystem::new())),
            shadow_quality: Rc::new(RefCell::new(ShadowQuality::default())),
            antialiasing: Rc::new(RefCell::new(Antialiasing::default())),
            editor: Editor::new(),
            script: None,
            body_meshes: HashMap::new(),
            sphere_mesh: Mesh::uv_sphere(1.0, 32, 16),
            cube_mesh: Mesh::cube(),
            fixed_step: FixedStep::new(1.0 / 60.0, 5),
            last_frame: None,
            script_path,
        }
    }

    fn sync_meshes(&mut self) {
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let world = self.world.borrow();
        for (index, body) in world.bodies().iter().enumerate() {
            let body_handle = BodyHandle(index);
            if !self.body_meshes.contains_key(&body_handle) {
                let mesh = match body.shape {
                    Shape::Ball { .. } => &self.sphere_mesh,
                    Shape::Box { .. } => &self.cube_mesh,
                };
                let color = if body.is_static {
                    Vec4::new(0.45, 0.45, 0.50, 1.0)
                } else {
                    let (r, g, b) = PALETTE[index % PALETTE.len()];
                    Vec4::new(r, g, b, 1.0)
                };
                let handle = renderer.add_mesh(mesh, color);
                renderer.set_material(handle, 0.5, if body.is_static { 0.0 } else { 0.2 });
                self.body_meshes.insert(body_handle, handle);
            }
            let handle = self.body_meshes[&body_handle];
            let scale = match body.shape {
                Shape::Ball { radius } => Vec3::splat(radius),
                Shape::Box { half_extents } => half_extents,
            };
            let model = Mat4::from_scale_rotation_translation(scale, body.rotation, body.position);
            renderer.set_transform(handle, model);
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let dt = self
            .last_frame
            .replace(Instant::now())
            .map(|last| (Instant::now() - last).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .min(0.25);
        let steps = self.fixed_step.advance(dt);
        {
            let mut world = self.world.borrow_mut();
            for _ in 0..steps {
                world.step(self.fixed_step.dt);
            }
        }
        if let Some(script) = &self.script {
            if let Err(error) = script.tick(dt) {
                log::error!("lua tick error: {error}");
                event_loop.exit();
                return;
            }
        }
        {
            let mut world = self.world.borrow_mut();
            let ragdolls = self.ragdolls.borrow();
            self.anims
                .borrow_mut()
                .update(dt, &mut world, &ragdolls);
        }
        let window = self.renderer.as_ref().map(|renderer| Arc::clone(renderer.window()));
        if let Some(window) = window {
            let mut world = self.world.borrow_mut();
            let mut shadow = self.shadow_quality.borrow_mut();
            let mut aa = self.antialiasing.borrow_mut();
            self.editor
                .run_ui(&window, &mut world, &mut shadow, &mut aa);
        }
        let quality = *self.shadow_quality.borrow();
        let aa = *self.antialiasing.borrow();
        if let Some(renderer) = self.renderer.as_mut() {
            if renderer.shadow_quality() != quality {
                renderer.set_shadow_quality(quality);
            }
            if renderer.antialiasing() != aa {
                renderer.set_antialiasing(aa);
            }
        }
        self.sync_meshes();
        let editor = &mut self.editor;
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let camera = *self.camera.borrow();
        let result = if editor.is_gpu_initialized() {
            let size = renderer.size();
            let (width, height) = size;
            renderer.render_with_overlay(&camera, |device, queue, encoder, view| {
                editor.render_overlay(device, queue, encoder, view, [width, height])
            })
        } else {
            renderer.render(&camera)
        };
        if let Err(error) = result {
            log::error!("render error: {error}");
            event_loop.exit();
            return;
        }
        renderer.window().request_redraw();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_some() {
            return;
        }
        let window = match event_loop.create_window(
            Window::default_attributes()
                .with_title("DeliraEngine")
                .with_inner_size(PhysicalSize::new(1280, 720)),
        ) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                log::error!("failed to create window: {error}");
                event_loop.exit();
                return;
            }
        };
        let renderer = match Renderer::new(window) {
            Ok(renderer) => renderer,
            Err(error) => {
                log::error!("failed to initialize renderer: {error}");
                event_loop.exit();
                return;
            }
        };
        self.editor
            .init_gpu(renderer.device(), renderer.format(), renderer.window().as_ref());
        let script = match ScriptEngine::new(
            Rc::clone(&self.world),
            Rc::clone(&self.camera),
            Rc::clone(&self.ragdolls),
            Rc::clone(&self.anims),
            Rc::clone(&self.shadow_quality),
            Rc::clone(&self.antialiasing),
        ) {
            Ok(script) => script,
            Err(error) => {
                log::error!("failed to initialize lua: {error}");
                event_loop.exit();
                return;
            }
        };
        if let Err(error) = script.run_file(&self.script_path) {
            log::error!("failed to run script '{}': {error}", self.script_path);
            event_loop.exit();
            return;
        }
        log::info!("loaded script {}", self.script_path);
        renderer.window().request_redraw();
        self.renderer = Some(renderer);
        self.script = Some(script);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let window = self.renderer.as_ref().map(|renderer| Arc::clone(renderer.window()));
        let editor_consumed = match window {
            Some(window) => self.editor.on_window_event(window.as_ref(), &event),
            None => false,
        };
        let always_handle = matches!(
            &event,
            WindowEvent::CloseRequested | WindowEvent::Resized(_) | WindowEvent::RedrawRequested
        );
        if editor_consumed && !always_handle {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Escape),
                        ..
                    },
                ..
            } => event_loop.exit(),
            WindowEvent::RedrawRequested => self.frame(event_loop),
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();
    let script_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "scripts/demo.lua".to_string());
    let event_loop = EventLoop::new()?;
    let mut app = App::new(script_path);
    event_loop.run_app(&mut app)?;
    Ok(())
}
