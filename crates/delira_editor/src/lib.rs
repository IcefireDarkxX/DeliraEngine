use delira_core::glam::Vec3;
use delira_core::{Antialiasing, ShadowQuality};
use delira_physics::{BodyHandle, BodyParams, PhysicsWorld, Shape};
use winit::window::Window;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnKind {
    Box,
    Ball,
}

struct GpuState {
    renderer: egui_wgpu::Renderer,
    state: egui_winit::State,
    painted: Vec<egui::ClippedPrimitive>,
    pixels_per_point: f32,
    textures_delta: egui::TexturesDelta,
    pending_free: Vec<egui::TextureId>,
}

pub struct Editor {
    ctx: egui::Context,
    gpu: Option<GpuState>,
    selected: Option<usize>,
    spawn_kind: SpawnKind,
    spawn_size: f32,
    spawn_position: [f32; 3],
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

impl Editor {
    pub fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            gpu: None,
            selected: None,
            spawn_kind: SpawnKind::Box,
            spawn_size: 0.5,
            spawn_position: [0.0, 3.0, 0.0],
        }
    }

    pub fn context(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn is_gpu_initialized(&self) -> bool {
        self.gpu.is_some()
    }

    pub fn init_gpu(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, window: &Window) {
        if self.gpu.is_some() {
            return;
        }
        let renderer = egui_wgpu::Renderer::new(device, format, None, 1, false);
        let state = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            None,
            None,
            None,
        );
        self.gpu = Some(GpuState {
            renderer,
            state,
            painted: Vec::new(),
            pixels_per_point: 1.0,
            textures_delta: egui::TexturesDelta::default(),
            pending_free: Vec::new(),
        });
    }

    pub fn on_window_event(&mut self, window: &Window, event: &winit::event::WindowEvent) -> bool {
        self.gpu
            .as_mut()
            .map(|gpu| gpu.state.on_window_event(window, event).consumed)
            .unwrap_or(false)
    }

    pub fn select(&mut self, index: Option<usize>) {
        self.selected = index;
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn set_selected_position(&mut self, world: &mut PhysicsWorld, position: [f32; 3]) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        if index >= world.bodies().len() {
            return false;
        }
        world.body_mut(BodyHandle(index)).position = Vec3::new(position[0], position[1], position[2]);
        true
    }

    pub fn set_selected_static(&mut self, world: &mut PhysicsWorld, is_static: bool) -> bool {
        let Some(index) = self.selected else {
            return false;
        };
        if index >= world.bodies().len() {
            return false;
        }
        world.body_mut(BodyHandle(index)).set_static(is_static);
        true
    }

    pub fn spawn_body(&mut self, world: &mut PhysicsWorld) -> BodyHandle {
        let size = self.spawn_size.max(0.05);
        let shape = match self.spawn_kind {
            SpawnKind::Box => Shape::Box {
                half_extents: Vec3::splat(size),
            },
            SpawnKind::Ball => Shape::Ball { radius: size },
        };
        world.spawn_body(BodyParams {
            shape,
            position: Vec3::new(
                self.spawn_position[0],
                self.spawn_position[1],
                self.spawn_position[2],
            ),
            is_static: false,
            friction: 0.6,
            restitution: 0.2,
            ..Default::default()
        })
    }

    pub fn run_ui(
        &mut self,
        window: &Window,
        world: &mut PhysicsWorld,
        shadow: &mut ShadowQuality,
        aa: &mut Antialiasing,
    ) {
        let raw_input = {
            let Some(gpu) = self.gpu.as_mut() else {
                return;
            };
            gpu.state.take_egui_input(window)
        };
        let ctx = self.ctx.clone();
        let full_output = ctx.run(raw_input, |ctx| self.build_ui(ctx, world, shadow, aa));
        let egui::FullOutput {
            platform_output,
            textures_delta,
            shapes,
            pixels_per_point,
            ..
        } = full_output;
        let painted = ctx.tessellate(shapes, pixels_per_point);
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.state.handle_platform_output(window, platform_output);
            gpu.painted = painted;
            gpu.pixels_per_point = pixels_per_point;
            gpu.textures_delta = textures_delta;
        }
    }

    pub fn build_ui(
        &mut self,
        ctx: &egui::Context,
        world: &mut PhysicsWorld,
        shadow: &mut ShadowQuality,
        aa: &mut Antialiasing,
    ) {
        egui::SidePanel::left("delira_editor_panel")
            .default_width(320.0)
            .show(ctx, |ui| {
                ui.heading("Delira Editor");
                ui.label("Modifica la scena durante il gioco");
                ui.separator();

                ui.heading("Scena");
                ui.label(format!("Corpi: {}", world.bodies().len()));
                let snapshot: Vec<(usize, String)> = world
                    .bodies()
                    .iter()
                    .enumerate()
                    .map(|(index, body)| {
                        let shape = match body.shape {
                            Shape::Ball { radius } => format!("sfera r={radius:.2}"),
                            Shape::Box { half_extents } => {
                                format!("box {:.2}", half_extents.x)
                            }
                        };
                        let state = if body.is_static {
                            "statico"
                        } else {
                            "dinamico"
                        };
                        (index, format!("#{} {} [{}]", index, shape, state))
                    })
                    .collect();
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (index, label) in snapshot {
                            if ui
                                .selectable_label(self.selected == Some(index), label)
                                .clicked()
                            {
                                self.selected = Some(index);
                            }
                        }
                    });

                if let Some(index) = self.selected {
                    if index >= world.bodies().len() {
                        self.selected = None;
                    } else {
                        ui.separator();
                        ui.heading(format!("Corpo #{}", index));
                        let handle = BodyHandle(index);
                        let mut position = world.body(handle).position;
                        let previous = position;
                        ui.horizontal(|ui| {
                            ui.label("Posizione");
                            ui.add(egui::DragValue::new(&mut position.x).speed(0.05).prefix("x "));
                            ui.add(egui::DragValue::new(&mut position.y).speed(0.05).prefix("y "));
                            ui.add(egui::DragValue::new(&mut position.z).speed(0.05).prefix("z "));
                        });
                        if position != previous {
                            self.set_selected_position(
                                world,
                                [position.x, position.y, position.z],
                            );
                        }
                        let mut is_static = world.body(handle).is_static;
                        if ui.checkbox(&mut is_static, "Corpo statico").changed() {
                            self.set_selected_static(world, is_static);
                        }
                    }
                }

                ui.separator();
                ui.heading("Spawn corpo");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.spawn_kind, SpawnKind::Box, "Box");
                    ui.selectable_value(&mut self.spawn_kind, SpawnKind::Ball, "Sfera");
                });
                ui.add(
                    egui::DragValue::new(&mut self.spawn_size)
                        .speed(0.05)
                        .range(0.05..=5.0)
                        .prefix("Dimensione "),
                );
                ui.horizontal(|ui| {
                    ui.label("Posizione");
                    ui.add(
                        egui::DragValue::new(&mut self.spawn_position[0])
                            .speed(0.1)
                            .prefix("x "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.spawn_position[1])
                            .speed(0.1)
                            .prefix("y "),
                    );
                    ui.add(
                        egui::DragValue::new(&mut self.spawn_position[2])
                            .speed(0.1)
                            .prefix("z "),
                    );
                });
                if ui.button("Aggiungi corpo").clicked() {
                    self.spawn_body(world);
                }

                ui.separator();
                ui.heading("Rendering");
                egui::ComboBox::from_label("Qualità ombre")
                    .selected_text(shadow.name())
                    .show_ui(ui, |ui| {
                        for quality in ShadowQuality::ALL {
                            ui.selectable_value(shadow, quality, quality.name());
                        }
                    });
                egui::ComboBox::from_label("Antialiasing")
                    .selected_text(aa.name())
                    .show_ui(ui, |ui| {
                        for quality in Antialiasing::ALL {
                            ui.selectable_value(aa, quality, quality.name());
                        }
                    });
            });
    }

    pub fn render_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size_in_pixels: [u32; 2],
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = self.gpu.as_mut() else {
            return Vec::new();
        };
        for id in &gpu.pending_free {
            gpu.renderer.free_texture(id);
        }
        gpu.pending_free.clear();
        for (id, delta) in gpu.textures_delta.set.drain(..) {
            gpu.renderer.update_texture(device, queue, id, &delta);
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels,
            pixels_per_point: gpu.pixels_per_point,
        };
        let callback_buffers = gpu.renderer.update_buffers(
            device,
            queue,
            encoder,
            &gpu.painted,
            &screen,
        );
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("delira-editor-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            gpu.renderer.render(
                &mut pass.forget_lifetime(),
                &gpu.painted,
                &screen,
            );
        }
        gpu.pending_free.append(&mut gpu.textures_delta.free);
        callback_buffers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world_with_body(is_static: bool) -> PhysicsWorld {
        let mut world = PhysicsWorld::new();
        world.spawn_body(BodyParams {
            shape: Shape::Box {
                half_extents: Vec3::splat(0.5),
            },
            position: Vec3::new(0.0, 5.0, 0.0),
            is_static,
            ..Default::default()
        });
        world
    }

    #[test]
    fn spawn_body_adds_dynamic_body_at_requested_position() {
        let mut editor = Editor::new();
        let mut world = PhysicsWorld::new();
        editor.spawn_kind = SpawnKind::Ball;
        editor.spawn_size = 0.75;
        editor.spawn_position = [1.0, 2.0, 3.0];
        let handle = editor.spawn_body(&mut world);
        assert_eq!(world.bodies().len(), 1);
        let body = world.body(handle);
        assert!(!body.is_static);
        assert_eq!(body.position, Vec3::new(1.0, 2.0, 3.0));
        assert!(matches!(body.shape, Shape::Ball { radius } if (radius - 0.75).abs() < 1e-6));
    }

    #[test]
    fn selected_body_can_be_moved_and_toggled() {
        let mut editor = Editor::new();
        let mut world = world_with_body(true);
        editor.select(Some(0));
        assert!(editor.set_selected_position(&mut world, [1.0, 2.0, 3.0]));
        assert_eq!(world.body(BodyHandle(0)).position, Vec3::new(1.0, 2.0, 3.0));
        assert!(editor.set_selected_static(&mut world, false));
        assert!(!world.body(BodyHandle(0)).is_static);
        assert!(world.body(BodyHandle(0)).inv_mass > 0.0);
        editor.select(Some(10));
        assert!(!editor.set_selected_position(&mut world, [9.0, 9.0, 9.0]));
    }

    #[test]
    fn ui_builds_headless_without_panic() {
        let mut editor = Editor::new();
        let mut world = world_with_body(false);
        let mut shadow = ShadowQuality::Medium;
        let mut aa = Antialiasing::Msaa4;
        let ctx = editor.context().clone();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            editor.build_ui(ctx, &mut world, &mut shadow, &mut aa)
        });
    }
}
