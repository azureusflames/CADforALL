//! Textured-quad pipeline for image underlays (ADR-031): one texture per picture
//! (cached by content key), drawn depth-tested with the model, or on top of it
//! (but under the sketch lines) for the sketch being edited.

use super::pipelines::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::scene::underlay::UnderlayQuad;
use bytemuck::{Pod, Zeroable};
use eframe::wgpu;
use std::collections::HashMap;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct UnderlayVertex {
    pub pos: [f32; 3],
    pub uv: [f32; 2],
    pub opacity: f32,
}

impl UnderlayVertex {
    pub const ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32];
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Self>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &Self::ATTRS }
    }
}

/// Two triangles of a quad (image rows run top to bottom: v = 0 at the upper edge).
pub fn quad_vertices(q: &UnderlayQuad) -> [UnderlayVertex; 6] {
    let c = q.corners.map(|p| [p.x as f32, p.y as f32, p.z as f32]);
    let uv = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let v = |i: usize| UnderlayVertex { pos: c[i], uv: uv[i], opacity: q.opacity };
    [v(0), v(1), v(2), v(0), v(2), v(3)]
}

fn bind_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cad_underlay_bgl"),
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
    })
}

fn pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, samples: u32, on_top: bool) -> wgpu::RenderPipeline {
    let depth = wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(false),
        depth_compare: Some(if on_top { wgpu::CompareFunction::Always } else { wgpu::CompareFunction::LessEqual }),
        stencil: wgpu::StencilState::default(),
        // pull towards the camera so a picture on a face does not z-fight with it
        bias: if on_top { wgpu::DepthBiasState::default() } else { wgpu::DepthBiasState { constant: -8, slope_scale: -2.0, clamp: 0.0 } },
    };
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(if on_top { "cad_underlay_top" } else { "cad_underlay_depth" }),
        layout: Some(layout),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_main"), buffers: &[Some(UnderlayVertex::layout())], compilation_options: Default::default() },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
        depth_stencil: Some(depth),
        multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: COLOR_FORMAT,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        multiview_mask: None,
        cache: None,
    })
}

struct Texture {
    group: wgpu::BindGroup,
    used: bool,
}

struct Draw {
    key: String,
    first: u32,
    on_top: bool,
}

/// GPU state of the underlays (pipelines, textures, vertices).
pub struct UnderlayGpu {
    samples: u32,
    bgl: wgpu::BindGroupLayout,
    depth: wgpu::RenderPipeline,
    top: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    textures: HashMap<String, Texture>,
    vbuf: super::buffers::DynBuffer,
    draws: Vec<Draw>,
}

impl UnderlayGpu {
    pub fn new(device: &wgpu::Device, uniform_layout: &wgpu::BindGroupLayout, samples: u32) -> Self {
        let bgl = bind_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cad_underlay_layout"),
            bind_group_layouts: &[Some(uniform_layout), Some(&bgl)],
            immediate_size: 0,
        });
        let src = format!("{}\n{}", include_str!("shaders/common.wgsl"), include_str!("shaders/underlay.wgsl"));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cad_underlay"), source: wgpu::ShaderSource::Wgsl(src.into()) });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cad_underlay_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        UnderlayGpu {
            samples,
            depth: pipeline(device, &layout, &module, samples, false),
            top: pipeline(device, &layout, &module, samples, true),
            bgl,
            sampler,
            textures: HashMap::new(),
            vbuf: super::buffers::DynBuffer::new("cad_underlay_vertices"),
            draws: vec![],
        }
    }

    pub fn sample_count(&self) -> u32 {
        self.samples
    }

    fn texture(&self, device: &wgpu::Device, queue: &wgpu::Queue, q: &UnderlayQuad) -> Texture {
        let size = wgpu::Extent3d { width: q.image.width.max(1), height: q.image.height.max(1), depth_or_array_layers: 1 };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cad_underlay_texture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &q.image.pixels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.width), rows_per_image: Some(size.height) },
            size,
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cad_underlay_group"),
            layout: &self.bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) }],
        });
        Texture { group, used: true }
    }

    /// Upload vertices and any new textures; drop textures no longer shown.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, quads: &[UnderlayQuad]) {
        let max = device.limits().max_texture_dimension_2d;
        self.textures.values_mut().for_each(|t| t.used = false);
        let mut verts = Vec::with_capacity(quads.len() * 6);
        self.draws.clear();
        for q in quads.iter().filter(|q| q.image.width <= max && q.image.height <= max && !q.image.pixels.is_empty()) {
            match self.textures.get_mut(&q.key) {
                Some(t) => t.used = true,
                None => {
                    let t = self.texture(device, queue, q);
                    self.textures.insert(q.key.clone(), t);
                }
            }
            self.draws.push(Draw { key: q.key.clone(), first: verts.len() as u32, on_top: q.on_top });
            verts.extend_from_slice(&quad_vertices(q));
        }
        self.textures.retain(|_, t| t.used);
        self.vbuf.upload(device, queue, &verts);
    }

    /// Draw the depth-tested (`on_top == false`) or on-top underlays. Rebinds
    /// group 1 only; the caller re-sets its own pipeline afterwards.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, on_top: bool) {
        let Some(buf) = self.vbuf.buffer() else { return };
        let mut bound = false;
        for d in self.draws.iter().filter(|d| d.on_top == on_top) {
            let Some(t) = self.textures.get(&d.key) else { continue };
            if !bound {
                pass.set_pipeline(if on_top { &self.top } else { &self.depth });
                pass.set_vertex_buffer(0, buf.slice(..));
                bound = true;
            }
            pass.set_bind_group(1, &t.group, &[]);
            pass.draw(d.first..d.first + 6, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cad_core::DVec3;
    use std::sync::Arc;

    #[test]
    fn quad_uvs_put_the_image_top_row_up() {
        let q = UnderlayQuad {
            key: "k".into(),
            image: Arc::new(cad_sketch::underlay::RgbaImage { width: 1, height: 1, pixels: vec![0; 4] }),
            corners: [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y],
            opacity: 0.5,
            on_top: false,
        };
        let v = quad_vertices(&q);
        assert_eq!(v[0].uv, [0.0, 1.0]);
        assert_eq!(v[2].uv, [1.0, 0.0]);
        assert_eq!(v[5].pos, [0.0, 1.0, 0.0]);
        assert_eq!(std::mem::size_of::<UnderlayVertex>(), 24);
    }

    #[test]
    fn shader_parses_and_validates() {
        let src = format!("{}\n{}", include_str!("shaders/common.wgsl"), include_str!("shaders/underlay.wgsl"));
        let module = eframe::wgpu::naga::front::wgsl::parse_str(&src).expect("underlay.wgsl parses");
        eframe::wgpu::naga::valid::Validator::new(eframe::wgpu::naga::valid::ValidationFlags::all(), eframe::wgpu::naga::valid::Capabilities::empty()).validate(&module).expect("valid");
    }
}
