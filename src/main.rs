//! 演示场景：地球，以及位于地心对拓点的点光源。

use glam::{Mat4, Vec3};
use image::{Rgba, RgbaImage};
use s3_engine::{
    app,
    camera::Camera,
    mesh::Mesh,
    s3,
    scene::{Material, Object, PointLight, Scene},
};
use std::f32::consts::PI;

const EARTH_RADIUS: f32 = 0.3;
const LAMP_RADIUS: f32 = 0.02;

fn main() {
    let earth_texture = image::load_from_memory(include_bytes!("../assets/earth.jpg")).unwrap().to_rgba8();
    let earth = Object {
        mesh: Mesh::uv_sphere(EARTH_RADIUS, 64, 128),
        material: Material { texture: earth_texture, emissive: false },
        pose: Mat4::IDENTITY,
    };

    // 从地心走半圈就是对拓点。小球只用来标出理想点光源的位置。
    let light_pose = s3::translation(Vec3::Z * PI);
    let lamp = Object {
        mesh: Mesh::uv_sphere(LAMP_RADIUS, 16, 32),
        material: Material { texture: RgbaImage::from_pixel(1, 1, Rgba([255, 240, 200, 255])), emissive: true },
        pose: light_pose,
    };

    let scene = Scene {
        objects: vec![earth, lamp],
        // 抵消 1/sin²d，使地表辐照度恰为 1。
        light: PointLight { position: light_pose.w_axis, intensity: EARTH_RADIUS.sin().powi(2) },
    };
    app::run(scene, Camera::new(s3::translation(Vec3::Z * 1.2)));
}
