//! 普通 3D 网格。顶点是物体局部切空间 R³ 中的坐标，由着色器经指数映射放入 S³，
//! 因此任何常规模型都可以直接使用（逆时针为正面，y 轴向上）。

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
}

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    /// 经纬球，UV 对应等距圆柱投影贴图（u 向东，v 向南）。
    pub fn uv_sphere(radius: f32, rings: u32, segments: u32) -> Self {
        let mut vertices = Vec::new();
        for ring in 0..=rings {
            for segment in 0..=segments {
                let uv = Vec2::new(segment as f32 / segments as f32, ring as f32 / rings as f32);
                let (sin_lon, cos_lon) = (uv.x * TAU - PI).sin_cos();
                let (sin_polar, cos_polar) = (uv.y * PI).sin_cos();
                let normal = Vec3::new(sin_polar * sin_lon, cos_polar, sin_polar * cos_lon);
                vertices.push(Vertex { position: radius * normal, normal, uv });
            }
        }

        let mut indices = Vec::new();
        for ring in 0..rings {
            for segment in 0..segments {
                let north_west = ring * (segments + 1) + segment;
                let south_west = north_west + segments + 1;
                let (north_east, south_east) = (north_west + 1, south_west + 1);
                indices.extend([north_west, south_west, south_east]);
                indices.extend([north_west, south_east, north_east]);
            }
        }
        Self { vertices, indices }
    }
}
