//! 单位 S³ 的几何，长度即弧度；实际宇宙半径见 [`crate::scene::Scene::radius`]。
//! 点是 R⁴ 中的单位向量；位姿是 SO(4) 矩阵：
//! 前三列为局部坐标轴（右、上、后），第四列为位置。

use glam::{Mat4, Vec3, Vec4, Vec4Swizzles};

/// 从单位位姿的位置 (0,0,0,1) 沿测地线平移 `v`，方向为 v，弧长为 |v|。
/// 左乘在全局坐标系中移动，右乘在局部坐标系中移动。
pub fn translation(v: Vec3) -> Mat4 {
    let u = v.normalize_or_zero();
    let (sin, cos) = v.length().sin_cos();
    let axis = |e: Vec3| (e + (cos - 1.0) * e.dot(u) * u).extend(-sin * e.dot(u));
    Mat4::from_cols(axis(Vec3::X), axis(Vec3::Y), axis(Vec3::Z), (sin * u).extend(cos))
}

/// [`translation`] 的逆：从 (0,0,0,1) 到 `point` 的最短位移，长度范围 [0, π]。
/// 对拓点处方向不唯一，返回其中任意一个。
pub fn displacement(point: Vec4) -> Vec3 {
    let v = point.xyz();
    v.normalize_or(Vec3::Z) * v.length().atan2(point.w)
}

/// 两点间的测地距离，范围 [0, π]。
pub fn distance(a: Vec4, b: Vec4) -> f32 {
    2.0 * (a - b).length().atan2((a + b).length())
}

/// Gram–Schmidt：消除反复相乘积累的浮点误差。
pub fn orthonormalize(m: Mat4) -> Mat4 {
    let w = m.w_axis.normalize();
    let z = m.z_axis.reject_from_normalized(w).normalize();
    let y = (m.y_axis - m.y_axis.dot(w) * w - m.y_axis.dot(z) * z).normalize();
    let x = m.x_axis - m.x_axis.dot(w) * w - m.x_axis.dot(z) * z - m.x_axis.dot(y) * y;
    Mat4::from_cols(x.normalize(), y, z, w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{PI, TAU};

    #[test]
    fn translation_is_a_rotation_of_r4() {
        let m = translation(Vec3::new(0.3, -1.1, 0.7));
        assert!((m.transpose() * m).abs_diff_eq(Mat4::IDENTITY, 1e-5));
        assert!((m.determinant() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn translation_moves_by_its_length() {
        let v = Vec3::new(0.3, -1.1, 0.7);
        assert!((distance(translation(v).w_axis, Vec4::W) - v.length()).abs() < 1e-5);
    }

    #[test]
    fn displacement_inverts_translation() {
        for v in [Vec3::ZERO, Vec3::new(0.3, -1.1, 0.7)] {
            assert!(displacement(translation(v).w_axis).abs_diff_eq(v, 1e-5), "{v}");
        }
        // 对拓点：各方向的半圈都通向它，只要求能到达。
        assert!(translation(displacement(-Vec4::W)).w_axis.abs_diff_eq(-Vec4::W, 1e-5));
    }

    #[test]
    fn going_straight_reaches_the_antipode_then_returns() {
        let dir = Vec3::new(1.0, 2.0, 3.0).normalize();
        assert!(translation(dir * PI).w_axis.abs_diff_eq(-Vec4::W, 1e-5));
        assert!(translation(dir * TAU).abs_diff_eq(Mat4::IDENTITY, 1e-5));
    }

    #[test]
    fn orthonormalize_repairs_drift() {
        let m = translation(Vec3::new(0.3, -1.1, 0.7));
        let drifted = m + Mat4::from_cols_array(&[1e-3; 16]);
        let fixed = orthonormalize(drifted);
        assert!((fixed.transpose() * fixed).abs_diff_eq(Mat4::IDENTITY, 1e-5));
        assert!(fixed.abs_diff_eq(m, 1e-2));
    }
}
