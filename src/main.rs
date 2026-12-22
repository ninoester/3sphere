//! 演示场景：黄土填充的实心地球，以及位于地心对拓点的点光源。

use glam::{Mat4, Quat, Vec3};
use image::{Rgba, RgbaImage};
use s3_engine::{
    app,
    camera::Camera,
    mesh::Mesh,
    s3,
    scene::{Material, Object, PointLight, Scene},
    world::World,
};
use std::f32::consts::{FRAC_PI_2, PI};

const LAMP_RADIUS: f32 = 0.02;
const EYE_HEIGHT: f32 = 0.02;
/// 黄土（线性 RGB）。
const LOESS: Vec3 = Vec3::new(0.50, 0.31, 0.12);
/// `EarthDemo::new` 中地球在 `Scene::objects` 里的下标。
const EARTH: usize = 0;

fn main() {
    app::run(EarthDemo::new(0.3), Camera::new(start_pose()));
}

struct EarthDemo {
    scene: Scene,
    /// 地球半径 R（弧度，S³ 半径为 1）。
    earth_radius: f32,
}

impl EarthDemo {
    fn new(earth_radius: f32) -> Self {
        let earth = Object {
            mesh: Mesh::uv_sphere(1.0, 64, 128),
            material: Material {
                texture: image::load_from_memory(include_bytes!("../assets/earth.jpg")).unwrap().to_rgba8(),
                emissive: false,
                interior: Some(LOESS),
            },
            pose: Mat4::IDENTITY,
            scale: 1.0,
        };
        // 小球只用来标出理想点光源的位置。
        let lamp = Object {
            mesh: Mesh::uv_sphere(1.0, 16, 32),
            material: Material {
                texture: RgbaImage::from_pixel(1, 1, Rgba([255, 240, 200, 255])),
                emissive: true,
                interior: None,
            },
            pose: antipode_pose(),
            scale: LAMP_RADIUS,
        };
        let light = PointLight { position: antipode_pose().w_axis, intensity: 0.0 };

        let mut demo = Self { scene: Scene { objects: vec![earth, lamp], light }, earth_radius };
        demo.apply_radius();
        demo
    }

    fn apply_radius(&mut self) {
        self.scene.objects[EARTH].scale = self.earth_radius;
        // 抵消 1/sin²d，使地表辐照度恒为 1，亮度不随 R 变化。
        self.scene.light.intensity = self.earth_radius.sin().powi(2);
    }

    /// 站在地表（纬度、经度，单位为度），头顶朝天，面向正北平视。
    fn surface_pose(&self, latitude: f32, longitude: f32) -> Mat4 {
        let location = Quat::from_rotation_y(longitude.to_radians()) * Quat::from_rotation_x(-latitude.to_radians());
        let climb = s3::translation(Vec3::Z * (self.earth_radius + EYE_HEIGHT));
        Mat4::from_quat(location) * climb * Mat4::from_rotation_x(FRAC_PI_2)
    }
}

impl World for EarthDemo {
    fn scene(&self) -> &Scene {
        &self.scene
    }

    fn debug_ui(&mut self, ui: &mut egui::Ui, camera: &mut Camera) {
        // 上限留出光源小球和站立的空间：地球最大时几乎填满整个宇宙。
        let radius = egui::Slider::new(&mut self.earth_radius, 0.05..=3.1).text("Earth R (rad)");
        if ui.add(radius).changed() {
            self.apply_radius();
        }

        ui.separator();
        ui.label("Teleport");
        for (name, pose) in [
            ("Start", start_pose()),
            ("Antipode (light)", antipode_pose()),
            ("Earth surface", self.surface_pose(10.0, 20.0)),
        ] {
            if ui.button(name).clicked() {
                camera.pose = pose;
            }
        }
    }
}

fn start_pose() -> Mat4 {
    s3::translation(Vec3::Z * 1.2)
}

/// 从地心走半圈到达的对拓点。
fn antipode_pose() -> Mat4 {
    s3::translation(Vec3::Z * PI)
}
