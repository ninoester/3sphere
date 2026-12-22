//! egui 与 winit、wgpu 的接线。只负责把界面画到纹理上，不关心界面内容。

use winit::{event::WindowEvent, window::Window};

pub struct Gui {
    context: egui::Context,
    input: egui_winit::State,
    renderer: egui_wgpu::Renderer,
}

impl Gui {
    pub fn new(window: &Window, device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let context = egui::Context::default();
        let max_texture_side = device.limits().max_texture_dimension_2d as usize;
        let input = egui_winit::State::new(
            context.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            None,
            Some(max_texture_side),
        );
        let renderer = egui_wgpu::Renderer::new(device, format, Default::default());
        Self { context, input, renderer }
    }

    /// 返回 true 表示事件已被界面占用（例如点在面板上）。
    pub fn on_window_event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        self.input.on_window_event(window, event).consumed
    }

    /// 运行 `contents` 并叠加绘制到 `target`。
    pub fn draw(
        &mut self,
        window: &Window,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::Texture,
        contents: impl FnMut(&mut egui::Ui),
    ) {
        let mut output = self.context.run_ui(self.input.take_egui_input(window), contents);
        self.input.handle_platform_output(window, output.platform_output);

        let primitives = self.context.tessellate(output.shapes, output.pixels_per_point);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [target.width(), target.height()],
            pixels_per_point: output.pixels_per_point,
        };
        for (id, deltas) in output.textures_delta.set.drain() {
            for delta in &deltas {
                self.renderer.update_texture(device, queue, id, delta);
            }
        }

        let mut encoder = device.create_command_encoder(&Default::default());
        self.renderer.update_buffers(device, queue, &mut encoder, &primitives, &screen);
        {
            let view = target.create_view(&Default::default());
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.renderer.render(&mut pass, &primitives, &screen);
        }
        queue.submit([encoder.finish()]);

        for id in output.textures_delta.free.drain() {
            self.renderer.free_texture(&id);
        }
    }
}
