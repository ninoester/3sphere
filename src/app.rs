//! 窗口、交换链与主循环。

use crate::{
    camera::Camera,
    controls::Controls,
    debug_panel::DebugPanel,
    gui::Gui,
    renderer::Renderer,
    scene::Scene,
    world::World,
};
use glam::Vec2;
use std::{sync::Arc, time::Instant};
use wgpu::CurrentSurfaceTexture;
use winit::{
    application::ApplicationHandler,
    event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorGrabMode, Window, WindowId},
};

pub fn run(world: impl World, camera: Camera) {
    let mut app = App {
        world,
        camera,
        controls: Controls::default(),
        debug_panel: DebugPanel::default(),
        view: None,
        last_frame: Instant::now(),
    };
    EventLoop::new().unwrap().run_app(&mut app).unwrap();
}

struct App<W> {
    world: W,
    camera: Camera,
    controls: Controls,
    debug_panel: DebugPanel,
    view: Option<View>,
    last_frame: Instant,
}

impl<W: World> ApplicationHandler for App<W> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let attributes = Window::default_attributes().with_title("S³");
        let window = Arc::new(event_loop.create_window(attributes).unwrap());
        self.view = Some(View::new(window, self.world.scene()));
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        let used_by_gui = view.gui_event(&event);
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => view.resize(size.width, size.height),
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } if !used_by_gui => {
                view.capture_mouse(true)
            }
            WindowEvent::Focused(false) => {
                view.capture_mouse(false);
                self.controls.reset();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if key == KeyCode::Escape {
                        view.capture_mouse(false);
                    }
                    self.controls.key(key, event.state.is_pressed());
                }
            }
            WindowEvent::RedrawRequested => {
                let dt = self.last_frame.elapsed().as_secs_f32();
                self.last_frame = Instant::now();
                self.world.update(dt);
                self.controls.update(&mut self.camera, self.world.scene().radius, dt);
                self.debug_panel.frame(dt);
                view.draw(&mut self.world, &mut self.camera, &self.debug_panel);
                view.window.request_redraw();
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event
            && self.view.as_ref().is_some_and(|view| view.mouse_captured)
        {
            self.controls.mouse_moved(Vec2::new(x as f32, y as f32));
        }
    }
}

/// 窗口及其绑定的 GPU 资源。
struct View {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    gui: Gui,
    mouse_captured: bool,
}

impl View {
    fn new(window: Arc<Window>, scene: &Scene) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone()).unwrap();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: Renderer::FEATURES,
        ..Default::default()
    }))
    .unwrap();

        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).unwrap();
        // 着色器输出线性颜色，交给 sRGB 格式的交换链编码。
        let formats = surface.get_capabilities(&adapter).formats;
        config.format = formats.into_iter().find(|format| format.is_srgb()).unwrap_or(config.format);
        surface.configure(&device, &config);

        let gui = Gui::new(&window, &device, config.format);
        let renderer = Renderer::new(device, queue, config.format, scene);
        Self { window, surface, config, renderer, gui, mouse_captured: false }
    }

    /// 把事件交给界面，返回是否被占用。
    fn gui_event(&mut self, event: &WindowEvent) -> bool {
        // 鼠标被捕获时光标不可见，不应再触碰面板。
        let hidden_cursor = self.mouse_captured && matches!(event, WindowEvent::CursorMoved { .. });
        !hidden_cursor && self.gui.on_window_event(&self.window, event)
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(self.renderer.device(), &self.config);
    }

    fn capture_mouse(&mut self, capture: bool) {
        if capture {
            // 各平台支持的模式不同：优先锁定，否则限制在窗口内。
            let _ = self
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined));
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
        }
        self.window.set_cursor_visible(!capture);
        self.mouse_captured = capture;
    }

    fn draw(&mut self, world: &mut dyn World, camera: &mut Camera, debug_panel: &DebugPanel) {
        match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(frame) | CurrentSurfaceTexture::Suboptimal(frame) => {
                self.renderer.render(world.scene(), camera, &frame.texture);
                let (device, queue) = (self.renderer.device(), self.renderer.queue());
                self.gui.draw(&self.window, device, queue, &frame.texture, |ui| debug_panel.show(ui, world, camera));
                queue.present(frame);
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.surface.configure(self.renderer.device(), &self.config)
            }
            CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => {}
            CurrentSurfaceTexture::Validation => panic!("获取交换链纹理失败"),
        }
    }
}
