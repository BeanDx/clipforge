// Weapon model from the game for the 3D preview: the glb Source 2 Viewer exported (scene3d::weapon_file).
// We take the geometry and the color texture and bake ORM texture shading (the AO channel) into the color.
// Normal maps and metalness aren't used, the preview doesn't need them. Units are meters, y up, barrel along +z.
use glam::{Mat4, Vec3};
use std::path::Path;

/// Vertex: position f32×3, normal f32×3, uv f32×2
pub const STRIDE: u64 = 32;

pub struct Tex {
    pub w: u32,
    pub h: u32,
    /// RGBA8 (sRGB), mip levels from full size down to 1×1
    pub mips: Vec<Vec<u8>>,
}

pub struct Part {
    pub first: u32,
    pub count: u32,
    pub tex: usize,
}

pub struct Model {
    pub verts: Vec<u8>,
    /// player models: the same vertices posed from game animations (see load_agent); empty for weapons
    pub poses: Vec<Vec<u8>>,
    /// player models: where to put the weapon in each pose (right hand, barrel toward the left)
    pub sockets: Vec<Mat4>,
    pub idx: Vec<u32>,
    pub parts: Vec<Part>,
    pub texs: Vec<Tex>,
    pub min: Vec3,
    pub max: Vec3,
}

impl std::fmt::Debug for Model {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Model({} verts, {} parts)", self.verts.len() / STRIDE as usize, self.parts.len())
    }
}

fn mips(w: u32, h: u32, rgba: Vec<u8>) -> Vec<Vec<u8>> {
    let mut out = vec![rgba];
    let (mut w, mut h) = (w as usize, h as usize);
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let src = out.last().expect("at least one level");
        let mut dst = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut s = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let sx = (x * 2 + dx).min(w - 1);
                        let sy = (y * 2 + dy).min(h - 1);
                        s += src[(sy * w + sx) * 4 + c] as u32;
                    }
                    dst[(y * nw + x) * 4 + c] = (s / 4) as u8;
                }
            }
        }
        out.push(dst);
        (w, h) = (nw, nh);
    }
    out
}

/// Part texture: color × AO; a solid color if it couldn't be read
fn texture(dir: &Path, doc_img: Option<String>, orm: Option<String>, factor: [f32; 4]) -> Tex {
    let solid = || {
        let u = |v: f32| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
        Tex { w: 1, h: 1, mips: vec![vec![u(factor[0]), u(factor[1]), u(factor[2]), 255]] }
    };
    let Some(img) = doc_img.and_then(|u| image::open(dir.join(urlencode_off(&u))).ok()) else { return solid() };
    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    if let Some(ao) = orm.and_then(|u| image::open(dir.join(urlencode_off(&u))).ok()) {
        let ao = image::imageops::resize(&ao.to_rgba8(), w, h, image::imageops::FilterType::Triangle);
        for (p, a) in rgba.pixels_mut().zip(ao.pixels()) {
        // AO is softer than in game: the preview has no other shading, and full strength is too dark.
        // Metal (the blue ORM channel) gets almost no diffuse light and is darker without reflections
            let k = (0.35 + 0.65 * a[0] as f32 / 255.0) * (1.0 - 0.55 * a[2] as f32 / 255.0);
            for c in 0..3 {
                p[c] = (p[c] as f32 * k) as u8;
            }
        }
    }
    for p in rgba.pixels_mut() {
        // alpha in CS2 color textures is a mask, not transparency
        p[3] = 255;
    }
    Tex { w, h, mips: mips(w, h, rgba.into_raw()) }
}

fn urlencode_off(u: &str) -> String {
    u.replace("%20", " ")
}

