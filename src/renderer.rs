//! 把 Scene 画到任意 TextureView，不关心窗口。

use crate::{
    camera::Camera,
    mesh::Vertex,
    scene::{Object, Scene},
};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec4};
use wgpu::util::{BufferInitDescriptor, DeviceExt, TextureDataOrder};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_projection: Mat4,
    camera_position: Vec4,
    light_position: Vec4,
    light_intensity: f32,
    near: f32,
    _padding: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ObjectUniform {
    pose: Mat4,
    /// w 为 1 表示实心，0 表示空壳。
    interior: Vec4,
    scale: f32,
    emissive: u32,
    _padding: [u32; 2],
}

impl ObjectUniform {
    fn new(object: &Object, radius: f32) -> Self {
        Self {
            pose: object.pose,
            interior: object.material.interior.map_or(Vec4::ZERO, |color| color.extend(1.0)),
            scale: object.scale / radius,
            emissive: object.material.emissive as u32,
            _padding: [0; 2],
        }
    }
}

struct GpuObject {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    frame_uniform: wgpu::Buffer,
    frame_bind_group: wgpu::BindGroup,
    objects: Vec<GpuObject>,
}

impl Renderer {
    /// 创建 device 时必须启用的特性。
    pub const FEATURES: wgpu::Features = wgpu::Features::DEPTH_CLIP_CONTROL;

    /// 上传场景的网格和贴图。之后可以改动宇宙半径、位姿、缩放和光源，但物体列表须保持不变。
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat, scene: &Scene) -> Self {
        let pipeline = create_pipeline(&device, format);
        let frame_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_uniform.as_entire_binding() }],
        });
        let layout = pipeline.get_bind_group_layout(1);
        let objects = scene.objects.iter().map(|object| upload(&device, &queue, &layout, object, scene.radius)).collect();
        Self { device, queue, pipeline, frame_uniform, frame_bind_group, objects }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn render(&self, scene: &Scene, camera: &Camera, target: &wgpu::Texture) {
        assert_eq!(scene.objects.len(), self.objects.len(), "物体列表与上传时不一致");
        let (width, height) = (target.width() as f32, target.height() as f32);

        let frame = FrameUniform {
            view_projection: camera.view_projection(width / height, scene.radius),
            camera_position: camera.pose.w_axis,
            light_position: scene.light.position,
            light_intensity: scene.light.intensity / scene.radius.powi(2),
            near: camera.near / scene.radius,
            _padding: [0.0; 2],
        };
        self.queue.write_buffer(&self.frame_uniform, 0, bytemuck::bytes_of(&frame));
        for (object, gpu) in scene.objects.iter().zip(&self.objects) {
            self.queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&ObjectUniform::new(object, scene.radius)));
        }

        let depth = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: target.size(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let (color_view, depth_view) = (target.create_view(&Default::default()), depth.create_view(&Default::default()));

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.frame_bind_group, &[]);
            // 短弧的像占深度前半段，长弧的像占后半段：前者总是更近。
            for (image, depth_range) in [(0, 0.0..0.5), (1, 0.5..1.0)] {
                pass.set_viewport(0.0, 0.0, width, height, depth_range.start, depth_range.end);
                for object in &self.objects {
                    pass.set_bind_group(1, &object.bind_group, &[]);
                    pass.set_vertex_buffer(0, object.vertices.slice(..));
                    pass.set_index_buffer(object.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..object.index_count, 0, image..image + 1);
                }
            }
        }
        self.queue.submit([encoder.finish()]);
    }
}

fn create_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("s3"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
            })],
        },
        // 不剔除背面：着色器用它画实心物体的内部。取 -p 会同时翻转屏幕绕向和
        // 朝向相机的一侧，所以两个像的正反面判断一致。
        //
        // 不按深度裁剪，只钳制：对拓点附近的物体虽然深度趋于极限，却是可见的，
        // 而且会铺满视野。
        primitive: wgpu::PrimitiveState { unclipped_depth: true, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn upload(device: &wgpu::Device, queue: &wgpu::Queue, layout: &wgpu::BindGroupLayout, object: &Object, radius: f32) -> GpuObject {
    let buffer = |label, contents: &[u8], usage| {
        device.create_buffer_init(&BufferInitDescriptor { label: Some(label), contents, usage })
    };
    let uniform = buffer(
        "object",
        bytemuck::bytes_of(&ObjectUniform::new(object, radius)),
        wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    );
    let image = &object.material.texture;
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("color"),
            size: wgpu::Extent3d { width: image.width(), height: image.height(), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        TextureDataOrder::LayerMajor,
        image,
    );
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("object"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
            },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
        ],
    });
    GpuObject {
        vertices: buffer("vertices", bytemuck::cast_slice(&object.mesh.vertices), wgpu::BufferUsages::VERTEX),
        indices: buffer("indices", bytemuck::cast_slice(&object.mesh.indices), wgpu::BufferUsages::INDEX),
        index_count: object.mesh.indices.len() as u32,
        uniform,
        bind_group,
    }
}
