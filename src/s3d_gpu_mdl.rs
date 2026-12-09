// Weapon models on the GPU (part of s3d_gpu): the one in hand is a separate pass over the frame with its
// own camera and light (like the game's viewmodel, it never clips into walls), grenades in flight are in the world.
use crate::s3d_model::{Model, STRIDE};
use glam::{Mat4, Vec3};
use iced::wgpu;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct Draw {
    pub key: String,
    pub model: Arc<Model>,
    /// model pose in the world (or in weapon camera space)
    pub at: Mat4,
    /// true: weapon in hand (own pass and camera), false: an object in the world
    pub vm: bool,
    /// player model pose (Model::poses), 0 for everything else
    pub pose: usize,
}

#[derive(Clone, Copy)]
pub struct Light {
    pub vp: Mat4,
    pub eye: Vec3,
    pub fog: [f32; 3],
    pub fog_range: (f32, f32),
    pub srgb: bool,
    pub up: Vec3,
    pub hemi: f32,
    pub sun: Vec3,
    pub sun_i: f32,
    pub sky: [f32; 3],
    pub ground: [f32; 3],
    pub sun_c: [f32; 3],
    /// ambient light
    pub env: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct U {
    mvp: [[f32; 4]; 4],
    model: [[f32; 4]; 4],
    cam: [f32; 4],
    fog: [f32; 4],
    prm: [f32; 4],
    up: [f32; 4],
    sun: [f32; 4],
    sky: [f32; 4],
    ground: [f32; 4],
    sun_c: [f32; 4],
}

const SLOT: u64 = 256;
const SLOTS: u64 = 48;

const SHADER: &str = r#"
struct U { mvp: mat4x4<f32>, model: mat4x4<f32>, cam: vec4<f32>, fog: vec4<f32>, prm: vec4<f32>,
           up: vec4<f32>, sun: vec4<f32>, sky: vec4<f32>, ground: vec4<f32>, sun_c: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;
struct VO { @builtin(position) pos: vec4<f32>, @location(0) n: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) w: vec3<f32> };
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>, @location(2) uv: vec2<f32>) -> VO {
    var o: VO;
    o.pos = u.mvp * vec4<f32>(p, 1.0);
    o.n = (u.model * vec4<f32>(n, 0.0)).xyz;
    o.w = (u.model * vec4<f32>(p, 1.0)).xyz;
    o.uv = uv;
    return o;
}
@fragment fn fs(i: VO, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
    var n = normalize(i.n + vec3<f32>(0.0, 0.0, 1e-6));
    if (!ff) { n = -n; }
    let albedo = textureSample(tex, smp, i.uv).rgb;
    let hemi = mix(u.ground.rgb, u.sky.rgb, dot(n, u.up.xyz) * 0.5 + 0.5) * u.up.w;
    let sun = u.sun_c.rgb * u.sun.w * max(dot(n, u.sun.xyz), 0.0);
    // sun highlight: weapons are metallic and look flat without it
    let v = normalize(u.cam.xyz - i.w);
    let h = normalize(v + u.sun.xyz);
    let spec = pow(max(dot(n, h), 0.0), 32.0) * 0.25 * u.sun.w;
    var c = albedo * (hemi + sun) / 3.14159 + albedo * u.prm.w + vec3<f32>(spec);
    let d = distance(i.w, u.cam.xyz);
    let f = clamp((d - u.prm.x) / (u.prm.y - u.prm.x), 0.0, 1.0);
    c = mix(c, u.fog.rgb, f);
    if (u.prm.z < 0.5) { c = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)); }
    return vec4<f32>(c, 1.0);
}
"#;

struct Gpu {
    /// vertices per pose (weapons have one)
    v: Vec<wgpu::Buffer>,
    i: wgpu::Buffer,
    parts: Vec<(u32, u32, usize)>,
    texs: Vec<wgpu::BindGroup>,
}

pub struct Mdl {
    world: wgpu::RenderPipeline,
    vm: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    bind: wgpu::BindGroup,
    tex_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    cache: HashMap<String, Gpu>,
    /// what to draw this frame: (key, buffer slot, whether it's in hand)
    queue: Vec<(String, u32, bool, usize)>,
}