pub fn load(path: &Path) -> Result<Model, String> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let g = gltf::Gltf::open(path).map_err(|e| e.to_string())?;
    let bufs = gltf::import_buffers(&g.document, Some(dir), g.blob.clone()).map_err(|e| e.to_string())?;
    let doc = &g.document;
    let uri = |i: Option<gltf::texture::Info>| -> Option<String> {
        match i?.texture().source().source() {
            gltf::image::Source::Uri { uri, .. } => Some(uri.to_string()),
            _ => None,
        }
    };
    let names: Vec<String> = doc.nodes().map(|n| n.name().unwrap_or("").to_string()).collect();
    let has_legacy = names.iter().any(|n| n.contains("body_legacy"));

    let mut m = Model { verts: vec![], poses: vec![], sockets: vec![], idx: vec![], parts: vec![], texs: vec![], min: Vec3::splat(f32::MAX), max: Vec3::splat(f32::MIN) };
        // one texture per material
    let mut tex_of: Vec<Option<usize>> = vec![None; doc.materials().len() + 1];
    let mut stack: Vec<(gltf::Node, Mat4)> = doc.default_scene().or_else(|| doc.scenes().next()).map(|s| s.nodes().map(|n| (n, Mat4::IDENTITY)).collect()).unwrap_or_default();
    while let Some((node, parent)) = stack.pop() {
        let t = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        let name = node.name().unwrap_or("");
        if has_legacy && name.contains("body_hd") {
            continue;
        }
        for c in node.children() {
            stack.push((c, t));
        }
        let Some(mesh) = node.mesh() else { continue };
        let nt = t.inverse().transpose();
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let r = prim.reader(|b| bufs.get(b.index()).map(|d| &d.0[..]));
            let Some(pos) = r.read_positions() else { continue };
            let pos: Vec<[f32; 3]> = pos.collect();
            let nrm: Vec<[f32; 3]> = r.read_normals().map(|n| n.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; pos.len()]);
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_else(|| vec![[0.0, 0.0]; pos.len()]);
            let base = (m.verts.len() as u64 / STRIDE) as u32;
            for i in 0..pos.len() {
                let p = t.transform_point3(Vec3::from(pos[i]));
                let n = nt.transform_vector3(Vec3::from(nrm.get(i).copied().unwrap_or([0.0, 1.0, 0.0]))).normalize_or_zero();
                m.min = m.min.min(p);
                m.max = m.max.max(p);
                let uvi = uv.get(i).copied().unwrap_or([0.0, 0.0]);
                m.verts.extend_from_slice(bytemuck::cast_slice(&[p.x, p.y, p.z, n.x, n.y, n.z, uvi[0], uvi[1]]));
            }
            let first = m.idx.len() as u32;
            match r.read_indices() {
                Some(ix) => m.idx.extend(ix.into_u32().map(|i| i + base)),
                None => m.idx.extend((0..pos.len() as u32).map(|i| i + base)),
            }
            let count = m.idx.len() as u32 - first;
            let mat = prim.material();
            let slot = mat.index().map_or(tex_of.len() - 1, |i| i);
            let tex = match tex_of[slot] {
                Some(t) => t,
                None => {
                    let pbr = mat.pbr_metallic_roughness();
                    let t = texture(dir, uri(pbr.base_color_texture()), uri(pbr.metallic_roughness_texture()), pbr.base_color_factor());
                    m.texs.push(t);
                    tex_of[slot] = Some(m.texs.len() - 1);
                    m.texs.len() - 1
                }
            };
            m.parts.push(Part { first, count, tex });
        }
    }
    if m.parts.is_empty() {
        return Err(t!("the model has no geometry").into());
    }
    Ok(m)
}

/// Player model poses: idle, 8 run frames, crouch, 8 crouch-walk frames
pub const POSE_IDLE: usize = 0;
pub const POSE_RUN: usize = 1;
pub const POSE_CROUCH: usize = 9;
pub const POSE_CROUCH_RUN: usize = 10;
pub const RUN_FRAMES: usize = 8;

