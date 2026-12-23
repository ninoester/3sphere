//! 演示场景：黄土填充的实心地球、绕它匀速转动的月球，以及位于地心对拓点的点光源。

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
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    ops::RangeInclusive,
};

// 长度单位：地球半径。
const EARTH_RADIUS: f32 = 1.0;
const MOON_RADIUS: f32 = 0.273;
/// 月球轨道面与赤道面的夹角（弧度）。
const MOON_INCLINATION: f32 = 0.35;
const LAMP_RADIUS: f32 = 0.06;
const EYE_HEIGHT: f32 = 0.06;
const START_DISTANCE: f32 = 4.0;
/// 黄土（线性 RGB）。
const LOESS: Vec3 = Vec3::new(0.50, 0.31, 0.12);
/// 月壤（线性 RGB）。
const REGOLITH: Vec3 = Vec3::new(0.20, 0.19, 0.18);

/// 月球在 `Scene::objects` 中的下标。
const MOON: usize = 2;

fn main() {
    let demo = EarthDemo::new(3.0);
    let camera = Camera::new(demo.start_pose());
    app::run(demo, camera);
}

struct EarthDemo {
    scene: Scene,
    /// 地心到月心的测地距离（长度单位）。
    moon_distance: f32,
    /// 月球公转角速度（弧度/秒）。
    moon_speed: f32,
    /// 月球当前的轨道角（弧度）。
    moon_angle: f32,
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
        let moon = Object {
            mesh: Mesh::uv_sphere(1.0, 32, 64),
            material: Material {
                texture: image::load_from_memory(include_bytes!("../assets/moon.jpg")).unwrap().to_rgba8(),
                emissive: false,
                interior: Some(REGOLITH),
            },
            pose: Mat4::IDENTITY, // 由 place_moon 设置
            scale: MOON_RADIUS,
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
        let mut demo = Self {
            scene: Scene { radius: universe_radius, objects: vec![earth, lamp, moon], light },
            moon_distance: 2.5,
            moon_speed: 20f32.to_radians(),
            moon_angle: 1.0,
        };
        demo.place_moon();
        demo
    }

    /// 月球不碰到地球和光源小球的距离范围。
    fn moon_distance_range(&self) -> RangeInclusive<f32> {
        EARTH_RADIUS + MOON_RADIUS..=PI * self.scene.radius - LAMP_RADIUS - MOON_RADIUS
    }

    /// 按轨道参数摆放月球。潮汐锁定：贴图正面（经度 0）始终朝向地球。
    fn place_moon(&mut self) {
        let range = self.moon_distance_range();
        self.moon_distance = self.moon_distance.clamp(*range.start(), *range.end());
        self.scene.objects[MOON].pose = Mat4::from_rotation_x(MOON_INCLINATION)
            * Mat4::from_rotation_y(self.moon_angle)
            * s3::translation(Vec3::Z * self.moon_distance / self.scene.radius)
            * Mat4::from_rotation_y(PI);
    }

    /// 改变宇宙大小。地球大小不变，相机、月球到地心的实际距离也不变；
    /// 宇宙小到放不下这段距离时，相机停在对拓点，月球停在光源小球旁。
    fn set_universe_radius(&mut self, radius: f32, camera: &mut Camera) {
        let from_earth = s3::displacement(camera.pose.w_axis);
        let orientation = s3::translation(from_earth).transpose() * camera.pose;
        let rescaled = (from_earth * self.scene.radius / radius).clamp_length_max(PI);
        camera.pose = s3::orthonormalize(s3::translation(rescaled) * orientation);

        self.scene.radius = radius;
        self.scene.light.intensity = intensity_for(radius);
        self.place_moon();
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

    fn update(&mut self, dt: f32) {
        self.moon_angle = (self.moon_angle + self.moon_speed * dt).rem_euclid(TAU);
        self.place_moon();
    }

    fn debug_ui(&mut self, ui: &mut egui::Ui, camera: &mut Camera) {
        // 下限保证宇宙（对拓点距离 πR）放得下地球、月球和光源小球。
        let mut radius = self.scene.radius;
        if ui.add(egui::Slider::new(&mut radius, 0.55..=100.0).logarithmic(true).text("Universe R")).changed() {
            self.set_universe_radius(radius, camera);
        }

        ui.separator();
        ui.label("Moon");
        let range = self.moon_distance_range();
        ui.add(egui::Slider::new(&mut self.moon_distance, range).logarithmic(true).text("Distance"));
        let mut degrees = self.moon_speed.to_degrees();
        if ui.add(egui::Slider::new(&mut degrees, 0.0..=180.0).suffix("°/s").text("Speed")).changed() {
            self.moon_speed = degrees.to_radians();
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

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec4;

    fn moon_position(demo: &EarthDemo) -> Vec4 {
        demo.scene.objects[MOON].pose.w_axis
    }

    #[test]
    fn moon_moves_uniformly_on_a_circle() {
        let mut demo = EarthDemo::new(3.0);
        demo.moon_distance = 4.0;
        demo.moon_speed = TAU / 8.0;
        demo.place_moon();
        let start = moon_position(&demo);
        let mut previous = start;
        let mut steps = Vec::new();
        for _ in 0..8 {
            demo.update(1.0);
            let position = moon_position(&demo);
            assert!((s3::distance(position, Vec4::W) * 3.0 - 4.0).abs() < 1e-4);
            steps.push(s3::distance(position, previous));
            previous = position;
        }
        assert!(steps.iter().all(|step| (step - steps[0]).abs() < 1e-4 && *step > 0.1), "{steps:?}");
        assert!(previous.abs_diff_eq(start, 1e-4), "8 秒应恰好转一圈");
    }

    #[test]
    fn moon_keeps_its_distance_and_fits_when_the_universe_resizes() {
        let mut demo = EarthDemo::new(3.0);
        let mut camera = Camera::new(demo.start_pose());
        for radius in [100.0, 3.0, 0.55] {
            demo.set_universe_radius(radius, &mut camera);
            let range = demo.moon_distance_range();
            assert!(range.start() < range.end());
            let distance = s3::distance(moon_position(&demo), Vec4::W) * radius;
            assert!((distance - 2.5f32.min(*range.end())).abs() < 1e-3, "R={radius} d={distance}");
        }
    }
}
