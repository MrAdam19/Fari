//! Rendu GPU des scènes 3D (wgpu, celui d'eframe) : chaque scène est rendue
//! hors écran (anticrénelage 4×, tampon de profondeur), puis posée dans
//! l'image egui comme une texture.

use std::collections::HashMap;

use eframe::egui_wgpu::{self, wgpu};
use egui::{Color32, Pos2, Rect, Shape, TextureId};
use wgpu::util::DeviceExt;

use super::maillage::Sommet;
use super::math::Mat4;
use super::{Scene, LUMIERES_MAX};

const NUANCEUR: &str = r#"
struct Lumiere { position: vec4<f32>, couleur: vec4<f32> };
struct Globales {
    vue_proj: mat4x4<f32>,
    camera: vec4<f32>,
    ambiante: vec4<f32>,
    brouillard_couleur: vec4<f32>,
    brouillard: vec4<f32>,
    nombre: vec4<u32>,
    lumieres: array<Lumiere, 8>,
};
struct Objet {
    modele: mat4x4<f32>,
    normales: mat4x4<f32>,
    couleur: vec4<f32>,
    // x : sans lumière, y : découpe alpha, z : brillance
    options: vec4<f32>,
    uv: vec4<f32>,
    repetition: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globales;
@group(1) @binding(0) var<uniform> o: Objet;
@group(2) @binding(0) var t_image: texture_2d<f32>;
@group(2) @binding(1) var t_echantillon: sampler;

struct Entree {
    @location(0) pos: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) couleur: vec4<f32>,
};
struct Sortie {
    @builtin(position) clip: vec4<f32>,
    @location(0) monde: vec3<f32>,
    @location(1) normale: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) couleur: vec4<f32>,
};

@vertex
fn vs(e: Entree) -> Sortie {
    var s: Sortie;
    let m = o.modele * vec4<f32>(e.pos, 1.0);
    s.clip = g.vue_proj * m;
    s.monde = m.xyz;
    s.normale = (o.normales * vec4<f32>(e.normale, 0.0)).xyz;
    s.uv = e.uv;
    s.couleur = e.couleur * o.couleur;
    return s;
}

@fragment
fn fs(e: Sortie, @builtin(front_facing) devant: bool) -> @location(0) vec4<f32> {
    let uv = o.uv.xy + fract(e.uv * o.repetition.xy) * o.uv.zw;
    let base = e.couleur * textureSample(t_image, t_echantillon, uv);
    if (o.options.y > 0.5 && base.a < 0.5) {
        discard;
    }
    var c = base.rgb;
    if (o.options.x < 0.5) {
        var n = normalize(e.normale);
        if (!devant) {
            n = -n;
        }
        let v = normalize(g.camera.xyz - e.monde);
        var diffuse = g.ambiante.rgb;
        var spec = vec3<f32>(0.0, 0.0, 0.0);
        for (var k = 0u; k < g.nombre.x; k = k + 1u) {
            let l = g.lumieres[k];
            var dir = l.position.xyz;
            var att = 1.0;
            if (l.position.w > 0.5) {
                let d = l.position.xyz - e.monde;
                let dist = length(d);
                dir = d / max(dist, 0.0001);
                let x = clamp(1.0 - dist / max(l.couleur.w, 0.0001), 0.0, 1.0);
                att = x * x;
            }
            let nl = max(dot(n, dir), 0.0);
            diffuse = diffuse + l.couleur.rgb * nl * att;
            if (nl > 0.0) {
                let h = normalize(dir + v);
                spec = spec + l.couleur.rgb * pow(max(dot(n, h), 0.0), 8.0 + 120.0 * o.options.z) * o.options.z * att;
            }
        }
        c = c * diffuse + spec;
    }
    if (g.brouillard_couleur.a > 0.5) {
        let d = distance(g.camera.xyz, e.monde);
        let f = clamp((d - g.brouillard.x) / max(g.brouillard.y - g.brouillard.x, 0.0001), 0.0, 1.0);
        c = mix(c, g.brouillard_couleur.rgb, f);
    }
    return vec4<f32>(c * base.a, base.a);
}
"#;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
const PROFONDEUR: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Taille des données d'un objet dans le tampon uniforme (avant alignement).
const TAILLE_OBJET: usize = 64 + 64 + 16 * 4;
const TAILLE_GLOBALES: usize = 64 + 16 * 5 + 32 * LUMIERES_MAX;

