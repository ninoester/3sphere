//! 无窗口渲染，对照 S³ 几何的解析结果。需要可用的 GPU 或软件 Vulkan。

use glam::{Mat4, Quat, Vec3};
use image::{Rgba, RgbaImage};
use s3_engine::{
    camera::Camera,
    mesh::Mesh,
    renderer::Renderer,
    s3,
    scene::{Material, Object, PointLight, Scene},
};
use std::f32::consts::{FRAC_PI_2, PI};

const SIZE: u32 = 256; // 每行 1024 字节，满足 256 字节对齐
const RADIUS: f32 = 0.3;
const WHITE: Rgba<u8> = Rgba([255; 4]);
const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const BLACK: Rgba<u8> = Rgba([0, 0, 0, 255]);

fn sphere(radius: f32, texture: RgbaImage, emissive: bool, pose: Mat4) -> Object {
    Object { mesh: Mesh::uv_sphere(radius, 64, 128), material: Material { texture, emissive, interior: None }, pose, scale: 1.0 }
}

fn solid(color: Rgba<u8>) -> RgbaImage {
    RgbaImage::from_pixel(1, 1, color)
}

/// 宇宙半径为 1，光源在地心对拓点，地表辐照度为 1。
fn scene(objects: Vec<Object>) -> Scene {
    let light = PointLight { position: s3::translation(Vec3::Z * PI).w_axis, intensity: RADIUS.sin().powi(2) };
    Scene { radius: 1.0, objects, light }
}

/// 填充为纯红，便于与白色地表区分。
fn white_earth() -> Object {
    let mut earth = sphere(RADIUS, solid(WHITE), false, Mat4::IDENTITY);
    earth.material.interior = Some(Vec3::X);
    earth
}

/// 离地心 `distance`、正对地球的相机，视场角 90°。
fn camera_at(distance: f32) -> Camera {
    Camera { fov_y: FRAC_PI_2, near: 0.01, ..Camera::new(s3::translation(Vec3::Z * distance)) }
}

fn render(scene: &Scene, camera: &Camera) -> RgbaImage {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: Renderer::FEATURES,
        ..Default::default()
    }))
    .unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let renderer = Renderer::new(device, queue, format, scene);
    renderer.render(scene, camera, &target);

    let (device, queue) = (renderer.device(), renderer.queue());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (SIZE * SIZE * 4) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE * 4), rows_per_image: None },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    RgbaImage::from_raw(SIZE, SIZE, buffer.slice(..).get_mapped_range().unwrap().to_vec()).unwrap()
}

/// 画面应为居中的均匀白色圆盘，角半径满足 sin α = sin R / sin d。
fn assert_uniform_disk(image: &RgbaImage, radius: f32, distance: f32) {
    let half = SIZE as f32 / 2.0;
    let expected = (radius.sin() / distance.sin()).asin().tan() * half;
    for (x, y, pixel) in image.enumerate_pixels() {
        let r = (x as f32 + 0.5 - half).hypot(y as f32 + 0.5 - half);
        if r < expected - 1.5 {
            assert!(pixel.0[..3].iter().all(|&c| c >= 254), "({x},{y}) 应被均匀照亮，实际 {pixel:?}");
        } else if r > expected + 1.5 {
            assert_eq!(*pixel, BLACK, "({x},{y}) 应为背景");
        }
    }
}

#[test]
fn earth_is_a_uniform_disk_that_shrinks_then_grows() {
    for distance in [0.6, 1.2, FRAC_PI_2, 2.2, 2.7] {
        assert_uniform_disk(&render(&scene(vec![white_earth()]), &camera_at(distance)), RADIUS, distance);
    }
}

/// 物体尺寸不变时，宇宙半径变为 R 倍，物体的角尺寸变为 1/R。
#[test]
fn universe_radius_shrinks_angular_sizes() {
    for universe in [0.5, 2.0, 4.0] {
        let mut scene = scene(vec![white_earth()]);
        scene.radius = universe;
        scene.light.intensity = (universe * (RADIUS / universe).sin()).powi(2);
        assert_uniform_disk(&render(&scene, &camera_at(1.2)), RADIUS / universe, 1.2);
    }
}