/// Player model (an agent from the game) with a skeleton: vertices are baked on the CPU into poses from
/// animations (idle_rifle, run_n_rifle, idle_crouch_rifle, crouch_n_rifle) so the GPU doesn't do bones
pub fn load_agent(path: &Path) -> Result<Model, String> {
    use glam::{Quat, Vec4};
    let dir = path.parent().unwrap_or(Path::new("."));
    let g = gltf::Gltf::open(path).map_err(|e| e.to_string())?;
    let bufs = gltf::import_buffers(&g.document, Some(dir), g.blob.clone()).map_err(|e| e.to_string())?;
    let doc = &g.document;
    let get = |b: gltf::Buffer| bufs.get(b.index()).map(|d| &d.0[..]);
    let uri = |i: Option<gltf::texture::Info>| -> Option<String> {
        match i?.texture().source().source() {
            gltf::image::Source::Uri { uri, .. } => Some(uri.to_string()),
            _ => None,
        }
    };
    let n = doc.nodes().len();
    let mut parent = vec![usize::MAX; n];
    let mut base = vec![(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE); n];
    for node in doc.nodes() {
        for c in node.children() {
            parent[c.index()] = node.index();
        }
        let (t, r, sc) = node.transform().decomposed();
        base[node.index()] = (Vec3::from(t), Quat::from_array(r), Vec3::from(sc));
    }
    // pose: local node transforms at time t of animation `name`
    let pose = |name: &str, phase: f32| -> Vec<Mat4> {
        let mut local = base.clone();
        if let Some(anim) = doc.animations().find(|a| a.name().is_some_and(|x| x.contains("/world/") && x.ends_with(name))) {
            let mut dur = 0f32;
            for ch in anim.channels() {
                if let Some(i) = ch.reader(get).read_inputs() {
                    dur = dur.max(i.fold(0f32, f32::max));
                }
            }
            let t = phase * dur;
            for ch in anim.channels() {
                let r = ch.reader(get);
                let (Some(inp), Some(out)) = (r.read_inputs(), r.read_outputs()) else { continue };
                let times: Vec<f32> = inp.collect();
                if times.is_empty() {
                    continue;
                }
                let k = times.iter().rposition(|x| *x <= t).unwrap_or(0);
                let k2 = (k + 1).min(times.len() - 1);
                let f = if k2 > k { ((t - times[k]) / (times[k2] - times[k]).max(1e-6)).clamp(0.0, 1.0) } else { 0.0 };
                let node = ch.target().node().index();
                match out {
                    gltf::animation::util::ReadOutputs::Translations(v) => {
                        let v: Vec<[f32; 3]> = v.collect();
                        if let (Some(a), Some(b)) = (v.get(k), v.get(k2)) {
                            local[node].0 = Vec3::from(*a).lerp(Vec3::from(*b), f);
                        }
                    }
                    gltf::animation::util::ReadOutputs::Rotations(v) => {
                        let v: Vec<[f32; 4]> = v.into_f32().collect();
                        if let (Some(a), Some(b)) = (v.get(k), v.get(k2)) {
                            local[node].1 = Quat::from_array(*a).slerp(Quat::from_array(*b), f);
                        }
                    }
                    gltf::animation::util::ReadOutputs::Scales(v) => {
                        let v: Vec<[f32; 3]> = v.collect();
                        if let (Some(a), Some(b)) = (v.get(k), v.get(k2)) {
                            local[node].2 = Vec3::from(*a).lerp(Vec3::from(*b), f);
                        }
                    }
                    _ => {}
                }
            }
        }
    // global matrices: parents aren't guaranteed to come before children, so compute with memoization
        let mut glob: Vec<Option<Mat4>> = vec![None; n];
        fn at(i: usize, parent: &[usize], local: &[(Vec3, glam::Quat, Vec3)], glob: &mut Vec<Option<Mat4>>) -> Mat4 {
            if let Some(m) = glob[i] {
                return m;
            }
            let (t, r, s) = local[i];
            let m = Mat4::from_scale_rotation_translation(s, r, t);
            let m = if parent[i] == usize::MAX { m } else { at(parent[i], parent, local, glob) * m };
            glob[i] = Some(m);
            m
        }
        (0..n).map(|i| at(i, &parent, &local, &mut glob)).collect()
    };

    // body and glove meshes (placeholder weapons without geometry are skipped)
    struct Src {
        pos: Vec<Vec3>,
        nrm: Vec<Vec3>,
        joints: Vec<[u16; 4]>,
        weights: Vec<[f32; 4]>,
        skin_joints: Vec<usize>,
        inv: Vec<Mat4>,
    }
    let mut srcs: Vec<Src> = vec![];
    let mut m = Model { verts: vec![], poses: vec![], sockets: vec![], idx: vec![], parts: vec![], texs: vec![], min: Vec3::splat(f32::MAX), max: Vec3::splat(f32::MIN) };
    let mut tex_of: Vec<Option<usize>> = vec![None; doc.materials().len() + 1];
    for node in doc.nodes() {
        let (Some(mesh), Some(skin)) = (node.mesh(), node.skin()) else { continue };
        if !node.name().unwrap_or("").contains("thirdperson") {
            continue;
        }
        let skin_joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let inv: Vec<Mat4> = skin.reader(get).read_inverse_bind_matrices().map(|it| it.map(|m| Mat4::from_cols_array_2d(&m)).collect()).unwrap_or_else(|| vec![Mat4::IDENTITY; skin_joints.len()]);
        for prim in mesh.primitives() {
            if prim.mode() != gltf::mesh::Mode::Triangles {
                continue;
            }
            let r = prim.reader(get);
            let Some(pos) = r.read_positions() else { continue };
            let pos: Vec<Vec3> = pos.map(Vec3::from).collect();
            let nrm: Vec<Vec3> = r.read_normals().map(|n| n.map(Vec3::from).collect()).unwrap_or_else(|| vec![Vec3::Y; pos.len()]);
            let uv: Vec<[f32; 2]> = r.read_tex_coords(0).map(|t| t.into_f32().collect()).unwrap_or_else(|| vec![[0.0, 0.0]; pos.len()]);
            let joints: Vec<[u16; 4]> = r.read_joints(0).map(|j| j.into_u16().collect()).unwrap_or_else(|| vec![[0; 4]; pos.len()]);
            let weights: Vec<[f32; 4]> = r.read_weights(0).map(|w| w.into_f32().collect()).unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 0.0]; pos.len()]);
            let base_v = srcs.iter().map(|s| s.pos.len()).sum::<usize>() as u32;
            // uv is needed once: it goes into the "zero pose", positions get replaced when baking
            for (i, p) in pos.iter().enumerate() {
                let u = uv.get(i).copied().unwrap_or([0.0, 0.0]);
                m.verts.extend_from_slice(bytemuck::cast_slice(&[p.x, p.y, p.z, 0.0, 1.0, 0.0, u[0], u[1]]));
            }
            let first = m.idx.len() as u32;
            match r.read_indices() {
                Some(ix) => m.idx.extend(ix.into_u32().map(|i| i + base_v)),
                None => m.idx.extend((0..pos.len() as u32).map(|i| i + base_v)),
            }
            let count = m.idx.len() as u32 - first;
            let mat = prim.material();
            let slot = mat.index().unwrap_or(tex_of.len() - 1);
            let tex = match tex_of[slot] {
                Some(t) => t,
                None => {
                    let pbr = mat.pbr_metallic_roughness();
                    m.texs.push(texture(dir, uri(pbr.base_color_texture()), uri(pbr.metallic_roughness_texture()), pbr.base_color_factor()));
                    tex_of[slot] = Some(m.texs.len() - 1);
                    m.texs.len() - 1
                }
            };
            m.parts.push(Part { first, count, tex });
            srcs.push(Src { pos, nrm, joints, weights, skin_joints: skin_joints.clone(), inv: inv.clone() });
        }
    }
    if srcs.is_empty() {
        return Err(t!("the player model has no body").into());
    }
    let uvs: Vec<[f32; 2]> = m.verts.chunks_exact(32).map(|c| [f32::from_le_bytes([c[24], c[25], c[26], c[27]]), f32::from_le_bytes([c[28], c[29], c[30], c[31]])]).collect();
    // pelvis, to remove root motion from run animations (otherwise the model slides back and forth)
    let pelvis = doc.nodes().find(|x| x.name().is_some_and(|nm| nm.eq_ignore_ascii_case("pelvis"))).map(|x| x.index());
    let hand = |nm: &str| doc.nodes().find(|x| x.name().is_some_and(|v| v.eq_ignore_ascii_case(nm))).map(|x| x.index());
    let (hand_r, hand_l) = (hand("hand_R"), hand("hand_L"));
    let mut sockets = vec![];
    let rest = pose("__none__", 0.0);
    let rest_pelvis = pelvis.map(|p| rest[p].w_axis.truncate()).unwrap_or(Vec3::ZERO);
    let mut bake = |name: &str, phase: f32| {
        let gm = pose(name, phase);
        let shift = pelvis.map(|p| gm[p].w_axis.truncate() - rest_pelvis).map_or(Vec3::ZERO, |d| Vec3::new(d.x, 0.0, d.z));
    // weapon: in the right hand, barrel toward the left, top up
        let socket = match (hand_r, hand_l) {
            (Some(r), Some(l)) => {
                let (pr, pl) = (gm[r].w_axis.truncate() - shift, gm[l].w_axis.truncate() - shift);
                let z = (pl - pr).normalize_or_zero();
                let z = if z == Vec3::ZERO { Vec3::Z } else { z };
                let x = Vec3::Y.cross(z).normalize_or_zero();
                let y = z.cross(x);
                Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), pr.extend(1.0))
            }
            _ => Mat4::from_translation(Vec3::new(0.15, 1.2, 0.3)),
        };
        sockets.push(socket);
        let mut out = Vec::with_capacity(m.verts.len());
        let mut vi = 0usize;
        for s in &srcs {
            let mats: Vec<Mat4> = s.skin_joints.iter().zip(&s.inv).map(|(j, ib)| gm[*j] * *ib).collect();
            for i in 0..s.pos.len() {
                let (jn, w) = (s.joints[i], s.weights[i]);
                let mut sm = Mat4::ZERO;
                let mut tw = 0.0;
                for k in 0..4 {
                    if w[k] > 0.0 {
                        if let Some(mm) = mats.get(jn[k] as usize) {
                            sm += *mm * w[k];
                            tw += w[k];
                        }
                    }
                }
                if tw <= 0.0 {
                    sm = Mat4::IDENTITY;
                } else {
                    sm = sm * (1.0 / tw);
                }
                let p = (sm * Vec4::new(s.pos[i].x, s.pos[i].y, s.pos[i].z, 1.0)).truncate() - shift;
                let nn = (sm * s.nrm[i].extend(0.0)).truncate().normalize_or_zero();
                let u = uvs[vi];
                vi += 1;
                m.min = m.min.min(p);
                m.max = m.max.max(p);
                out.extend_from_slice(bytemuck::cast_slice(&[p.x, p.y, p.z, nn.x, nn.y, nn.z, u[0], u[1]]));
            }
        }
        out
    };
    let mut poses = vec![bake("/idle_rifle", 0.0)];
    for k in 0..RUN_FRAMES {
        poses.push(bake("/run_n_rifle", k as f32 / RUN_FRAMES as f32));
    }
    poses.push(bake("/idle_crouch_rifle", 0.0));
    for k in 0..RUN_FRAMES {
        poses.push(bake("/crouch_n_rifle", k as f32 / RUN_FRAMES as f32));
    }
    m.verts = poses[0].clone();
    m.poses = poses;
    m.sockets = sockets;
    Ok(m)
}
