# 3sphere

S³（三维超球面）空间的最小 3D 引擎：Rust + wgpu + winit + glam。

演示场景是一个地球和绕它匀速转动的月球，理想点光源可以静止在地心的对拓点，
也可以像月球一样绕地球转动。

```bash
cargo run --release
```

| 操作 | 作用 |
|---|---|
| W A S D | 沿测地线移动 |
| 点击窗口后移动鼠标 | 转向（Esc 释放鼠标） |
| Q / E | 滚转 |
| 调试面板 | 显示帧率和相机位置，拖动 R 调整超球面（宇宙）半径，调整月球的距离和转速，切换光源模式（静止在对拓点 / 绕地球转动，后者可调距离和转速），点按钮传送（鼠标被捕获时先按 Esc） |

## 结构

| 文件 | 职责 |
|---|---|
| `src/s3.rs` | S³ 几何：平移、距离、正交化 |
| `src/mesh.rs` | 普通 3D 网格 |
| `src/scene.rs` | 场景数据：物体、材质、光源 |
| `src/camera.rs` | 相机位姿与投影 |
| `src/controls.rs` | 键盘鼠标 → 相机运动 |
| `src/renderer.rs`、`src/shader.wgsl` | 把场景画到纹理，不依赖窗口 |
| `src/gui.rs` | egui 接线，不含具体界面 |
| `src/debug_panel.rs` | 调试面板的通用内容 |
| `src/world.rs` | 具体场景要实现的接口：提供场景、逐帧更新和自己的调试控件 |
| `src/app.rs` | 窗口与主循环 |
| `src/main.rs` | 演示场景 |

## 约定

- 位姿和点位于单位 S³ 上。`Scene::radius` 是宇宙的实际半径 R，物体尺寸、移动速度和 `near`
  使用与它相同的长度单位，渲染时除以 R 换成弧度。演示场景以地球半径为 1。
- 位姿是 SO(4) 矩阵，用 `s3::translation(v / R) * Mat4::from_quat(q)` 构造。
- 模型顶点是普通 3D 坐标，着色器用指数映射把它放进 S³。逆时针为正面，y 轴向上，
  缩放后顶点到模型原点的距离须小于 πR。
- `Material::interior` 给封闭网格填充实心内部；为 `None` 时是空壳。
- 每个物体画两次：沿短弧看到的像，以及绕过对拓点看到的像。

加入自定义模型：把顶点和索引填进 `Mesh`，在 `EarthDemo::new` 的 `objects` 里加一个 `Object`。

目前没有阴影、碰撞和 mipmap。光照只计算沿短弧到达的光，不计绕过光源对拓点到达的光。

演示场景的控件（宇宙半径、月球轨道、光源模式、传送点）在 `main.rs` 的 `EarthDemo::debug_ui` 里。

## 测试

```bash
cargo test
```

`tests/render.rs` 离屏渲染并与解析解比较，需要 GPU 或软件 Vulkan（如 lavapipe）。

地球贴图为 Blue Marble（NASA），取自 [three-globe](https://github.com/vasturiano/three-globe) 并缩小到 2048×1024。
月球贴图为 [CGI Moon Kit](https://svs.gsfc.nasa.gov/4720)（NASA's Scientific Visualization Studio）。
