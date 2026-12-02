//! Roads drawn lane by lane on the GPU: meshes in metres (asphalt,
//! strips, lines, junctions), one per tile of the map, built on the CPU
//! when the data changes and kept on the GPU; panning and zooming only
//! update a uniform. Each mesh is in groups (a level and a pass); every
//! frame draws the first group of every tile, then the next, so roads
//! from neighbouring tiles stack as one. Less than opaque, they are drawn
//! whole into a texture first and that is laid over the map at the
//! opacity asked: where pieces overlap (a junction's asphalt over its
//! roads) they don't show darker.

use std::collections::{BTreeSet, HashMap};

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use egui_wgpu::wgpu;

const SHADER: &str = r#"
struct View {
    center: vec2<f32>,
    mpp: f32,       // metres per physical pixel
    ppp: f32,
    viewport: vec2<f32>,
    alpha: f32,
    _p: f32,
};
@group(0) @binding(0) var<uniform> view: View;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Across the strip, in pixels from its middle (signed), and its half
    // width as drawn and as it is (pixels).
    @location(1) d: f32,
    @location(2) hw: vec2<f32>,
    // Along it (metres) and its dash, gap (metres; 0: solid).
    @location(3) along: f32,
    @location(4) dash: vec2<f32>,
};

@vertex
fn vs(@location(0) p: vec2<f32>,
      @location(1) color: vec4<f32>,
      @location(2) n: vec2<f32>,
      @location(3) across: f32,
      @location(4) half: f32,
      @location(5) along: f32,
      @location(6) dash: vec2<f32>,
      @location(7) keep: f32) -> VOut {
    var px = (p - view.center) / view.mpp;
    var out: VOut;
    let hw = half / view.mpp;
    // Never thinner than a pixel: a thin line is widened (and fainter,
    // unless it keeps `keep` pixels each side whole); a pixel more outside
    // for its soft edge.
    let drawn = max(max(hw, 0.5), keep);
    var d = 0.0;
    if (half > 0.0) {
        let side = across / half;
        px = px + n * (drawn + 1.0 - hw) * abs(side);
        d = side * (drawn + 1.0);
    }
    out.pos = vec4<f32>(px / (view.viewport * 0.5), 0.0, 1.0);
    let a = color.a * view.alpha;
    out.color = vec4<f32>(color.rgb * a, a);
    out.d = d;
    // A fill (no half width) has no soft edge.
    out.hw = select(vec2<f32>(0.0, 0.0), vec2<f32>(drawn, max(hw, keep)), half > 0.0);
    out.along = along;
    out.dash = dash;
    return out;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4<f32> {
    if (in.dash.x > 0.0) {
        let period = in.dash.x + in.dash.y;
        let m = in.along - floor(in.along / period) * period;
        if (m > in.dash.x) { discard; }
    }
    var a = 1.0;
    if (in.hw.x > 0.0) {
        a = clamp(in.hw.x - abs(in.d) + 0.5, 0.0, 1.0) * min(1.0, in.hw.y / in.hw.x);
    }
    return in.color * a;
}
"#;

/// One vertex of the lanes mesh (44 bytes), in metres from the scene's
/// origin.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct LaneVert {
    pub p: [f32; 2],
    pub color: [u8; 4],
    /// Which way this vertex goes to widen its strip (unit; 0: a fill).
    pub n: [f32; 2],
    /// From the strip's middle (metres, signed: −half on one edge, +half on
    /// the other) and its half width (0: a fill, no soft edge).
    pub across: f32,
    pub half: f32,
    /// Metres along the line, for its dashes.
    pub along: f32,
    /// Dash and gap (metres; 0: solid).
    pub dash: [f32; 2],
    /// Pixels each side a thin line keeps whole when zoomed out (0: it
    /// fades as it thins).
    pub keep: f32,
}

/// A lanes mesh: vertices and indices, and its groups (a level, a pass,
/// and their indices: first, how many) in drawing order.
#[derive(Default)]
pub struct LaneMesh {
    pub verts: Vec<LaneVert>,
    pub idx: Vec<u32>,
    pub groups: Vec<(i32, u8, u32, u32)>,
}

impl LaneMesh {
    /// A fill: a convex or fan-shaped polygon (triangulated from its
    /// first point), one colour.
    pub fn fan(&mut self, pts: &[[f32; 2]], color: [u8; 4]) {
        if pts.len() < 3 {
            return;
        }
        let base = self.verts.len() as u32;
        self.verts.extend(pts.iter().map(|&p| LaneVert { p, color, ..Default::default() }));
        for i in 1..pts.len() as u32 - 1 {
            self.idx.extend([base, base + i, base + i + 1]);
        }
    }