impl Mdl {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("s3d mdl"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("s3d mdl u"), size: SLOT * SLOTS, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("s3d mdl bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<U>() as u64) },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("s3d mdl bg"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &ubuf, offset: 0, size: wgpu::BufferSize::new(std::mem::size_of::<U>() as u64) }),
            }],
        });
        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("s3d mdl tex"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("s3d mdl smp"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("s3d mdl pl"), bind_group_layouts: &[&bgl, &tex_bgl], push_constant_ranges: &[] });
        let attrs = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 24, shader_location: 2 },
        ];
        // in the world it's reversed depth like the map; in hand it's normal depth in its own pass
        let make = |cmp: wgpu::CompareFunction| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("s3d mdl"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout { array_stride: STRIDE, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs }],
                },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: true, depth_compare: cmp, stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview: None,
                cache: None,
            })
        };
        Mdl { world: make(wgpu::CompareFunction::Greater), vm: make(wgpu::CompareFunction::Less), ubuf, bind, tex_bgl, sampler, cache: HashMap::new(), queue: vec![] }
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &Model) -> Gpu {
        use wgpu::util::DeviceExt;
        let v = if m.poses.is_empty() { std::slice::from_ref(&m.verts) } else { &m.poses[..] }
            .iter()
            .map(|p| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("s3d mdl v"), contents: p, usage: wgpu::BufferUsages::VERTEX }))
            .collect();
        let i = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("s3d mdl i"), contents: bytemuck::cast_slice(&m.idx), usage: wgpu::BufferUsages::INDEX });
        let texs = m
            .texs
            .iter()
            .map(|t| {
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("s3d mdl tex"),
                    size: wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 },
                    mip_level_count: t.mips.len() as u32,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let (mut w, mut h) = (t.w, t.h);
                for (lvl, data) in t.mips.iter().enumerate() {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: lvl as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                        data,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: Some(h) },
                        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    );
                    w = (w / 2).max(1);
                    h = (h / 2).max(1);
                }
                let view = tex.create_view(&Default::default());
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("s3d mdl tex bg"),
                    layout: &self.tex_bgl,
                    entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) }],
                })
            })
            .collect();
        Gpu { v, i, parts: m.parts.iter().map(|p| (p.first, p.count, p.tex)).collect(), texs }
    }

    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], world: &Light, vm: &Light) {
        self.queue.clear();
        for (slot, d) in draws.iter().take(SLOTS as usize).enumerate() {
            if !self.cache.contains_key(&d.key) {
                let g = self.upload(device, queue, &d.model);
                self.cache.insert(d.key.clone(), g);
            }
            let l = if d.vm { vm } else { world };
            let v4 = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
            let u = U {
                mvp: (l.vp * d.at).to_cols_array_2d(),
                model: d.at.to_cols_array_2d(),
                cam: [l.eye.x, l.eye.y, l.eye.z, 0.0],
                fog: v4(l.fog, 0.0),
                prm: [l.fog_range.0, l.fog_range.1, if l.srgb { 1.0 } else { 0.0 }, l.env],
                up: [l.up.x, l.up.y, l.up.z, l.hemi],
                sun: [l.sun.x, l.sun.y, l.sun.z, l.sun_i],
                sky: v4(l.sky, 0.0),
                ground: v4(l.ground, 0.0),
                sun_c: v4(l.sun_c, 0.0),
            };
            queue.write_buffer(&self.ubuf, slot as u64 * SLOT, bytemuck::bytes_of(&u));
            self.queue.push((d.key.clone(), slot as u32, d.vm, d.pose));
        }
    }

    pub fn has_vm(&self) -> bool {
        self.queue.iter().any(|q| q.2)
    }

    /// Draws world models (vm = false) or the weapon in hand (vm = true) into an open pass
    pub fn render<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, vm: bool) {
        pass.set_pipeline(if vm { &self.vm } else { &self.world });
        for (key, slot, is_vm, pose) in &self.queue {
            if *is_vm != vm {
                continue;
            }
            let Some(g) = self.cache.get(key) else { continue };
            pass.set_bind_group(0, &self.bind, &[(*slot as u64 * SLOT) as u32]);
            let Some(v) = g.v.get(*pose).or(g.v.first()) else { continue };
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_index_buffer(g.i.slice(..), wgpu::IndexFormat::Uint32);
            for (first, count, tex) in &g.parts {
                if let Some(t) = g.texs.get(*tex) {
                    pass.set_bind_group(1, t, &[]);
                    pass.draw_indexed(*first..first + count, 0, 0..1);
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.cache.clear();
        self.queue.clear();
    }
}