struct Cible {
    taille: (u32, u32),
    /// Vue multiéchantillonnée (None : on dessine directement dans la résolue).
    msaa: Option<wgpu::TextureView>,
    profondeur: wgpu::TextureView,
    _resolue: wgpu::Texture,
    vue_resolue: wgpu::TextureView,
    id: TextureId,
}

struct MaillageGpu {
    sommets: wgpu::Buffer,
    indices: wgpu::Buffer,
    nombre: u32,
    vu: u64,
}

struct TextureGpu {
    version: u64,
    groupe: wgpu::BindGroup,
    vu: u64,
}

struct Gpu {
    /// Anticrénelage : 4 échantillons, 1 sur un GPU logiciel (llvmpipe), trop lent sinon.
    echantillons: u32,
    opaque: wgpu::RenderPipeline,
    transparent: wgpu::RenderPipeline,
    lignes: wgpu::RenderPipeline,
    globales: wgpu::Buffer,
    groupe_globales: wgpu::BindGroup,
    disposition_objet: wgpu::BindGroupLayout,
    disposition_texture: wgpu::BindGroupLayout,
    objets: wgpu::Buffer,
    groupe_objets: wgpu::BindGroup,
    pas_objet: usize,
    capacite: usize,
    blanche: wgpu::BindGroup,
    lisse: wgpu::Sampler,
    net: wgpu::Sampler,
    maillages: HashMap<u64, MaillageGpu>,
    textures: HashMap<(u64, bool), TextureGpu>,
    cibles: Vec<Cible>,
}

/// Rendu GPU des scènes 3D dans la fenêtre.
#[derive(Default)]
pub struct Rendu {
    gpu: Option<Gpu>,
    image: u64,
    indice: usize,
}

fn octets<T>(v: &[T]) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

