//! 演示场景：黄土填充的实心地球、绕它匀速转动的月球，以及静止在地心对拓点或绕地球转动的点光源。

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
/// 光源轨道面与赤道面的夹角（弧度）。
const LIGHT_INCLINATION: f32 = -0.35;
const LAMP_RADIUS: f32 = 0.06;
const EYE_HEIGHT: f32 = 0.06;
const START_DISTANCE: f32 = 4.0;
/// 黄土（线性 RGB）。
const LOESS: Vec3 = Vec3::new(0.50, 0.31, 0.12);
/// 月壤（线性 RGB）。
const REGOLITH: Vec3 = Vec3::new(0.20, 0.19, 0.18);

/// 光源小球和月球在 `Scene::objects` 中的下标。
const LAMP: usize = 1;
const MOON: usize = 2;

fn main() {
    let demo = EarthDemo::new(3.0);
    let camera = Camera::new(demo.start_pose());
    app::run(demo, camera);
}

/// 绕地心的匀速圆轨道。
struct Orbit {
    /// 到地心的测地距离（长度单位）。
    distance: f32,
    /// 角速度（弧度/秒）。
    speed: f32,
    /// 当前的轨道角（弧度）。
    angle: f32,
    /// 轨道面与赤道面的夹角（弧度）。
    inclination: f32,
}

impl Orbit {
    fn advance(&mut self, dt: f32) {
        self.angle = (self.angle + self.speed * dt).rem_euclid(TAU);
    }

    fn clamp_distance(&mut self, range: RangeInclusive<f32>) {
        self.distance = self.distance.clamp(*range.start(), *range.end());
    }

    /// 潮汐锁定：物体正面（经度 0）始终朝向地球。
    fn pose(&self, universe_radius: f32) -> Mat4 {
        Mat4::from_rotation_x(self.inclination)
            * Mat4::from_rotation_y(self.angle)
            * s3::translation(Vec3::Z * self.distance / universe_radius)
            * Mat4::from_rotation_y(PI)
    }

    fn debug_ui(&mut self, ui: &mut egui::Ui, range: RangeInclusive<f32>) {
        ui.add(egui::Slider::new(&mut self.distance, range).logarithmic(true).text("Distance"));
        let mut degrees = self.speed.to_degrees();
        if ui.add(egui::Slider::new(&mut degrees, 0.0..=180.0).suffix("°/s").text("Speed")).changed() {
            self.speed = degrees.to_radians();
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum LightMode {
    /// 静止在地心的对拓点。
    Antipode,
    /// 沿 `EarthDemo::light_orbit` 绕地球转动。
    Orbit,
}

struct EarthDemo {
    scene: Scene,
    moon_orbit: Orbit,
    light_mode: LightMode,
    light_orbit: Orbit,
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
            pose: Mat4::IDENTITY, // 由 place_bodies 设置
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
            pose: antipode_pose(), // 由 place_bodies 设置
            scale: LAMP_RADIUS,
        };
        let light = PointLight { position: antipode_pose().w_axis, intensity: 0.0 }; // 由 place_bodies 设置
        let mut demo = Self {
            scene: Scene { radius: universe_radius, objects: vec![earth, lamp, moon], light },
            moon_orbit: Orbit {
                distance: 2.5,
                speed: 20f32.to_radians(),
                angle: 1.0,
                inclination: MOON_INCLINATION,
            },
            light_mode: LightMode::Antipode,
            light_orbit: Orbit {
                distance: 5.0,
                speed: 30f32.to_radians(),
                angle: 0.0,
                inclination: LIGHT_INCLINATION,
            },
        };
        demo.place_bodies();
        demo
    }

    /// 月球不碰到地球和对拓点处光源小球的距离范围。
    fn moon_distance_range(&self) -> RangeInclusive<f32> {
        EARTH_RADIUS + MOON_RADIUS..=PI * self.scene.radius - LAMP_RADIUS - MOON_RADIUS
    }

    /// 光源小球不碰到地球的距离范围，最远到对拓点。
    fn light_distance_range(&self) -> RangeInclusive<f32> {
        EARTH_RADIUS + LAMP_RADIUS..=PI * self.scene.radius
    }

    /// 按轨道参数和光源模式摆放月球与光源。
    fn place_bodies(&mut self) {
        let radius = self.scene.radius;
        self.moon_orbit.clamp_distance(self.moon_distance_range());
        self.light_orbit.clamp_distance(self.light_distance_range());
        self.scene.objects[MOON].pose = self.moon_orbit.pose(radius);

        let (pose, distance) = match self.light_mode {
            LightMode::Antipode => (antipode_pose(), PI * radius),
            LightMode::Orbit => (self.light_orbit.pose(radius), self.light_orbit.distance),
        };
        self.scene.objects[LAMP].pose = pose;
        self.scene.light = PointLight { position: pose.w_axis, intensity: intensity_for(radius, distance) };
    }

    /// 改变宇宙大小。地球大小不变，相机、月球、轨道上的光源到地心的实际距离也不变；
    /// 宇宙小到放不下这段距离时，相机停在对拓点，月球和光源停在各自范围的最远处。
    fn set_universe_radius(&mut self, radius: f32, camera: &mut Camera) {
        let from_earth = s3::displacement(camera.pose.w_axis);
        let orientation = s3::translation(from_earth).transpose() * camera.pose;
        let rescaled = (from_earth * self.scene.radius / radius).clamp_length_max(PI);
        camera.pose = s3::orthonormalize(s3::translation(rescaled) * orientation);

        self.scene.radius = radius;
        self.place_bodies();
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
        self.moon_orbit.advance(dt);
        if self.light_mode == LightMode::Orbit {
            self.light_orbit.advance(dt);
        }
        self.place_bodies();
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
        self.moon_orbit.debug_ui(ui, range);

        ui.separator();
        ui.label("Light");
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.light_mode, LightMode::Antipode, "Fixed at antipode");
            ui.radio_value(&mut self.light_mode, LightMode::Orbit, "Orbiting");
        });
        if self.light_mode == LightMode::Orbit {
            let range = self.light_distance_range();
            self.light_orbit.debug_ui(ui, range);
        }

        ui.separator();
        ui.label("Teleport");
        for (name, pose) in [
            ("Start", self.start_pose()),
            ("Antipode", antipode_pose()),
            ("Earth surface", self.surface_pose(10.0, 20.0)),
        ] {
            if ui.button(name).clicked() {
                camera.pose = pose;
            }
        }
    }
}

