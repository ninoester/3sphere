//! 场景描述：纯数据，不涉及 GPU。

use crate::mesh::Mesh;
use glam::{Mat4, Vec3, Vec4};
use image::RgbaImage;

pub struct Material {
    pub texture: RgbaImage,
    /// true 表示自发光：直接显示贴图颜色，不参与光照。
    pub emissive: bool,
    /// 实心物体的填充色（线性 RGB）；None 表示空壳，从内部看是透明的。网格须封闭。
    pub interior: Option<Vec3>,
}

pub struct Object {
    pub mesh: Mesh,
    pub material: Material,
    /// SO(4) 位姿，见 [`crate::s3`]。
    pub pose: Mat4,
    /// 模型坐标 → 长度单位的缩放倍数，运行中可以改动。
    pub scale: f32,
}

/// 理想点光源。距离 d 处的辐照度为 intensity / (R sin(d/R))²，R 为宇宙半径。
pub struct PointLight {
    pub position: Vec4,
    pub intensity: f32,
}

pub struct Scene {
    /// 超球面半径 R，与物体尺寸使用同一长度单位。运行中可以改动。
    pub radius: f32,
    pub objects: Vec<Object>,
    pub light: PointLight,
}
