//! 调试面板：通用信息，加上具体场景提供的控件。文字用英文：egui 自带字体不含中文。

use crate::{camera::Camera, s3, world::World};

pub struct DebugPanel {
    /// 平滑后的帧时间（秒）。
    frame_time: f32,
}

impl Default for DebugPanel {
    fn default() -> Self {
        Self { frame_time: 1.0 / 60.0 }
    }
}

impl DebugPanel {
    pub fn frame(&mut self, dt: f32) {
        self.frame_time += 0.05 * (dt - self.frame_time);
    }

    pub fn show(&self, ui: &mut egui::Ui, world: &mut dyn World, camera: &mut Camera) {
        egui::Window::new("Debug").resizable(false).default_width(230.0).show(ui.ctx(), |ui| {
            ui.label(format!("{:.0} fps  ({:.1} ms)", 1.0 / self.frame_time, self.frame_time * 1000.0));

            let position = camera.pose.w_axis;
            ui.label(format!("position  {position:.2}"));
            let scene = world.scene();
            let angle = s3::distance(position, scene.light.position);
            ui.label(format!("to light  {:.2}  ({angle:.2} rad)", angle * scene.radius));

            ui.separator();
            world.debug_ui(ui, camera);
        });
    }
}
