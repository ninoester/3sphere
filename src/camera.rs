use crate::s3;
use glam::{Mat4, Quat, Vec3, Vec4};

pub struct Camera {
    /// SO(4) 位姿，相机朝向局部 -Z。
    pub pose: Mat4,
    pub fov_y: f32,
    /// 深度分辨的下限：离相机或其对拓点约 `near` 以内的物体不再区分前后。
    pub near: f32,
}

impl Camera {
    pub fn new(pose: Mat4) -> Self {
        Self { pose, fov_y: 60f32.to_radians(), near: 0.01 }
    }

    /// 沿局部方向走测地线。
    pub fn translate(&mut self, v: Vec3) {
        self.pose = s3::orthonormalize(self.pose * s3::translation(v));
    }

    /// 绕局部坐标轴转动。
    pub fn rotate(&mut self, q: Quat) {
        self.pose = s3::orthonormalize(self.pose * Mat4::from_quat(q));
    }

    /// S³ 点 → 裁剪坐标。
    ///
    /// 相机坐标系下 (x, y, z) 就是测地线的出射方向，所以透视除法与平直空间相同；
    /// 深度取 (1 - near·cot d / cosθ) / 2，在 (0, π) 上随测地距离 d 单调递增。
    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        let f = 1.0 / (self.fov_y / 2.0).tan();
        let projection = Mat4::from_cols(
            Vec4::new(f / aspect, 0.0, 0.0, 0.0),
            Vec4::new(0.0, f, 0.0, 0.0),
            Vec4::new(0.0, 0.0, -0.5, -1.0),
            Vec4::new(0.0, 0.0, -0.5 * self.near, 0.0),
        );
        projection * self.pose.transpose()
    }
}
