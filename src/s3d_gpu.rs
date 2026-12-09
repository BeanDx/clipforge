// GPU rendering of the 3D preview (iced shader widget → our own wgpu pass with its own depth buffer).
// The map from map.bin goes to VRAM once; players, smoke, fire and lines (tracers, grenade paths) are
// built on the CPU every frame, that's a few hundred triangles. Lighting: sky/ground (hemisphere 1.6)
// and sun 1.8, Lambert, linear fog 3000–12000 inches.
use clipforge_core::scene3d::MapMesh;
use glam::{Mat4, Vec3};
use iced::Rectangle;
use iced::widget::shader::{self, Viewport};
use iced::wgpu;
use std::sync::Arc;

pub use crate::s3d_gpu_mdl::Draw;
use crate::s3d_gpu_mdl::{Light, Mdl};

/// Background and fog color (0x9fb4c8)
pub const FOG: [u8; 3] = [0x9f, 0xb4, 0xc8];
const STRIDE: u64 = 20;

/// Camera: position, target and vertical field of view (degrees)
#[derive(Debug, Clone, Copy)]
pub struct Cam {
    pub eye: Vec3,
    pub dir: Vec3,
    pub vfov: f32,
}

impl Cam {
    /// View·projection matrix: reversed depth (closer is bigger), no far plane
    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let proj = Mat4::perspective_infinite_reverse_rh(self.vfov.to_radians(), aspect.max(0.01), 2.0);
        proj * Mat4::look_to_rh(self.eye, self.dir.try_normalize().unwrap_or(Vec3::X), Vec3::Z)
    }
}

/// Vertices built on the CPU: lit triangles and lines
#[derive(Debug, Default, Clone)]
pub struct Dyn {
    pub tris: Vec<u8>,
    pub lines: Vec<u8>,
}

impl Dyn {
    /// color is linear RGB 0..1; glow is emission (0 means scene light only)
    fn vert(out: &mut Vec<u8>, p: Vec3, n: Vec3, c: [f32; 3], glow: f32) {
        out.extend_from_slice(bytemuck::cast_slice(&[p.x, p.y, p.z]));
        let q = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8;
        out.extend_from_slice(&[q(n.x), q(n.y), q(n.z), 0]);
        let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        out.extend_from_slice(&[u(c[0]), u(c[1]), u(c[2]), u(glow)]);
    }

    pub fn tri(&mut self, a: (Vec3, Vec3), b: (Vec3, Vec3), c: (Vec3, Vec3), col: [f32; 3], glow: f32) {
        for (p, n) in [a, b, c] {
            Self::vert(&mut self.tris, p, n, col, glow);
        }
    }

    pub fn line(&mut self, a: Vec3, b: Vec3, col: [f32; 3]) {
        Self::vert(&mut self.lines, a, Vec3::Z, col, 1.0);
        Self::vert(&mut self.lines, b, Vec3::Z, col, 1.0);
    }

    /// A strip of segments (grenade trail)
    pub fn strip(&mut self, pts: &[Vec3], col: [f32; 3]) {
        for w in pts.windows(2) {
            self.line(w[0], w[1], col);
        }
    }