/// 缩放即改变物体半径；R > π/2 时地球比半个宇宙还大。
#[test]
fn scale_changes_the_radius() {
    for (radius, distance) in [(0.1, 1.2), (0.6, 1.5), (1.0, FRAC_PI_2)] {
        let mut scene = scene(vec![white_earth()]);
        scene.objects[0].scale = radius / RADIUS;
        scene.light.intensity = radius.sin().powi(2);
        assert_uniform_disk(&render(&scene, &camera_at(distance)), radius, distance);
    }
    let mut scene = scene(vec![white_earth()]);
    scene.objects[0].scale = 2.5 / RADIUS;
    scene.light.intensity = 2.5f32.sin().powi(2);
    assert!(render(&scene, &camera_at(2.8)).pixels().all(|pixel| pixel.0[..3].iter().all(|&c| c >= 250)));
}

#[test]
fn looking_away_shows_a_second_image_of_the_same_size() {
    for distance in [0.6, 1.2, 2.2] {
        let mut camera = camera_at(distance);
        camera.rotate(Quat::from_rotation_y(PI));
        assert_uniform_disk(&render(&scene(vec![white_earth()]), &camera), RADIUS, distance);
    }
}

#[test]
fn earth_fills_the_whole_sky_at_the_light() {
    let faces = [
        Quat::IDENTITY,
        Quat::from_rotation_y(FRAC_PI_2),
        Quat::from_rotation_y(PI),
        Quat::from_rotation_y(-FRAC_PI_2),
        Quat::from_rotation_x(FRAC_PI_2),
        Quat::from_rotation_x(-FRAC_PI_2),
    ];
    for face in faces {
        let mut camera = camera_at(PI);
        camera.rotate(face);
        let image = render(&scene(vec![white_earth()]), &camera);
        assert!(image.pixels().all(|pixel| pixel.0[0] >= 254));
    }
}

/// 地表经过相机的对拓点时，背对地球应看到地表铺满视野，不能被裁掉。
#[test]
fn surface_at_the_camera_antipode_is_not_clipped() {
    for offset in [-0.008, -0.002, 0.002, 0.008] {
        let mut camera = camera_at(PI - RADIUS + offset);
        camera.rotate(Quat::from_rotation_y(PI));
        let image = render(&scene(vec![white_earth()]), &camera);
        assert!(image.pixels().all(|pixel| pixel.0[..3].iter().all(|&c| c >= 250)), "offset={offset}");
    }
}

#[test]
fn solid_earth_blocks_every_view_from_inside() {
    let red_only = |pixel: &Rgba<u8>| pixel.0[0] > 100 && pixel.0[1] == 0 && pixel.0[2] == 0;
    for distance in [0.0, 0.15, 0.28] {
        for turn in [0.0, FRAC_PI_2, PI] {
            let mut camera = camera_at(distance);
            camera.rotate(Quat::from_rotation_y(turn));
            assert!(render(&scene(vec![white_earth()]), &camera).pixels().all(red_only), "d={distance} turn={turn}");
        }
    }
}

/// 贴图红色分量向东递增；北半球为绿。无论远近，北朝上时东都应在右侧。
#[test]
fn map_is_not_mirrored_near_or_at_the_light() {
    let texture = RgbaImage::from_fn(256, 128, |x, y| Rgba([x as u8, if y < 64 { 255 } else { 0 }, 0, 255]));
    let earth = scene(vec![sphere(RADIUS, texture, true, Mat4::IDENTITY)]);
    for (distance, offset) in [(1.2, 20), (PI, 60)] {
        let image = render(&earth, &camera_at(distance));
        let half = SIZE / 2;
        let red = |x: u32| image.get_pixel(x, half).0[0];
        // 对拓点处画面中心的经度与正面相差 180°，会跨过贴图接缝，故只比较接缝同侧。
        assert!(red(half + offset) > red(half + offset / 2), "d={distance} 东西镜像");
        assert!(image.get_pixel(half, half - offset).0[1] > image.get_pixel(half, half + offset).0[1], "d={distance} 南北颠倒");
    }
}

#[test]
fn nearer_objects_occlude_in_both_images() {
    let red_ball = |z: f32| sphere(0.05, solid(RED), true, s3::translation(Vec3::Z * z));
    let center = |z: f32, turn: f32| {
        let mut camera = camera_at(1.2);
        camera.rotate(Quat::from_rotation_y(turn));
        *render(&scene(vec![red_ball(z), white_earth()]), &camera).get_pixel(SIZE / 2, SIZE / 2)
    };
    assert_eq!(center(0.6, 0.0), RED, "球在相机与地球之间");
    assert_ne!(center(-0.6, 0.0), RED, "球在地球背后");
    assert_eq!(center(PI, PI), RED, "回头看：光源处的球挡在地球第二个像之前");
    assert_eq!(center(-0.6, PI), RED, "回头看：长弧上先遇到球，再遇到地球");
    assert_ne!(center(0.6, PI), RED, "回头看：长弧上先遇到地球");
}
