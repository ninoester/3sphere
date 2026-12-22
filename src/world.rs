//! 应用与具体场景之间的接口。

use crate::{camera::Camera, scene::Scene};

pub trait World {
    fn scene(&self) -> &Scene;

    /// 在调试面板中加入本场景的控件，可以修改场景和相机。
    fn debug_ui(&mut self, _ui: &mut egui::Ui, _camera: &mut Camera) {}
}