    /// Ellipsoid: center, radii per axis, rotation around z (rad)
    pub fn ellipsoid(&mut self, c: Vec3, r: Vec3, col: [f32; 3], glow: f32, seg: usize) {
        let ring = seg.max(6);
        let rows = (seg / 2).max(4);
        let at = |i: usize, j: usize| -> (Vec3, Vec3) {
            let th = std::f32::consts::PI * i as f32 / rows as f32;
            let ph = std::f32::consts::TAU * j as f32 / ring as f32;
            let n = Vec3::new(th.sin() * ph.cos(), th.sin() * ph.sin(), th.cos());
            (c + n * r, (n / r).try_normalize().unwrap_or(n))
        };
        for i in 0..rows {
            for j in 0..ring {
                let (a, b, cc, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                self.tri(a, b, cc, col, glow);
                self.tri(a, cc, d, col, glow);
            }
        }
    }

    /// Vertical capsule: bottom z0, height h (hemispheres included), radius r
    pub fn capsule(&mut self, base: Vec3, r: f32, h: f32, col: [f32; 3], glow: f32) {
        let seg = 14;
        let cyl = (h - 2.0 * r).max(0.0);
        let (z0, z1) = (base.z + r, base.z + r + cyl);
        let ring = |j: usize| {
            let a = std::f32::consts::TAU * j as f32 / seg as f32;
            Vec3::new(a.cos(), a.sin(), 0.0)
        };
        for j in 0..seg {
            let (n0, n1) = (ring(j), ring(j + 1));
            let p = |n: Vec3, z: f32| Vec3::new(base.x, base.y, z) + n * r;
            self.tri((p(n0, z0), n0), (p(n1, z0), n1), (p(n1, z1), n1), col, glow);
            self.tri((p(n0, z0), n0), (p(n1, z1), n1), (p(n0, z1), n0), col, glow);
        }
        // hemispheres are ellipsoid halves
        for (z, up) in [(z1, true), (z0, false)] {
            let rows = 4;
            for i in 0..rows {
                for j in 0..seg {
                    let at = |i: usize, j: usize| -> (Vec3, Vec3) {
                        let th = std::f32::consts::FRAC_PI_2 * i as f32 / rows as f32;
                        let n = ring(j) * th.cos() + Vec3::Z * th.sin() * if up { 1.0 } else { -1.0 };
                        (Vec3::new(base.x, base.y, z) + n * r, n)
                    };
                    let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j));
                    self.tri(a, b, c, col, glow);
                    self.tri(a, c, d, col, glow);
                }
            }
        }
    }

    /// Box: center, half extents along its own axes, rotation around z
    pub fn boxed(&mut self, c: Vec3, half: Vec3, yaw: f32, col: [f32; 3], glow: f32) {
        let (s, co) = yaw.sin_cos();
        let rot = |v: Vec3| Vec3::new(v.x * co - v.y * s, v.x * s + v.y * co, v.z);
        let faces = [(Vec3::X, Vec3::Y, Vec3::Z), (-Vec3::X, -Vec3::Y, Vec3::Z), (Vec3::Y, -Vec3::X, Vec3::Z), (-Vec3::Y, Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X, Vec3::Y), (-Vec3::Z, -Vec3::X, Vec3::Y)];
        for (n, u, v) in faces {
            let pt = |a: f32, b: f32| c + rot((n + u * a + v * b) * half);
            let rn = rot(n);
            let (p0, p1, p2, p3) = (pt(-1.0, -1.0), pt(1.0, -1.0), pt(1.0, 1.0), pt(-1.0, 1.0));
            self.tri((p0, rn), (p1, rn), (p2, rn), col, glow);
            self.tri((p0, rn), (p2, rn), (p3, rn), col, glow);
        }
    }

    /// Flat disc on the ground
    pub fn disc(&mut self, c: Vec3, r: f32, col: [f32; 3], glow: f32) {
        let seg = 28;
        for j in 0..seg {
            let a0 = std::f32::consts::TAU * j as f32 / seg as f32;
            let a1 = std::f32::consts::TAU * (j + 1) as f32 / seg as f32;
            let p = |a: f32| c + Vec3::new(a.cos(), a.sin(), 0.0) * r;
            self.tri((c, Vec3::Z), (p(a0), Vec3::Z), (p(a1), Vec3::Z), col, glow);
        }
    }
}

/// A preview frame: the map (shared), what was built on the CPU, and the camera
#[derive(Debug, Clone)]
pub struct Frame {
    pub map: Option<(String, Arc<MapMesh>)>,
    pub dyns: Arc<Dyn>,
    pub cam: Cam,
    /// models from the game: weapon in hand and grenades in flight
    pub models: Vec<Draw>,
}


#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniforms {
    vp: [[f32; 4]; 4],
    cam: [f32; 4],
    fog: [f32; 4],
    prm: [f32; 4],
}

pub struct Pipeline {
    tri: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    bind: wgpu::BindGroup,
    map_key: String,
    map_v: Option<wgpu::Buffer>,
    map_i: Option<(wgpu::Buffer, u32)>,
    dyn_t: Option<(wgpu::Buffer, u64)>,
    dyn_l: Option<(wgpu::Buffer, u64)>,
    n_t: u32,
    n_l: u32,
    depth: Option<(wgpu::TextureView, (u32, u32))>,
    mdl: Mdl,
    /// whether the preview was drawn this frame; if not, the window is closed and VRAM gets released
    used: bool,
    /// widget area in frame pixels
    rect: (f32, f32, f32, f32),
}