/// 使地表正对光源处辐照度恒为 1 的光强，亮度不随 R 和光源到地心的距离变化。
/// 光源在对拓点时，整个地表的辐照度都是 1。
fn intensity_for(universe_radius: f32, light_distance: f32) -> f32 {
    (universe_radius * ((light_distance - EARTH_RADIUS) / universe_radius).sin()).powi(2)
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
        demo.moon_orbit.distance = 4.0;
        demo.moon_orbit.speed = TAU / 8.0;
        demo.place_bodies();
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

    #[test]
    fn light_stays_at_the_antipode_by_default() {
        let mut demo = EarthDemo::new(3.0);
        for _ in 0..3 {
            demo.update(1.0);
            assert!(demo.scene.light.position.abs_diff_eq(-Vec4::W, 1e-5));
            assert!((demo.scene.light.intensity - (3.0 * (1.0f32 / 3.0).sin()).powi(2)).abs() < 1e-4);
        }
    }

    #[test]
    fn orbiting_light_circles_the_earth_and_returns_to_the_antipode() {
        let mut demo = EarthDemo::new(3.0);
        demo.light_mode = LightMode::Orbit;
        demo.light_orbit.speed = TAU / 8.0;
        demo.place_bodies();
        let start = demo.scene.light.position;
        for step in 1..=8 {
            demo.update(1.0);
            let light = &demo.scene.light;
            assert_eq!(light.position, demo.scene.objects[LAMP].pose.w_axis, "小球应跟随光源");
            assert!((s3::distance(light.position, Vec4::W) * 3.0 - 5.0).abs() < 1e-4);
            assert_eq!(light.position.abs_diff_eq(start, 1e-4), step == 8, "8 秒应恰好转一圈");
        }
        demo.light_mode = LightMode::Antipode;
        demo.update(1.0);
        assert!(demo.scene.light.position.abs_diff_eq(-Vec4::W, 1e-5));
    }

    #[test]
    fn orbiting_light_fits_when_the_universe_resizes() {
        let mut demo = EarthDemo::new(3.0);
        demo.light_mode = LightMode::Orbit;
        let mut camera = Camera::new(demo.start_pose());
        for radius in [100.0, 3.0, 0.55] {
            demo.set_universe_radius(radius, &mut camera);
            let distance = s3::distance(demo.scene.light.position, Vec4::W) * radius;
            assert!((distance - 5f32.min(PI * radius)).abs() < 1e-3, "R={radius} d={distance}");
        }
    }
}