#[allow(clippy::too_many_arguments)]
fn pipeline(device: &wgpu::Device, disposition: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, topologie: wgpu::PrimitiveTopology, ecrit_profondeur: bool, melange: wgpu::BlendState, echantillons: u32) -> wgpu::RenderPipeline {
    let attributs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fari-3d"),
        layout: Some(disposition),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Sommet>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attributs }],
        },
        primitive: wgpu::PrimitiveState { topology: topologie, cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: PROFONDEUR,
            depth_write_enabled: Some(ecrit_profondeur),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState { count: echantillons, ..Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend: Some(melange), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Gpu {
    fn new(rs: &egui_wgpu::RenderState) -> Gpu {
        let (device, queue) = (&rs.device, &rs.queue);
        let echantillons = match std::env::var("FARI_3D_ANTICRENELAGE").ok().and_then(|v| v.parse::<u32>().ok()) {
            Some(n) if n >= 4 => 4,
            Some(_) => 1,
            None if rs.adapter.get_info().device_type == wgpu::DeviceType::Cpu => 1,
            None => 4,
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fari-3d"), source: wgpu::ShaderSource::Wgsl(NUANCEUR.into()) });
        let uniforme = |dynamique: bool, taille: usize| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamique, min_binding_size: wgpu::BufferSize::new(taille as u64) },
            count: None,
        };
        let disposition_globales = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("fari-3d-globales"), entries: &[uniforme(false, TAILLE_GLOBALES)] });
        let disposition_objet = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("fari-3d-objet"), entries: &[uniforme(true, TAILLE_OBJET)] });
        let disposition_texture = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fari-3d-texture"),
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
        let disposition = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fari-3d"),
            bind_group_layouts: &[Some(&disposition_globales), Some(&disposition_objet), Some(&disposition_texture)],
            immediate_size: 0,
        });
        let remplace = wgpu::BlendState::REPLACE;
        let premult = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let opaque = pipeline(device, &disposition, &module, wgpu::PrimitiveTopology::TriangleList, true, remplace, echantillons);
        let transparent = pipeline(device, &disposition, &module, wgpu::PrimitiveTopology::TriangleList, false, premult, echantillons);
        let lignes = pipeline(device, &disposition, &module, wgpu::PrimitiveTopology::LineList, true, premult, echantillons);

        let globales = device.create_buffer(&wgpu::BufferDescriptor { label: Some("fari-3d-globales"), size: TAILLE_GLOBALES as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let groupe_globales = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &disposition_globales, entries: &[wgpu::BindGroupEntry { binding: 0, resource: globales.as_entire_binding() }] });
        let alignement = device.limits().min_uniform_buffer_offset_alignment as usize;
        let pas_objet = TAILLE_OBJET.div_ceil(alignement) * alignement;
        let capacite = 64;
        let (objets, groupe_objets) = Self::tampon_objets(device, &disposition_objet, pas_objet, capacite);
        let echantillonneur = |filtre: wgpu::FilterMode| device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: filtre,
            min_filter: filtre,
            ..Default::default()
        });
        let lisse = echantillonneur(wgpu::FilterMode::Linear);
        let net = echantillonneur(wgpu::FilterMode::Nearest);
        let blanche = Self::groupe_texture(device, queue, &disposition_texture, &net, 1, 1, &[255, 255, 255, 255]);
        Gpu {
            echantillons, opaque, transparent, lignes, globales, groupe_globales, disposition_objet, disposition_texture, objets, groupe_objets,
            pas_objet, capacite, blanche, lisse, net, maillages: HashMap::new(), textures: HashMap::new(), cibles: Vec::new(),
        }
    }

    fn tampon_objets(device: &wgpu::Device, disposition: &wgpu::BindGroupLayout, pas: usize, capacite: usize) -> (wgpu::Buffer, wgpu::BindGroup) {
        let tampon = device.create_buffer(&wgpu::BufferDescriptor { label: Some("fari-3d-objets"), size: (pas * capacite) as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let groupe = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: disposition,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &tampon, offset: 0, size: wgpu::BufferSize::new(TAILLE_OBJET as u64) }) }],
        });
        (tampon, groupe)
    }

    fn groupe_texture(device: &wgpu::Device, queue: &wgpu::Queue, disposition: &wgpu::BindGroupLayout, echantillonneur: &wgpu::Sampler, l: u32, h: u32, rgba: &[u8]) -> wgpu::BindGroup {
        let taille = wgpu::Extent3d { width: l, height: h, depth_or_array_layers: 1 };
        let texture = device.create_texture_with_data(queue, &wgpu::TextureDescriptor {
            label: Some("fari-3d-image"),
            size: taille,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        }, wgpu::util::TextureDataOrder::LayerMajor, rgba);
        let vue = texture.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: disposition,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&vue) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(echantillonneur) }],
        })
    }

    fn preparer_cible(&mut self, rs: &egui_wgpu::RenderState, indice: usize, taille: (u32, u32)) {
        let device = &rs.device;
        let a_refaire = self.cibles.get(indice).is_none_or(|c| c.taille != taille);
        if a_refaire {
            let etendue = wgpu::Extent3d { width: taille.0, height: taille.1, depth_or_array_layers: 1 };
            let tex = |format, echantillons, usage, vues: &[wgpu::TextureFormat]| device.create_texture(&wgpu::TextureDescriptor {
                label: Some("fari-3d-cible"),
                size: etendue,
                mip_level_count: 1,
                sample_count: echantillons,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: vues,
            });
            let n = self.echantillons;
            let msaa = (n > 1).then(|| tex(FORMAT, n, wgpu::TextureUsages::RENDER_ATTACHMENT, &[]).create_view(&Default::default()));
            let profondeur = tex(PROFONDEUR, n, wgpu::TextureUsages::RENDER_ATTACHMENT, &[]).create_view(&Default::default());
            // Rendue en sRGB (mélanges justes en linéaire) ; egui, lui, lit ses
            // textures comme des octets déjà encodés : il en reçoit une vue Rgba8Unorm.
            let resolue = tex(FORMAT, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, &[wgpu::TextureFormat::Rgba8Unorm]);
            let vue_resolue = resolue.create_view(&Default::default());
            let vue_egui = resolue.create_view(&wgpu::TextureViewDescriptor { format: Some(wgpu::TextureFormat::Rgba8Unorm), ..Default::default() });
            let mut renderer = rs.renderer.write();
            let id = match self.cibles.get(indice) {
                Some(c) => {
                    renderer.update_egui_texture_from_wgpu_texture(device, &vue_egui, wgpu::FilterMode::Linear, c.id);
                    c.id
                }
                None => renderer.register_native_texture(device, &vue_egui, wgpu::FilterMode::Linear),
            };
            let c = Cible { taille, msaa, profondeur, _resolue: resolue, vue_resolue, id };
            if indice < self.cibles.len() {
                self.cibles[indice] = c;
            } else {
                self.cibles.push(c);
            }
        }
    }
}