const SHADER: &str = r#"
struct U { vp: mat4x4<f32>, cam: vec4<f32>, fog: vec4<f32>, prm: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct VO {
    @builtin(position) pos: vec4<f32>,
    @location(0) n: vec3<f32>,
    @location(1) c: vec4<f32>,
    @location(2) w: vec3<f32>,
};
@vertex fn vs(@location(0) p: vec3<f32>, @location(1) n: vec4<f32>, @location(2) c: vec4<f32>) -> VO {
    var o: VO;
    o.pos = u.vp * vec4<f32>(p, 1.0);
    o.n = n.xyz;
    o.c = c;
    o.w = p;
    return o;
}
fn finish(c: vec3<f32>, w: vec3<f32>) -> vec4<f32> {
    let d = distance(w, u.cam.xyz);
    let f = clamp((d - u.prm.x) / (u.prm.y - u.prm.x), 0.0, 1.0);
    var o = mix(c, u.fog.rgb, f);
    if (u.prm.z < 0.5) { o = pow(max(o, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)); }
    return vec4<f32>(o, 1.0);
}
@fragment fn fs(i: VO, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
    var n = normalize(i.n + vec3<f32>(0.0, 0.0, 1e-5));
                    // double-sided walls: the back face's normal is flipped toward the camera
    if (!ff) { n = -n; }
    let sky = vec3<f32>(0.737, 0.807, 0.913);
    let ground = vec3<f32>(0.102, 0.069, 0.040);
    let hemi = mix(ground, sky, n.z * 0.5 + 0.5) * 1.6;
    let sun = vec3<f32>(1.0, 0.880, 0.716) * 1.8 * max(dot(n, normalize(vec3<f32>(0.4, 0.25, 1.0))), 0.0);
    let albedo = i.c.rgb;
    let lit = albedo * (hemi + sun) / 3.14159 + albedo * i.c.a;
    return finish(lit, i.w);
}
@fragment fn fs_line(i: VO) -> @location(0) vec4<f32> {
    return finish(i.c.rgb, i.w);
}
"#;

fn lin(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

impl shader::Pipeline for Pipeline {
    fn new(device: &wgpu::Device, _queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("s3d"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("s3d u"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("s3d bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("s3d bg"), layout: &bgl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() }] });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("s3d pl"), bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
        let attrs = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Snorm8x4, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Unorm8x4, offset: 16, shader_location: 2 },
        ];
        let make = |topology: wgpu::PrimitiveTopology, fs: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("s3d"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[wgpu::VertexBufferLayout { array_stride: STRIDE, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs }],
                },
                primitive: wgpu::PrimitiveState { topology, cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Greater,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview: None,
                cache: None,
            })
        };
        let srgb = format.is_srgb();
        let p = Pipeline {
            tri: make(wgpu::PrimitiveTopology::TriangleList, "fs"),
            line: make(wgpu::PrimitiveTopology::LineList, "fs_line"),
            ubuf,
            bind,
            map_key: String::new(),
            map_v: None,
            map_i: None,
            dyn_t: None,
            dyn_l: None,
            n_t: 0,
            n_l: 0,
            depth: None,
            mdl: Mdl::new(device, format),
            used: false,
            rect: (0.0, 0.0, 1.0, 1.0),
        };
        SRGB.store(srgb, std::sync::atomic::Ordering::Relaxed);
        p
    }

    fn trim(&mut self) {
        if !self.used && !self.map_key.is_empty() {
            self.map_v = None;
            self.map_i = None;
            self.map_key.clear();
            self.dyn_t = None;
            self.dyn_l = None;
            self.depth = None;
            self.mdl.clear();
        }
        self.used = false;
    }
}

static SRGB: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// A data buffer that grows when it runs out of room
fn upload(slot: &mut Option<(wgpu::Buffer, u64)>, device: &wgpu::Device, queue: &wgpu::Queue, data: &[u8], usage: wgpu::BufferUsages) {
    if data.is_empty() {
        return;
    }
    let need = data.len() as u64;
    if slot.as_ref().is_none_or(|(_, cap)| *cap < need) {
        let cap = need.next_power_of_two().max(4096);
        *slot = Some((device.create_buffer(&wgpu::BufferDescriptor { label: Some("s3d dyn"), size: cap, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }), cap));
    }
    if let Some((b, _)) = slot {
        queue.write_buffer(b, 0, data);
    }
}

impl shader::Primitive for Frame {
    type Pipeline = Pipeline;

