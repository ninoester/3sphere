//! 演示场景：黄土填充的实心地球，以及位于地心对拓点的点光源。

use glam::{Mat4, Quat, Vec3};
use image::{Rgba, RgbaImage};
use s3_engine::{
    app,
    camera::Camera,
    debug_panel::Bookmark,
    mesh::Mesh,
    s3,
    scene::{Material, Object, PointLight, Scene},
};
use std::f32::consts::{FRAC_PI_2, PI};

const EARTH_RADIUS: f32 = 0.3;
const LAMP_RADIUS: f32 = 0.02;
const EYE_HEIGHT: f32 = 0.02;
/// 黄土（线性 RGB）。
const LOESS: Vec3 = Vec3::new(0.50, 0.31, 0.12);

fn main() {
    let earth_texture = image::load_from_memory(include_bytes!("../assets/earth.jpg")).unwrap().to_rgba8();
    let earth = Object {
        mesh: Mesh::uv_sphere(EARTH_RADIUS, 64, 128),
        material: Material { texture: earth_texture, emissive: false, interior: Some(LOESS) },
        pose: Mat4::IDENTITY,
    };

    // 从地心走半圈就是对拓点。小球只用来标出理想点光源的位置。
    let light_pose = s3::translation(Vec3::Z * PI);
    let lamp = Object {
        mesh: Mesh::uv_sphere(LAMP_RADIUS, 16, 32),
        material: Material {
            texture: RgbaImage::from_pixel(1, 1, Rgba([255, 240, 200, 255])),
            emissive: true,
            interior: None,
        },
        pose: light_pose,
    };

    let scene = Scene {
        objects: vec![earth, lamp],
        // 抵消 1/sin²d，使地表辐照度恰为 1。
        light: PointLight { position: light_pose.w_axis, intensity: EARTH_RADIUS.sin().powi(2) },
    };
    let start = s3::translation(Vec3::Z * 1.2);
    let bookmarks = vec![
        Bookmark { name: "Start", pose: start },
        Bookmark { name: "Antipode (light)", pose: light_pose },
        Bookmark { name: "Earth surface", pose: standing_on_earth(10.0, 20.0) },
    ];
    app::run(scene, Camera::new(start), bookmarks);
}

/// 站在地表（纬度、经度，单位为度），头顶朝天，面向正北平视。
fn standing_on_earth(latitude: f32, longitude: f32) -> Mat4 {
    let location = Quat::from_rotation_y(longitude.to_radians()) * Quat::from_rotation_x(-latitude.to_radians());
    let climb = s3::translation(Vec3::Z * (EARTH_RADIUS + EYE_HEIGHT));
    Mat4::from_quat(location) * climb * Mat4::from_rotation_x(FRAC_PI_2)
}
