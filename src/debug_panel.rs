//! 调试面板：帧率、相机位置、传送按钮。

use crate::{camera::Camera, s3, scene::Scene};
use glam::Mat4;

/// 可传送到的命名位姿，由具体场景提供。名称用英文：egui 自带字体不含中文。
pub struct Bookmark {
    pub name: &'static str,
    pub pose: Mat4,
}

pub struct DebugPanel {
    bookmarks: Vec<Bookmark>,
    /// 平滑后的帧时间（秒）。
    frame_time: f32,
}

impl DebugPanel {
    pub fn new(bookmarks: Vec<Bookmark>) -> Self {
        Self { bookmarks, frame_time: 1.0 / 60.0 }
    }

    pub fn frame(&mut self, dt: f32) {
        self.frame_time += 0.05 * (dt - self.frame_time);
    }

    pub fn show(&self, ui: &mut egui::Ui, scene: &Scene, camera: &mut Camera) {
        egui::Window::new("Debug").resizable(false).default_width(230.0).show(ui.ctx(), |ui| {
            ui.label(format!("{:.0} fps  ({:.1} ms)", 1.0 / self.frame_time, self.frame_time * 1000.0));

            let position = camera.pose.w_axis;
            ui.label(format!("position  {position:.2}"));
            ui.label(format!("to light  {:.2} rad", s3::distance(position, scene.light.position)));

            ui.separator();
            ui.label("Teleport");
            for bookmark in &self.bookmarks {
                if ui.button(bookmark.name).clicked() {
                    camera.pose = bookmark.pose;
                }
            }
        });
    }
}