    fn prepare(&self, p: &mut Pipeline, device: &wgpu::Device, queue: &wgpu::Queue, bounds: &Rectangle, viewport: &Viewport) {
        p.used = true;
        // the map is uploaded once per open
        match &self.map {
            Some((key, mesh)) if *key != p.map_key => {
                use wgpu::util::DeviceExt;
                p.map_v = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("s3d map v"), contents: &mesh.verts, usage: wgpu::BufferUsages::VERTEX }));
                let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("s3d map i"), contents: bytemuck::cast_slice(&mesh.idx), usage: wgpu::BufferUsages::INDEX });
                p.map_i = Some((ib, mesh.idx.len() as u32));
                p.map_key = key.clone();
            }
            None if !p.map_key.is_empty() => {
            // window closed: release the map's VRAM
                p.map_v = None;
                p.map_i = None;
                p.map_key.clear();
            }
            _ => {}
        }
        upload(&mut p.dyn_t, device, queue, &self.dyns.tris, wgpu::BufferUsages::VERTEX);
        upload(&mut p.dyn_l, device, queue, &self.dyns.lines, wgpu::BufferUsages::VERTEX);
        p.n_t = (self.dyns.tris.len() as u64 / STRIDE) as u32;
        p.n_l = (self.dyns.lines.len() as u64 / STRIDE) as u32;

        let s = viewport.scale_factor() as f32;
        p.rect = (bounds.x * s, bounds.y * s, (bounds.width * s).max(1.0), (bounds.height * s).max(1.0));
        let size = viewport.physical_size();
        if p.depth.as_ref().is_none_or(|(_, sz)| *sz != (size.width, size.height)) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("s3d depth"),
                size: wgpu::Extent3d { width: size.width.max(1), height: size.height.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            p.depth = Some((tex.create_view(&Default::default()), (size.width, size.height)));
        }
        let vp = self.cam.view_proj(bounds.width / bounds.height.max(1.0));
        let fog = [lin(FOG[0]), lin(FOG[1]), lin(FOG[2]), 0.0];
        let srgb = if SRGB.load(std::sync::atomic::Ordering::Relaxed) { 1.0 } else { 0.0 };
        let u = Uniforms { vp: vp.to_cols_array_2d(), cam: [self.cam.eye.x, self.cam.eye.y, self.cam.eye.z, 0.0], fog, prm: [3000.0, 12000.0, srgb, 0.0] };
        queue.write_buffer(&p.ubuf, 0, bytemuck::bytes_of(&u));

        let aspect = bounds.width / bounds.height.max(1.0);
        let world = Light {
            vp,
            eye: self.cam.eye,
            fog: [fog[0], fog[1], fog[2]],
            fog_range: (3000.0, 12000.0),
            srgb: srgb > 0.5,
            up: Vec3::Z,
            hemi: 1.6,
            sun: Vec3::new(0.4, 0.25, 1.0).normalize(),
            sun_i: 1.8,
            sky: [0.737, 0.807, 0.913],
            ground: [0.102, 0.069, 0.040],
            sun_c: [1.0, 0.880, 0.716],
            env: 0.0,
        };
        // weapon camera: fov 68 (horizontal at 4:3), looks down -z, y up, units are meters
        let vm_fov = 2.0 * ((68f32.to_radians() / 2.0).tan() * 0.75).atan();
        let vm = Light {
            vp: Mat4::perspective_rh(vm_fov, aspect.max(0.01), 0.01, 10.0),
            eye: Vec3::ZERO,
            fog: [0.0; 3],
            fog_range: (1.0e6, 2.0e6),
            srgb: srgb > 0.5,
            up: Vec3::Y,
            hemi: 1.2,
            sun: Vec3::new(-0.5, 1.0, 0.6).normalize(),
            sun_i: 1.6,
            sky: [1.0, 1.0, 1.0],
            ground: [0.058, 0.058, 0.051],
            sun_c: [1.0, 1.0, 1.0],
            env: 0.55,
        };
        p.mdl.prepare(device, queue, &self.models, &world, &vm);
    }

    fn render(&self, p: &Pipeline, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, clip: &Rectangle<u32>) {
        let Some((depth, _)) = &p.depth else { return };
        if clip.width == 0 || clip.height == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("s3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
        let (x, y, w, h) = p.rect;
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.set_bind_group(0, &p.bind, &[]);
        pass.set_pipeline(&p.tri);
        if let (Some(v), Some((i, n))) = (&p.map_v, &p.map_i) {
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_index_buffer(i.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*n, 0, 0..1);
        }
        if let (Some((b, _)), n) = (&p.dyn_t, p.n_t) {
            if n > 0 {
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..n, 0..1);
            }
        }
        if let (Some((b, _)), n) = (&p.dyn_l, p.n_l) {
            if n > 0 {
                pass.set_pipeline(&p.line);
                pass.set_vertex_buffer(0, b.slice(..));
                pass.draw(0..n, 0..1);
            }
        }
        p.mdl.render(&mut pass, false);
        drop(pass);
            // the weapon in hand goes over everything, with its own depth
        if p.mdl.has_vm() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("s3d vm"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_scissor_rect(clip.x, clip.y, clip.width, clip.height);
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            p.mdl.render(&mut pass, true);
        }
    }
}
