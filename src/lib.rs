//! S³（单位 3-球面）渲染引擎。依赖方向自上而下：
//! app → controls / debug_panel / gui / renderer → world → scene / camera → mesh / s3

pub mod app;
pub mod camera;
pub mod controls;
pub mod debug_panel;
pub mod gui;
pub mod mesh;
pub mod renderer;
pub mod s3;
pub mod scene;
pub mod world;