    /// Triangles over given points (`tris` index into `pts`), one colour.
    pub fn triangles(&mut self, pts: &[[f32; 2]], tris: &[u32], color: [u8; 4]) {
        let base = self.verts.len() as u32;
        self.verts.extend(pts.iter().map(|&p| LaneVert { p, color, ..Default::default() }));
        self.idx.extend(tris.iter().map(|&i| base + i));
    }

    /// A strip between two lines `a` (−half side) and `b` (+half side) of
    /// as many points, `along` metres at each point, with a soft edge
    /// (`soft`) or hard (fills under other strips).
    pub fn strip(&mut self, a: &[[f32; 2]], b: &[[f32; 2]], along: &[f32], color: [u8; 4], dash: [f32; 2], soft: bool) {
        self.strip_keeping(a, b, along, color, dash, soft, 0.0);
    }

    /// The same, a thin line keeping `keep` pixels each side whole zoomed
    /// out (edge lines, kerbs).
    #[allow(clippy::too_many_arguments)]
    pub fn strip_keeping(&mut self, a: &[[f32; 2]], b: &[[f32; 2]], along: &[f32], color: [u8; 4], dash: [f32; 2], soft: bool, keep: f32) {
        let n = a.len().min(b.len()).min(along.len());
        if n < 2 {
            return;
        }
        let base = self.verts.len() as u32;
        for k in 0..n {
            let (pa, pb) = (a[k], b[k]);
            let v = [pb[0] - pa[0], pb[1] - pa[1]];
            let w = (v[0] * v[0] + v[1] * v[1]).sqrt();
            let (half, u) = if soft && w > 0.0 { (w / 2.0, [v[0] / w, v[1] / w]) } else { (0.0, [0.0, 0.0]) };
            self.verts.push(LaneVert { p: pa, color, n: [-u[0], -u[1]], across: -half, half, along: along[k], dash, keep });
            self.verts.push(LaneVert { p: pb, color, n: u, across: half, half, along: along[k], dash, keep });
        }
        for k in 0..n as u32 - 1 {
            let i = base + 2 * k;
            self.idx.extend([i, i + 1, i + 2, i + 1, i + 3, i + 2]);
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct LanesView {
    pub center: [f32; 2],
    pub mpp: f32,
    pub ppp: f32,
    pub viewport: [f32; 2],
    pub alpha: f32,
    pub _pad: f32,
}

/// A change to the tiles on the GPU.
pub enum LanesChange {
    /// A tile's mesh, new or rebuilt.
    Put(u64, Arc<LaneMesh>),
    Drop(u64),
    Clear,
}

/// Changes waiting for the GPU (kept until a `prepare` takes them: egui
/// may drop a frame's callbacks).
pub type LanesQueue = Arc<Mutex<Vec<LanesChange>>>;

struct TileGpu {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    groups: Vec<(i32, u8, u32, u32)>,
}

struct LanesGpu {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    tiles: HashMap<u64, TileGpu>,
    /// Every group any tile has, in drawing order.
    order: Vec<(i32, u8)>,
    /// Laying a texture over the map at an opacity: its pipeline, its
    /// layout and its opacity's uniform.
    over: wgpu::RenderPipeline,
    over_bgl: wgpu::BindGroupLayout,
    over_uniform: wgpu::Buffer,
    /// This frame drawn into a texture (less than opaque): it (its size)
    /// and what binds it.
    target: Option<([u32; 2], wgpu::Texture, wgpu::BindGroup)>,
    through_target: bool,
}

/// A texture laid over the callback's rectangle at an opacity (its colours
/// premultiplied, as the lanes draw them).
const OVER: &str = r#"
struct Over { alpha: f32, _a: f32, _b: f32, _c: f32 };
@group(0) @binding(0) var<uniform> over: Over;
@group(0) @binding(1) var tex: texture_2d<f32>;
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    // One triangle over the whole viewport.
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    var out: VOut;
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}
@fragment
fn fs(in: VOut) -> @location(0) vec4<f32> {
    let d = vec2<f32>(textureDimensions(tex));
    let p = vec2<i32>(min(in.uv * d, d - vec2<f32>(1.0, 1.0)));
    return textureLoad(tex, p, 0) * over.alpha;
}
"#;

impl LanesGpu {
    /// Every tile's groups in order (all of a group, then the next).
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        let mut ids: Vec<&u64> = self.tiles.keys().collect();
        ids.sort();
        for key in &self.order {
            for id in &ids {
                let t = &self.tiles[*id];
                let Some(&(_, _, first, count)) = t.groups.iter().find(|g| (g.0, g.1) == *key) else { continue };
                pass.set_vertex_buffer(0, t.vbuf.slice(..));
                pass.set_index_buffer(t.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(first..first + count, 0, 0..1);
            }
        }
    }
}

impl LanesGpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let kit = crate::gpu::Kit::new(device, "mapache lanes", SHADER);
        let attrs = wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4, 2 => Float32x2, 3 => Float32, 4 => Float32, 5 => Float32, 6 => Float32x2, 7 => Float32];
        let pipeline = kit.pipeline(device, format, "vs", "fs", std::mem::size_of::<LaneVert>(), &attrs, wgpu::VertexStepMode::Vertex);
        let (uniform, bind_group) = crate::gpu::uniform(device, &kit.bgl, "mapache lanes view", std::mem::size_of::<LanesView>());
        // Laid over at an opacity.
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("mapache lanes over"), source: wgpu::ShaderSource::Wgsl(OVER.into()) });
        let over_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mapache lanes over"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("mapache lanes over"), bind_group_layouts: &[Some(&over_bgl)], ..Default::default() });
        let over = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("mapache lanes over"),
            layout: Some(&layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let over_uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("mapache lanes over"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        LanesGpu { pipeline, uniform, bind_group, tiles: HashMap::new(), order: Vec::new(), over, over_bgl, over_uniform, target: None, through_target: false }
    }
}

