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

// 长度单位：地球半径。
const EARTH_RADIUS: f32 = 1.0;
const LAMP_RADIUS: f32 = 0.06;
const EYE_HEIGHT: f32 = 0.06;
const START_DISTANCE: f32 = 4.0;
/// 黄土（线性 RGB）。
const LOESS: Vec3 = Vec3::new(0.50, 0.31, 0.12);

fn main() {
    let demo = EarthDemo::new(3.0);
    let camera = Camera::new(demo.start_pose());
    app::run(demo, camera);
}

struct EarthDemo {
    scene: Scene,
}

impl EarthDemo {
    fn new(universe_radius: f32) -> Self {
        let earth = Object {
            mesh: Mesh::uv_sphere(1.0, 64, 128),
            material: Material {
                texture: image::load_from_memory(include_bytes!("../assets/earth.jpg")).unwrap().to_rgba8(),
                emissive: false,
                interior: Some(LOESS),
            },
            pose: Mat4::IDENTITY,
            scale: EARTH_RADIUS,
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
        let light = PointLight { position: antipode_pose().w_axis, intensity: intensity_for(universe_radius) };
        Self { scene: Scene { radius: universe_radius, objects: vec![earth, lamp], light } }
    }

    /// 改变宇宙大小。地球大小不变，相机到地心的实际距离也不变；
    /// 宇宙小到放不下这段距离时，相机停在对拓点。
    fn set_universe_radius(&mut self, radius: f32, camera: &mut Camera) {
        let from_earth = s3::displacement(camera.pose.w_axis);
        let orientation = s3::translation(from_earth).transpose() * camera.pose;
        let rescaled = (from_earth * self.scene.radius / radius).clamp_length_max(PI);
        camera.pose = s3::orthonormalize(s3::translation(rescaled) * orientation);

        self.scene.radius = radius;
        self.scene.light.intensity = intensity_for(radius);
    }

    /// 正对地球；宇宙太小时退到地表与对拓点的中间。
    fn start_pose(&self) -> Mat4 {
        let distance = START_DISTANCE.min((EARTH_RADIUS + PI * self.scene.radius) / 2.0);
        s3::translation(Vec3::Z * distance / self.scene.radius)
    }

    /// 站在地表（纬度、经度，单位为度），头顶朝天，面向正北平视。
    fn surface_pose(&self, latitude: f32, longitude: f32) -> Mat4 {
        let location = Quat::from_rotation_y(longitude.to_radians()) * Quat::from_rotation_x(-latitude.to_radians());
        let climb = s3::translation(Vec3::Z * (EARTH_RADIUS + EYE_HEIGHT) / self.scene.radius);
        Mat4::from_quat(location) * climb * Mat4::from_rotation_x(FRAC_PI_2)
    }
}

impl World for EarthDemo {
    fn scene(&self) -> &Scene {
        &self.scene
    }

    fn debug_ui(&mut self, ui: &mut egui::Ui, camera: &mut Camera) {
        // 下限保证宇宙（对拓点距离 πR）放得下地球、光源小球和站立的空间。
        let mut radius = self.scene.radius;
        if ui.add(egui::Slider::new(&mut radius, 0.4..=100.0).logarithmic(true).text("Universe R")).changed() {
            self.set_universe_radius(radius, camera);
        }

        ui.separator();
        ui.label("Teleport");
        for (name, pose) in [
            ("Start", self.start_pose()),
            ("Antipode (light)", antipode_pose()),
            ("Earth surface", self.surface_pose(10.0, 20.0)),
        ] {
            if ui.button(name).clicked() {
                camera.pose = pose;
            }
        }
    }
}

/// 使地表辐照度恒为 1 的光强，亮度不随 R 变化。
fn intensity_for(universe_radius: f32) -> f32 {
    (universe_radius * (EARTH_RADIUS / universe_radius).sin()).powi(2)
}

/// 从地心走半圈到达的对拓点。
fn antipode_pose() -> Mat4 {
    s3::translation(Vec3::Z * PI)
}