fn mat(m: &Mat4) -> [f32; 16] {
    m.0
}

impl Rendu {
    /// Début d'une image egui : les cibles hors écran sont réutilisées dans l'ordre.
    pub fn debut_image(&mut self) {
        self.image += 1;
        self.indice = 0;
        if let Some(g) = &mut self.gpu {
            let image = self.image;
            g.maillages.retain(|_, m| image - m.vu < 300);
            g.textures.retain(|_, t| image - t.vu < 300);
        }
    }

    /// Rend `scene` dans `rect` (en points) et renvoie l'image à peindre.
    pub fn forme(&mut self, ctx: &egui::Context, frame: &eframe::Frame, scene: &Scene, rect: Rect) -> Option<Shape> {
        let rs = frame.wgpu_render_state()?;
        let ppp = ctx.pixels_per_point();
        let max = rs.device.limits().max_texture_dimension_2d.min(8192);
        let l = ((rect.width() * ppp).round() as u32).clamp(1, max);
        let h = ((rect.height() * ppp).round() as u32).clamp(1, max);
        let gpu = self.gpu.get_or_insert_with(|| Gpu::new(rs));
        let image = self.image;
        let (device, queue) = (&rs.device, &rs.queue);

        // Données globales.
        let mut gl: Vec<f32> = Vec::with_capacity(TAILLE_GLOBALES / 4);
        gl.extend_from_slice(&mat(&scene.vue_proj));
        gl.extend_from_slice(&[scene.camera[0], scene.camera[1], scene.camera[2], 1.0]);
        gl.extend_from_slice(&[scene.ambiante[0], scene.ambiante[1], scene.ambiante[2], 1.0]);
        match scene.brouillard {
            Some((c, d, f)) => {
                gl.extend_from_slice(&[c[0], c[1], c[2], 1.0]);
                gl.extend_from_slice(&[d, f, 0.0, 0.0]);
            }
            None => gl.extend_from_slice(&[0.0; 8]),
        }
        let nb = scene.lumieres.len().min(LUMIERES_MAX) as u32;
        gl.extend_from_slice(&[f32::from_bits(nb), 0.0, 0.0, 0.0]);
        for i in 0..LUMIERES_MAX {
            match scene.lumieres.get(i) {
                Some(l) => {
                    gl.extend_from_slice(&l.position);
                    gl.extend_from_slice(&l.couleur);
                }
                None => gl.extend_from_slice(&[0.0; 8]),
            }
        }
        queue.write_buffer(&gpu.globales, 0, octets(&gl));

        // Données des objets (une case alignée par objet, plus une pour les lignes).
        let n = scene.objets.len() + 1;
        if n > gpu.capacite {
            gpu.capacite = n.next_power_of_two();
            let (t, g) = Gpu::tampon_objets(device, &gpu.disposition_objet, gpu.pas_objet, gpu.capacite);
            gpu.objets = t;
            gpu.groupe_objets = g;
        }
        let mut donnees = vec![0u8; gpu.pas_objet * n];
        let mut ecrire = |i: usize, modele: &Mat4, normales: &Mat4, couleur: [f32; 4], options: [f32; 4], uv: [f32; 4], rep: [f32; 2]| {
            let mut v: Vec<f32> = Vec::with_capacity(TAILLE_OBJET / 4);
            v.extend_from_slice(&mat(modele));
            v.extend_from_slice(&mat(normales));
            v.extend_from_slice(&couleur);
            v.extend_from_slice(&options);
            v.extend_from_slice(&uv);
            v.extend_from_slice(&[rep[0], rep[1], 0.0, 0.0]);
            let o = i * gpu.pas_objet;
            donnees[o..o + TAILLE_OBJET].copy_from_slice(octets(&v));
        };
        for (i, ob) in scene.objets.iter().enumerate() {
            let (uv, rep) = ob.texture.as_ref().map(|t| (t.uv, t.repetition)).unwrap_or(([0.0, 0.0, 1.0, 1.0], [1.0, 1.0]));
            let decoupe = if i < scene.nb_opaques && ob.texture.is_some() { 1.0 } else { 0.0 };
            ecrire(i, &ob.modele, &ob.normales, ob.couleur, [ob.sans_lumiere as u8 as f32, decoupe, ob.brillance, 0.0], uv, rep);
        }
        ecrire(scene.objets.len(), &Mat4::IDENTITE, &Mat4::IDENTITE, [1.0; 4], [1.0, 0.0, 0.0, 0.0], [0.0, 0.0, 1.0, 1.0], [1.0, 1.0]);
        queue.write_buffer(&gpu.objets, 0, &donnees);

        // Maillages et textures sur le GPU.
        for ob in &scene.objets {
            let m = &ob.maillage;
            let e = gpu.maillages.entry(m.id).or_insert_with(|| MaillageGpu {
                sommets: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("fari-3d-sommets"), contents: m.octets_sommets(), usage: wgpu::BufferUsages::VERTEX }),
                indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("fari-3d-indices"), contents: m.octets_indices(), usage: wgpu::BufferUsages::INDEX }),
                nombre: m.indices.len() as u32,
                vu: image,
            });
            e.vu = image;
            if let Some(t) = &ob.texture {
                let version = super::super::images::avec_image(t.id, |i| i.version).unwrap_or(0);
                let a_jour = gpu.textures.get(&(t.id, t.lisse)).is_some_and(|x| x.version == version);
                if !a_jour {
                    let pixels = super::super::images::avec_image(t.id, |i| i.pixels.clone());
                    if let Some(p) = pixels {
                        let rgba: Vec<u8> = p.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                        let ech = if t.lisse { &gpu.lisse } else { &gpu.net };
                        let groupe = Gpu::groupe_texture(device, queue, &gpu.disposition_texture, ech, p.size[0] as u32, p.size[1] as u32, &rgba);
                        gpu.textures.insert((t.id, t.lisse), TextureGpu { version, groupe, vu: image });
                    }
                }
                if let Some(x) = gpu.textures.get_mut(&(t.id, t.lisse)) {
                    x.vu = image;
                }
            }
        }
        let lignes = (!scene.lignes.is_empty()).then(|| device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("fari-3d-lignes"),
            contents: octets(&scene.lignes),
            usage: wgpu::BufferUsages::VERTEX,
        }));

        let indice = self.indice;
        self.indice += 1;
        let pas = gpu.pas_objet as u32;
        gpu.preparer_cible(rs, indice, (l, h));
        let gpu = &*gpu;
        let cible = &gpu.cibles[indice];
        let (msaa, profondeur, resolue, id) = (&cible.msaa, &cible.profondeur, &cible.vue_resolue, cible.id);
        let ciel = scene.ciel.unwrap_or([0.0; 4]);
        let mut encodeur = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("fari-3d") });
        {
            let mut passe = encodeur.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fari-3d"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: msaa.as_ref().unwrap_or(resolue),
                    depth_slice: None,
                    resolve_target: msaa.as_ref().map(|_| resolue),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: ciel[0] as f64, g: ciel[1] as f64, b: ciel[2] as f64, a: ciel[3] as f64 }),
                        store: if msaa.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: profondeur,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            passe.set_bind_group(0, &gpu.groupe_globales, &[]);
            for (i, ob) in scene.objets.iter().enumerate() {
                let Some(m) = gpu.maillages.get(&ob.maillage.id) else { continue };
                passe.set_pipeline(if i < scene.nb_opaques { &gpu.opaque } else { &gpu.transparent });
                passe.set_bind_group(1, &gpu.groupe_objets, &[i as u32 * pas]);
                let tex = ob.texture.as_ref().and_then(|t| gpu.textures.get(&(t.id, t.lisse))).map(|t| &t.groupe).unwrap_or(&gpu.blanche);
                passe.set_bind_group(2, tex, &[]);
                passe.set_vertex_buffer(0, m.sommets.slice(..));
                passe.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                passe.draw_indexed(0..m.nombre, 0, 0..1);
            }
            if let Some(b) = &lignes {
                passe.set_pipeline(&gpu.lignes);
                passe.set_bind_group(1, &gpu.groupe_objets, &[scene.objets.len() as u32 * pas]);
                passe.set_bind_group(2, &gpu.blanche, &[]);
                passe.set_vertex_buffer(0, b.slice(..));
                passe.draw(0..scene.lignes.len() as u32, 0..1);
            }
        }
        queue.submit(Some(encodeur.finish()));
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        Some(Shape::image(id, rect, uv, Color32::WHITE))
    }
}