/// This frame's lanes: the view, and a new mesh if the data changed.
pub struct LanesPaint {
    pub view: LanesView,
    pub queue: LanesQueue,
    pub format: wgpu::TextureFormat,
}

impl egui_wgpu::CallbackTrait for LanesPaint {
    fn prepare(&self, device: &wgpu::Device, queue: &wgpu::Queue, _screen: &egui_wgpu::ScreenDescriptor, encoder: &mut wgpu::CommandEncoder, res: &mut egui_wgpu::CallbackResources) -> Vec<wgpu::CommandBuffer> {
        if res.get::<LanesGpu>().is_none() {
            res.insert(LanesGpu::new(device, self.format));
        }
        let gpu: &mut LanesGpu = res.get_mut().unwrap();
        let changes = std::mem::take(&mut *self.queue.lock().unwrap());
        if !changes.is_empty() {
            for c in changes {
                match c {
                    LanesChange::Put(id, mesh) => {
                        let vbuf = crate::gpu::buffer(device, "lanes verts", bytemuck::cast_slice(&mesh.verts), wgpu::BufferUsages::VERTEX);
                        let ibuf = crate::gpu::buffer(device, "lanes idx", bytemuck::cast_slice(&mesh.idx), wgpu::BufferUsages::INDEX);
                        let (Some(vbuf), Some(ibuf)) = (vbuf, ibuf) else {
                            gpu.tiles.remove(&id);
                            continue;
                        };
                        gpu.tiles.insert(id, TileGpu { vbuf, ibuf, groups: mesh.groups.clone() });
                    }
                    LanesChange::Drop(id) => {
                        gpu.tiles.remove(&id);
                    }
                    LanesChange::Clear => gpu.tiles.clear(),
                }
            }
            let order: BTreeSet<(i32, u8)> = gpu.tiles.values().flat_map(|t| t.groups.iter().map(|g| (g.0, g.1))).collect();
            gpu.order = order.into_iter().collect();
        }
        // Less than opaque: drawn whole into a texture as big as the map,
        // laid over it in `paint`.
        let size = [self.view.viewport[0].round().max(0.0) as u32, self.view.viewport[1].round().max(0.0) as u32];
        gpu.through_target = self.view.alpha < 0.999 && size[0] > 0 && size[1] > 0 && !gpu.tiles.is_empty();
        if !gpu.through_target {
            queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&self.view));
            return Vec::new();
        }
        if gpu.target.as_ref().is_none_or(|t| t.0 != size) {
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("mapache lanes target"),
                size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = tex.create_view(&Default::default());
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mapache lanes over"),
                layout: &gpu.over_bgl,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: gpu.over_uniform.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) }],
            });
            gpu.target = Some((size, tex, bind));
        }
        let whole = LanesView { alpha: 1.0, ..self.view };
        queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&whole));
        queue.write_buffer(&gpu.over_uniform, 0, bytemuck::cast_slice(&[self.view.alpha, 0.0, 0.0, 0.0]));
        let view = gpu.target.as_ref().unwrap().1.create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("mapache lanes target"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, resolve_target: None, depth_slice: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            gpu.draw(&mut pass);
        }
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, res: &egui_wgpu::CallbackResources) {
        let Some(gpu) = res.get::<LanesGpu>() else { return };
        if gpu.tiles.is_empty() {
            return;
        }
        match (&gpu.target, gpu.through_target) {
            (Some((_, _, bind)), true) => {
                pass.set_pipeline(&gpu.over);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
            _ => gpu.draw(pass),
        }
    }
}
