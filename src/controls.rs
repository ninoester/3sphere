//! 键盘鼠标 → 相机运动。S³ 没有全局的“上”，所以是六自由度飞行。

use crate::camera::Camera;
use glam::{Quat, Vec2, Vec3};
use std::collections::HashSet;
use winit::keyboard::KeyCode;

const MOVE_SPEED: f32 = 1.5; // 长度单位/秒
const ROLL_SPEED: f32 = 1.0; // 弧度/秒
const LOOK_SPEED: f32 = 0.002; // 弧度/像素

#[derive(Default)]
pub struct Controls {
    held: HashSet<KeyCode>,
    look: Vec2,
}

impl Controls {
    pub fn key(&mut self, key: KeyCode, pressed: bool) {
        if pressed {
            self.held.insert(key);
        } else {
            self.held.remove(&key);
        }
    }

    pub fn mouse_moved(&mut self, delta: Vec2) {
        self.look += delta;
    }

    /// 失去焦点时收不到松键事件，需要主动清空。
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// `radius` 为宇宙半径，用来把移动距离换算成弧度。
    pub fn update(&mut self, camera: &mut Camera, radius: f32, dt: f32) {
        let look = -LOOK_SPEED * std::mem::take(&mut self.look);
        let roll = ROLL_SPEED * dt * self.axis(KeyCode::KeyE, KeyCode::KeyQ);
        camera.rotate(Quat::from_rotation_y(look.x) * Quat::from_rotation_x(look.y) * Quat::from_rotation_z(roll));

        let direction = Vec3::new(
            self.axis(KeyCode::KeyA, KeyCode::KeyD),
            0.0,
            self.axis(KeyCode::KeyW, KeyCode::KeyS),
        );
        camera.translate(direction.normalize_or_zero() * MOVE_SPEED * dt / radius);
    }

    fn axis(&self, negative: KeyCode, positive: KeyCode) -> f32 {
        self.held.contains(&positive) as i32 as f32 - self.held.contains(&negative) as i32 as f32
    }
}
