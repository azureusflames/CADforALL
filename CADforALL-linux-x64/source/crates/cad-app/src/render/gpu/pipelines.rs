//! Render pipelines for the offscreen 3D pass (all share the uniform bind group).

use eframe::wgpu;
use super::types::{MeshVertex, QuadVertex};

pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct Pipelines {
    pub sample_count: u32,
    pub background: wgpu::RenderPipeline,
    pub mesh_opaque: wgpu::RenderPipeline,
    pub mesh_blend: wgpu::RenderPipeline,
    pub quad_depth: wgpu::RenderPipeline,
    pub quad_overlay: wgpu::RenderPipeline,
}

const PREMUL: wgpu::BlendState = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;

fn shader(device: &wgpu::Device, label: &str, src: &str) -> wgpu::ShaderModule {
    let full = format!("{}\n{}", include_str!("shaders/common.wgsl"), src);
    device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source: wgpu::ShaderSource::Wgsl(full.into()) })
}

fn depth(write: bool, compare: wgpu::CompareFunction) -> Option<wgpu::DepthStencilState> {
    Some(wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(write),
        depth_compare: Some(compare),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    })
}

struct Spec<'a> {
    label: &'a str,
    module: &'a wgpu::ShaderModule,
    buffers: &'a [Option<wgpu::VertexBufferLayout<'a>>],
    blend: Option<wgpu::BlendState>,
    depth: Option<wgpu::DepthStencilState>,
}

fn build(device: &wgpu::Device, layout: &wgpu::PipelineLayout, samples: u32, s: Spec) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(s.label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: s.module,
            entry_point: Some("vs_main"),
            buffers: s.buffers,
            compilation_options: Default::default(),
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
        depth_stencil: s.depth,
        multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
        fragment: Some(wgpu::FragmentState {
            module: s.module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState { format: COLOR_FORMAT, blend: s.blend, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Pipelines {
    pub fn new(device: &wgpu::Device, uniform_layout: &wgpu::BindGroupLayout, samples: u32) -> Self {
        use wgpu::CompareFunction::{Always, LessEqual};
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cad_viewport_layout"),
            bind_group_layouts: &[Some(uniform_layout)],
            immediate_size: 0,
        });
        let bg = shader(device, "cad_bg", include_str!("shaders/bg.wgsl"));
        let mesh = shader(device, "cad_mesh", include_str!("shaders/mesh.wgsl"));
        let quad = shader(device, "cad_quad", include_str!("shaders/quad.wgsl"));
        let mesh_buf = [Some(MeshVertex::layout())];
        let quad_buf = [Some(QuadVertex::layout())];
        let p = |label, module, buffers, blend, depth| build(device, &layout, samples, Spec { label, module, buffers, blend, depth });
        Self {
            sample_count: samples,
            background: p("cad_bg", &bg, &[], None, depth(false, Always)),
            mesh_opaque: p("cad_mesh_opaque", &mesh, &mesh_buf, None, depth(true, LessEqual)),
            mesh_blend: p("cad_mesh_blend", &mesh, &mesh_buf, Some(PREMUL), depth(false, LessEqual)),
            quad_depth: p("cad_quad_depth", &quad, &quad_buf, Some(PREMUL), depth(false, LessEqual)),
            quad_overlay: p("cad_quad_overlay", &quad, &quad_buf, Some(PREMUL), depth(false, Always)),
        }
    }
}

/// Pipeline that copies the resolved offscreen image into egui's render pass.
pub struct BlitPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub layout: wgpu::BindGroupLayout,
    pub sampler: wgpu::Sampler,
}

impl BlitPipeline {
    pub fn new(device: &wgpu::Device, target: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cad_blit_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cad_blit_layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cad_blit"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/blit.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cad_blit"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(if target.is_srgb() { "fs_linear" } else { "fs_gamma" }),
                targets: &[Some(wgpu::ColorTargetState { format: target, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cad_blit_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { pipeline, layout, sampler }
    }
}
