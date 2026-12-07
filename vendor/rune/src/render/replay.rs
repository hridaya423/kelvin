//! Shadows and plain rectangles of the window's pass that stay the same from frame to frame,
//! drawn from a texture.
//!
//! The colour of a shadow or a rectangle at a pixel depends on its instance, the globals and the
//! pixel alone, never on what lies under it. When the window's pass has the same ones (byte for
//! byte, with the same parts left to show by the cull) in two frames running, each is drawn once
//! with the uber pipeline into a float target of the window's size (the same pixels, the same
//! coordinates), and the 32-bit float colour of each pixel that the pass draws of it is kept in a
//! texture. Only those pixels are kept: a shadow under its own opaque panel keeps the band that
//! shows around the panel. The kept parts are cut in strips and packed by height. The frame pass
//! then draws a quad on each part that returns those bits at its place: the blend unit gets the
//! same source as from the uber shader, and computes `src + dst * (1 - src.a)` from the same two
//! operands, so the target gets the same bytes. A pixel of the quad that the instance's own quad
//! does not cover holds zero, and a zero source leaves the target as it is.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use wgpu::util::DeviceExt;

const HELD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

const WGSL: &str = "
struct Quad { @location(0) rect: vec4<f32>, @location(1) at: vec4<f32>, @location(2) colour: vec4<f32> };
struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) shift: vec2<f32>,
    @location(1) @interpolate(flat) colour: vec4<f32>,
    @location(2) @interpolate(flat) constant: f32,
};
@group(0) @binding(0) var held: texture_2d<f32>;
@group(0) @binding(1) var<uniform> viewport: vec4<f32>;
fn place(vi: u32, xy: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let p = xy + vec2<f32>(f32(vi & 1u), f32(vi >> 1u)) * size;
    return vec4<f32>(p.x / viewport.x * 2.0 - 1.0, 1.0 - p.y / viewport.y * 2.0, 0.0, 1.0);
}
fn at_window(vi: u32, q: Quad) -> Out {
    var o: Out;
    o.pos = place(vi, q.rect.xy, q.rect.zw);
    o.shift = q.at.xy - q.rect.xy;
    o.colour = q.colour;
    o.constant = q.at.z;
    return o;
}
@vertex fn vs(@builtin(vertex_index) vi: u32, q: Quad) -> Out {
    return at_window(vi, q);
}
@vertex fn vs_zero(@builtin(vertex_index) vi: u32, q: Quad) -> Out {
    var o = at_window(vi, q);
    if (q.at.z > 0.5) { o.pos = vec4<f32>(-2.0, -2.0, 0.0, 1.0); }
    return o;
}
@vertex fn vs_pack(@builtin(vertex_index) vi: u32, q: Quad) -> Out {
    var o: Out;
    o.pos = place(vi, q.at.xy, q.rect.zw);
    if (q.at.z > 0.5) { o.pos = vec4<f32>(-2.0, -2.0, 0.0, 1.0); }
    o.shift = q.rect.xy - q.at.xy;
    o.colour = q.colour;
    o.constant = 0.0;
    return o;
}
@fragment fn fs(o: Out) -> @location(0) vec4<f32> {
    if (o.constant > 0.5) { return o.colour; }
    return textureLoad(held, vec2<i32>(floor(o.pos.xy + o.shift)), 0);
}
@fragment fn zero(o: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
";

/// What the kept colours depend on besides the instances: the viewport and sRGB blending.
type Key = ((u32, u32), bool);

type Px = [i64; 4];

/// The side of a cell of the map that finds instances whose writes overlap.
const CELL: i64 = 8;
/// The rows of a strip: kept parts are cut in strips this tall at most, so that they pack tightly.
const STRIP: i64 = 32;
/// A new layout of more instances than `QUICK_LAYOUT` waits until the candidates stay the same for
/// this many frames; so does freeing what no frame draws.
const STILL_FRAMES: u32 = 8;
const QUICK_LAYOUT: usize = 512;
/// Any layout waits until the candidates stay the same for this many frames: an animation that
/// changes every other frame adds nothing.
const QUICK_FRAMES: u32 = 2;
/// The kept pixels that one frame fills at most (at least one run).
const FILL_BUDGET: i64 = 128 * 1024;
/// The runs that one frame fills at most: each run is two render passes over float targets.
const FILL_RUNS: usize = 4;
/// A smaller inside of an opaque rectangle is kept in the texture with the rest of it.
const MIN_CONSTANT: i64 = 256;
const QUAD_FLOATS: usize = 12;
/// Smaller candidates keep the parts that later opaque rectangles cover.
const MIN_COVERED: i64 = 4096;
const MAX_PARTS: usize = 16;

#[derive(Default)]
pub(super) struct Replay {
    /// This frame: the window-pass instances drawn from the texture, and the slot of each.
    pub(super) at: Vec<(u32, u32)>,
    candidates: Vec<u32>,
    /// The parts of each candidate that the pass draws: `pieces[piece_at[k]..piece_at[k + 1]]`,
    /// and whether the cull cut it (drawn inside a scissor on each part) or it draws whole.
    pieces: Vec<Px>,
    piece_at: Vec<u32>,
    cut: Vec<bool>,
    /// The previous frame's candidates and their parts, and for how many frames running they and
    /// the key have been the same.
    seen: Vec<Instance>,
    seen_pieces: Vec<Px>,
    seen_piece_at: Vec<u32>,
    seen_key: Option<Key>,
    still: u32,
    held: Vec<Instance>,
    held_pieces: Vec<Px>,
    held_piece_at: Vec<u32>,
    held_cut: Vec<bool>,
    held_px: i64,
    /// This frame: the held slot of each candidate, or `u32::MAX`.
    found: Vec<u32>,
    /// This frame: the opaque fill of each plain opaque rectangle of the window's pass, by index.
    covers: Vec<(u32, Px)>,
    work: Vec<Px>,
    next: Vec<Px>,
    /// The slot of each held instance, by the hash of its bytes.
    slots: std::collections::HashMap<u64, u32>,
    key: Option<Key>,
    gpu: Option<Gpu>,
    /// The runs of the layout whose colours are in the texture, and the runs this frame fills.
    filled: AtomicUsize,
    planned: std::ops::Range<usize>,
    /// Set while this frame's planned runs wait for `fill_replay`.
    pending: AtomicBool,
    /// Kept colours draw faster than the uber shader only on an integrated adapter.
    integrated: bool,
}

struct Gpu {
    format: wgpu::TextureFormat,
    uber: wgpu::RenderPipeline,
    pipeline: wgpu::RenderPipeline,
    fill: wgpu::RenderPipeline,
    /// Writes zero over the pixels of held parts in the scratch target, before a run fills them.
    zero: wgpu::RenderPipeline,
    /// Moves the parts of a run from the scratch target into the texture.
    pack: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    texture: Option<(wgpu::Texture, wgpu::TextureView)>,
    group: Option<wgpu::BindGroup>,
    /// One quad for each strip: where it is in the window, and where it is in the texture; or for
    /// the inside of an opaque rectangle, its colour. The quads of slot `s` are
    /// `quad_at[s]..quad_at[s + 1]`.
    quads: Option<wgpu::Buffer>,
    quad_list: Vec<[f32; QUAD_FLOATS]>,
    quad_at: Vec<u32>,
    /// The parts of slot `s` kept in the texture, `kept[kept_at[s]..kept_at[s + 1]]`, and whether
    /// it fills inside a scissor on each.
    kept: Vec<Px>,
    kept_at: Vec<u32>,
    scissored: Vec<bool>,
    /// The held instances, drawn into the scratch target by slot.
    instances: Option<wgpu::Buffer>,
    scratch: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// Binds the scratch target and the texture's size for `pack`.
    pack_group: Option<wgpu::BindGroup>,
    texture_size: (u32, u32),
    /// After an append: the texture that held the rows above the new ones, and how many rows it
    /// held, copied into the new texture before its new runs fill.
    grow: std::sync::Mutex<Option<(wgpu::Texture, u32)>>,
    /// Runs of slots whose writes do not overlap, filled together.
    runs: Vec<std::ops::Range<u32>>,
    run_px: Vec<i64>,
}

fn kept_kind(i: &Instance) -> bool {
    i.params[1] == KIND_SHADOW || i.params[1] == KIND_RECT || i.params[1] == KIND_SEGMENT
}

fn reach_px(i: &Instance, target: &Px) -> Px {
    let r = super::occlusion::reach(i);
    [r[0].max(target[0]), r[1].max(target[1]), r[2].min(target[2]), r[3].min(target[3])]
}

/// The pixels the uber vertex stage's quad of a kept kind can cover, its clip aside.
fn quad_px(i: &Instance, target: &Px) -> Px {
    let grow = if i.params[1] == KIND_SHADOW { i.params[2] * 3.0 + 1.0 } else if i.params[1] == KIND_SEGMENT { 1.0 } else { 1.0 + i.params[2] * 2.0 }.max(0.0);
    let [x, y, w, h] = i.rect;
    [((x - grow).floor() as i64 - 1).max(target[0]), ((y - grow).floor() as i64 - 1).max(target[1]),
        ((x + w + grow).ceil() as i64 + 1).min(target[2]), ((y + h + grow).ceil() as i64 + 1).min(target[3])]
}

fn hash(i: &Instance) -> u64 {
    bytemuck::cast_ref::<Instance, [u32; 32]>(i).iter().fold(0xcbf2_9ce4_8422_2325u64, |h, w| (h ^ u64::from(*w)).wrapping_mul(0x0000_0100_0000_01b3))
}

fn same(a: &Instance, b: &Instance) -> bool {
    bytemuck::bytes_of(a) == bytemuck::bytes_of(b)
}

fn empty(r: &Px) -> bool {
    r[2] <= r[0] || r[3] <= r[1]
}

fn area(r: &Px) -> i64 {
    (r[2] - r[0]).max(0) * (r[3] - r[1]).max(0)
}

/// The pixels where a plain opaque rectangle without a border returns its `fill` exactly: its
/// coverage and its clip's are both exactly 1 there (the cull's opaque fill), and the uber shader
/// returns `fill * 1.0 * 1.0`.
fn constant_inside(i: &Instance, target: &Px) -> Option<Px> {
    if i.params[1] != KIND_RECT || i.params[0] != 0.0 { return None; }
    super::occlusion::opaque_fill(i).map(|o| [o[0].max(target[0]), o[1].max(target[1]), o[2].min(target[2]), o[3].min(target[3])]).filter(|o| !empty(o))
}

fn parts<'a>(pieces: &'a [Px], at: &[u32], k: usize) -> &'a [Px] {
    &pieces[at[k] as usize..at[k + 1] as usize]
}

impl Replay {
    pub(super) fn new(device: &wgpu::Device) -> Replay {
        Replay { integrated: device.adapter_info().device_type == wgpu::DeviceType::IntegratedGpu, ..Default::default() }
    }

    /// Whether this frame draws kept instances: some were picked, and their colours are in place.
    pub(super) fn active(&self) -> bool {
        !self.at.is_empty() && !self.pending.load(Ordering::Relaxed)
    }

    fn clear(&mut self) {
        self.at.clear();
        self.seen.clear();
        self.seen_pieces.clear();
        self.seen_piece_at.clear();
        self.still = 0;
    }

    /// Drops what the kept instances hold and returns its bytes; frames that stand still lay them out again.
    pub(super) fn release(&mut self) -> u64 {
        let of_texture = |t: &Option<(wgpu::Texture, wgpu::TextureView)>| t.as_ref().map_or(0, |(t, _)| u64::from(t.width()) * u64::from(t.height()) * u64::from(t.depth_or_array_layers()) * u64::from(t.format().block_copy_size(None).unwrap_or(4)));
        let bytes = self.gpu.as_ref().map_or(0, |g| of_texture(&g.texture) + of_texture(&g.scratch) + g.quads.as_ref().map_or(0, wgpu::Buffer::size) + g.instances.as_ref().map_or(0, wgpu::Buffer::size));
        self.clear();
        self.free();
        self.pending.store(false, Ordering::Relaxed);
        bytes
    }

    fn free(&mut self) {
        self.held.clear();
        self.held_pieces.clear();
        self.held_piece_at.clear();
        self.held_cut.clear();
        self.held_px = 0;
        self.slots.clear();
        self.key = None;
        *self.filled.get_mut() = 0;
        if let Some(gpu) = &mut self.gpu {
            gpu.texture = None;
            gpu.group = None;
            gpu.quads = None;
            gpu.instances = None;
            gpu.scratch = None;
            gpu.pack_group = None;
            gpu.runs.clear();
            gpu.run_px.clear();
            gpu.quad_at.clear();
            gpu.quad_list.clear();
            *gpu.grow.get_mut().unwrap() = None;
        }
    }

    /// Finds each candidate among the held instances, and picks those whose colours are in place:
    /// the steady candidates, those not held, and the held pixels this frame draws.
    fn pick(&mut self, instances: &[Instance], steady: impl Fn(usize) -> bool) -> (usize, usize, i64, usize) {
        self.at.clear();
        self.found.clear();
        let ready = self.ready();
        let (mut wanted, mut missing, mut used_px, mut matched) = (0usize, 0usize, 0i64, 0usize);
        for k in 0..self.candidates.len() {
            let slot = self.lookup(instances, k);
            self.found.push(slot.unwrap_or(u32::MAX));
            if let Some(slot) = slot {
                used_px += parts(&self.held_pieces, &self.held_piece_at, slot as usize).iter().map(area).sum::<i64>();
                matched += 1;
                if slot < ready { self.at.push((self.candidates[k], slot)); }
            }
            if steady(k) {
                wanted += 1;
                missing += usize::from(slot.is_none());
            }
        }
        (wanted, missing, used_px, matched)
    }

    fn lookup(&self, instances: &[Instance], k: usize) -> Option<u32> {
        let now = &instances[self.candidates[k] as usize];
        self.slots.get(&hash(now)).copied().filter(|&slot| same(&self.held[slot as usize], now)
            && parts(&self.held_pieces, &self.held_piece_at, slot as usize) == parts(&self.pieces, &self.piece_at, k))
    }

    /// Takes from `work` the fills of the opaque rectangles after instance `at`: whatever this
    /// frame draws there, those rectangles overwrite it.
    fn uncover(&mut self, at: u32) {
        let first = self.covers.partition_point(|(index, _)| *index <= at);
        for &(_, o) in &self.covers[first..] {
            self.next.clear();
            for p in &self.work { super::occlusion::subtract(p, &o, &mut self.next); }
            if self.next.len() > MAX_PARTS { break; }
            std::mem::swap(&mut self.work, &mut self.next);
            if self.work.is_empty() { break; }
        }
    }

    /// Holds candidate `k` in a new slot.
    fn hold(&mut self, instances: &[Instance], k: usize) {
        let i = instances[self.candidates[k] as usize];
        let slot = self.held.len() as u32;
        self.held.push(i);
        let p = parts(&self.pieces, &self.piece_at, k);
        self.held_px += p.iter().map(area).sum::<i64>();
        self.held_pieces.extend_from_slice(p);
        self.held_piece_at.push(self.held_pieces.len() as u32);
        self.held_cut.push(self.cut[k]);
        self.slots.entry(hash(&i)).or_insert(slot);
    }

    /// Picks the runs to fill this frame, after those already filled, within `FILL_BUDGET`.
    fn plan(&mut self) {
        let Some(gpu) = &self.gpu else {
            self.planned = 0..0;
            return;
        };
        let start = (*self.filled.get_mut()).min(gpu.runs.len());
        let mut end = start;
        let mut px = 0;
        while end < gpu.runs.len() && end - start < FILL_RUNS && (end == start || px + gpu.run_px[end] <= FILL_BUDGET) {
            px += gpu.run_px[end];
            end += 1;
        }
        self.planned = start..end;
        self.pending.store(start < end, Ordering::Relaxed);
    }

    /// The slots whose colours are in the texture when this frame's pass draws.
    fn ready(&self) -> u32 {
        let Some(gpu) = &self.gpu else { return 0 };
        if self.planned.end == 0 { 0 } else { gpu.runs[self.planned.end - 1].end }
    }
}

impl Renderer {
    /// Picks the window-pass shadows, rectangles and segments to draw from the kept texture this
    /// frame: outside layer scopes, not wholly hidden, and the same as in the frame before (the
    /// common start and end of the two frames' lists). The kept texture is laid out again when
    /// they are not, in their order, among the instances it holds.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn find_replay(&mut self, device: &wgpu::Device, instances: &[Instance], scopes: &[(u32, u32)], hidden: &[(u32, u32, u32)], shown: &[[u32; 4]], regions: &[super::occlusion::Region], viewport: (u32, u32), plain: bool) {
        let mut r = std::mem::take(&mut self.replay);
        r.at.clear();
        let done = r.gpu.as_ref().is_none_or(|g| r.filled.load(Ordering::Relaxed) >= g.runs.len());
        if done {
            if let Some(gpu) = &mut r.gpu {
                gpu.scratch = None;
                gpu.pack_group = None;
            }
        }
        r.pending.store(false, Ordering::Relaxed);
        r.planned = 0..0;
        if !plain || !r.integrated || self.lcd_frame || viewport.0 == 0 || viewport.1 == 0 {
            r.clear();
            self.replay = r;
            return;
        }
        let target = [0, 0, i64::from(viewport.0), i64::from(viewport.1)];
        r.candidates.clear();
        r.pieces.clear();
        r.piece_at.clear();
        r.piece_at.push(0);
        r.cut.clear();
        r.covers.clear();
        let in_scope = |at: u32| scopes.iter().take_while(|(begin, _)| *begin <= at).any(|(_, end)| at <= *end);
        for (index, i) in instances.iter().enumerate() {
            if i.params[1] != KIND_RECT || in_scope(index as u32) { continue; }
            let Some(bands) = super::occlusion::opaque_bands(i) else { continue };
            for o in bands {
                let o = [o[0].max(target[0]), o[1].max(target[1]), o[2].min(target[2]), o[3].min(target[3])];
                if area(&o) >= MIN_CONSTANT { r.covers.push((index as u32, o)); }
            }
        }
        for (index, i) in instances.iter().enumerate() {
            if !kept_kind(i) { continue; }
            let at = index as u32;
            let reach = reach_px(i, &target);
            if empty(&reach) || in_scope(at) { continue; }
            r.work.clear();
            match hidden.binary_search_by_key(&at, |h| h.0) {
                Ok(k) if hidden[k].1 == hidden[k].2 => continue,
                Ok(k) => {
                    r.work.extend(shown[hidden[k].1 as usize..hidden[k].2 as usize].iter()
                        .map(|&[x, y, w, h]| [i64::from(x), i64::from(y), i64::from(x + w), i64::from(y + h)]));
                    for region in regions.iter().filter(|g| g.runs.iter().any(|run| run.contains(&at))) {
                        let inside = [reach[0].max(region.rect[0]), reach[1].max(region.rect[1]), reach[2].min(region.rect[2]), reach[3].min(region.rect[3])];
                        if !empty(&inside) { r.work.push(inside); }
                    }
                }
                Err(_) => r.work.push(reach),
            }
            if area(&reach) >= MIN_COVERED { r.uncover(at); }
            if r.work.is_empty() { continue; }
            r.cut.push(r.work.len() != 1 || r.work[0] != reach);
            r.pieces.extend_from_slice(&r.work);
            r.piece_at.push(r.pieces.len() as u32);
            r.candidates.push(at);
        }
        let key = (viewport, self.srgb_blend);
        let n = r.candidates.len();
        let m = r.seen.len();
        let same_as_seen = |r: &Replay, k: usize, s: usize| same(&instances[r.candidates[k] as usize], &r.seen[s])
            && parts(&r.pieces, &r.piece_at, k) == parts(&r.seen_pieces, &r.seen_piece_at, s);
        let prefix = (0..n.min(m)).take_while(|&k| same_as_seen(&r, k, k)).count();
        let suffix = (1..=(n.min(m) - prefix)).take_while(|&k| same_as_seen(&r, n - k, m - k)).count();
        let steady = |k: usize| k < prefix || k >= n - suffix;
        let still_key = r.seen_key == Some(key);
        r.still = if still_key && prefix == n && n == m { r.still.saturating_add(1) } else { 0 };
        r.seen_key = Some(key);
        r.seen.clear();
        r.seen.extend(r.candidates.iter().map(|&at| instances[at as usize]));
        r.seen_pieces.clear();
        r.seen_pieces.extend_from_slice(&r.pieces);
        r.seen_piece_at.clear();
        r.seen_piece_at.extend_from_slice(&r.piece_at);
        if r.gpu.as_ref().is_some_and(|g| g.uber != self.pipeline || g.format != self.format) {
            r.free();
            r.gpu = None;
        }
        let usable = r.key == Some(key) && r.gpu.as_ref().is_some_and(|g| g.texture.is_some());
        if usable { r.plan(); }
        let (wanted, missing, used_px, matched) = if usable { r.pick(instances, steady) } else { (n, n, 0, 0) };
        let wanted = if usable { wanted } else { (0..n).filter(|&k| steady(k)).count() };
        let still = r.still;
        let settled = still_key && still >= STILL_FRAMES;
        let quick = |count: usize| still_key && still >= QUICK_FRAMES && (count <= QUICK_LAYOUT || still >= STILL_FRAMES);
        let mut from = None;
        if usable && used_px == 0 && wanted == 0 && settled {
            r.at.clear();
            r.free();
        } else if (!usable && wanted > 0 && quick(wanted)) || (usable && settled && ((r.held_px - used_px) * 4 > r.held_px || r.held.len() > 2 * matched)) {
            let keep: Vec<usize> = (0..n).filter(|&k| steady(k) || (usable && r.found[k] != u32::MAX)).collect();
            r.at.clear();
            r.free();
            r.held_piece_at.push(0);
            for k in keep { r.hold(instances, k); }
            from = Some(0);
        } else if usable && missing > 0 && quick(missing) {
            let base = r.held.len();
            for k in 0..n {
                if steady(k) && r.found[k] == u32::MAX && r.lookup(instances, k).is_none() { r.hold(instances, k); }
            }
            from = Some(base);
        }
        if let Some(from) = from {
            if self.lay_out_replay(device, &mut r, &target, viewport, from) {
                r.key = Some(key);
                r.plan();
                r.pick(instances, steady);
            } else {
                r.at.clear();
                r.free();
            }
        }
        if r.gpu.as_ref().is_none_or(|g| g.texture.is_none()) {
            r.pending.store(false, Ordering::Relaxed);
            r.planned = 0..0;
        }
        if r.pending.load(Ordering::Relaxed) {
            self.make_replay_scratch(device, &mut r, viewport);
        }
        self.replay = r;
    }

    /// Places the held parts in a new kept texture: each is cut in strips of `STRIP` rows, and the
    /// strips are packed in shelves by height. Slots whose writes into the scratch target do not
    /// overlap form runs that fill together. False when the texture would be too large.
    fn lay_out_replay(&self, device: &wgpu::Device, r: &mut Replay, target: &Px, viewport: (u32, u32), from: usize) -> bool {
        let gpu = r.gpu.get_or_insert_with(|| self.replay_gpu(device));
        if from == 0 {
            gpu.runs.clear();
            gpu.run_px.clear();
            gpu.quad_at.clear();
            gpu.quad_list.clear();
            gpu.kept.clear();
            gpu.kept_at.clear();
            gpu.kept_at.push(0);
            gpu.scissored.clear();
        } else {
            gpu.quad_at.pop();
        }
        let first_quad = gpu.quad_list.len();
        let (columns, rows) = ((target[2] + CELL - 1) / CELL, (target[3] + CELL - 1) / CELL);
        let mut used = vec![false; (columns * rows) as usize];
        let mut touched: Vec<usize> = Vec::new();
        let cells = |q: &Px| {
            let (x0, y0, x1, y1) = (q[0] / CELL, q[1] / CELL, (q[2] - 1) / CELL, (q[3] - 1) / CELL);
            (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (y * columns + x) as usize))
        };
        let mut quads = std::mem::take(&mut gpu.quad_list);
        let mut run_start = from;
        let mut run_px = 0i64;
        for slot in from..r.held.len() {
            let i = &r.held[slot];
            let pieces = parts(&r.held_pieces, &r.held_piece_at, slot);
            gpu.quad_at.push(quads.len() as u32);
            let inside = constant_inside(i, target);
            let first = gpu.kept.len();
            for p in pieces {
                let c = inside.map(|o| [p[0].max(o[0]), p[1].max(o[1]), p[2].min(o[2]), p[3].min(o[3])]).filter(|c| area(c) >= MIN_CONSTANT);
                let Some(c) = c else {
                    gpu.kept.push(*p);
                    continue;
                };
                quads.push([c[0] as f32, c[1] as f32, (c[2] - c[0]) as f32, (c[3] - c[1]) as f32, 0.0, 0.0, 1.0, 0.0, i.fill[0], i.fill[1], i.fill[2], i.fill[3]]);
                super::occlusion::subtract(p, &c, &mut gpu.kept);
            }
            let scissored = r.held_cut[slot] || gpu.kept[first..] != *pieces;
            gpu.kept_at.push(gpu.kept.len() as u32);
            gpu.scissored.push(scissored);
            let kept = &gpu.kept[first..];
            let whole = [quad_px(i, target)];
            let writes: &[Px] = if scissored { kept } else { &whole };
            let px = kept.iter().map(area).sum::<i64>();
            let overlaps = writes.iter().filter(|w| !empty(w)).any(|w| cells(w).any(|c| used[c]));
            if slot > run_start && (overlaps || run_px + px > FILL_BUDGET) {
                gpu.runs.push(run_start as u32..slot as u32);
                gpu.run_px.push(run_px);
                touched.drain(..).for_each(|c| used[c] = false);
                run_start = slot;
                run_px = 0;
            }
            for w in writes.iter().filter(|w| !empty(w)) {
                for c in cells(w) {
                    if !used[c] { touched.push(c); }
                    used[c] = true;
                }
            }
            run_px += px;
            for p in kept {
                let mut y = p[1];
                while y < p[3] {
                    let h = STRIP.min(p[3] - y);
                    quads.push([p[0] as f32, y as f32, (p[2] - p[0]) as f32, h as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
                    y += h;
                }
            }
        }
        gpu.quad_at.push(quads.len() as u32);
        gpu.runs.push(run_start as u32..r.held.len() as u32);
        gpu.run_px.push(run_px);
        let width = viewport.0 as f32;
        let mut order: Vec<usize> = (first_quad..quads.len()).filter(|&q| quads[q][6] == 0.0).collect();
        order.sort_unstable_by(|&a, &b| quads[b][3].total_cmp(&quads[a][3]).then(quads[b][2].total_cmp(&quads[a][2])));
        let base = if from == 0 { 0 } else { gpu.texture_size.1 };
        let (mut x, mut y, mut row) = (0.0f32, base as f32, 0.0f32);
        for q in order {
            let [_, _, w, h, ..] = quads[q];
            if x + w > width { (x, y, row) = (0.0, y + row, 0.0); }
            quads[q][4] = x;
            quads[q][5] = y;
            x += w;
            row = row.max(h);
        }
        let height = ((y + row) as u32).max(base).max(1);
        if height > device.limits().max_texture_dimension_2d {
            gpu.quad_list = quads;
            return false;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept instances"),
            size: wgpu::Extent3d { width: viewport.0, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HELD_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let size = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept instances viewport"),
            contents: bytemuck::cast_slice(&[viewport.0 as f32, viewport.1 as f32, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = texture.create_view(&Default::default());
        gpu.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept instances"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: size.as_entire_binding() },
            ],
        }));
        gpu.quads = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept instance quads"),
            contents: bytemuck::cast_slice(&quads),
            usage: wgpu::BufferUsages::VERTEX,
        }));
        gpu.instances = Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept instance bytes"),
            contents: bytemuck::cast_slice(&r.held),
            usage: wgpu::BufferUsages::VERTEX,
        }));
        gpu.quad_list = quads;
        let old = gpu.texture.take();
        let grow = gpu.grow.get_mut().unwrap();
        match old {
            Some((old, _)) if from > 0 && base > 0 => {
                if grow.is_none() { *grow = Some((old, base)); }
            }
            _ => *grow = None,
        }
        gpu.texture_size = (viewport.0, height);
        gpu.texture = Some((texture, view));
        gpu.pack_group = None;
        true
    }

    fn make_replay_scratch(&self, device: &wgpu::Device, r: &mut Replay, viewport: (u32, u32)) {
        let Some(gpu) = &mut r.gpu else { return };
        let size = wgpu::Extent3d { width: viewport.0, height: viewport.1, depth_or_array_layers: 1 };
        if gpu.scratch.as_ref().is_some_and(|(t, _)| t.size() == size) && gpu.pack_group.is_some() { return; }
        if gpu.scratch.as_ref().is_none_or(|(t, _)| t.size() != size) {
            let scratch = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept instance fill"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HELD_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = scratch.create_view(&Default::default());
            gpu.scratch = Some((scratch, view));
        }
        let Some((_, view)) = &gpu.scratch else { return };
        let (w, h) = gpu.texture_size;
        let texture_size = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("kept instances texture size"),
            contents: bytemuck::cast_slice(&[w as f32, h as f32, 0.0, 0.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept instance fill"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: texture_size.as_entire_binding() },
            ],
        });
        gpu.pack_group = Some(group);
    }

    fn replay_gpu(&self, device: &wgpu::Device) -> Gpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("kept instances"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kept instances"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, count: None,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false } },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::VERTEX, count: None,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None } },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("kept instances"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let quad_pipeline = |vertex: &str, fragment: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kept instances"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: (QUAD_FLOATS * 4) as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
                })],
            },
            primitive: metallib::uber_primitive(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pipeline = quad_pipeline("vs", "fs", self.format, Some(Blend::SourceOver.state()));
        let zero = quad_pipeline("vs_zero", "zero", HELD_FORMAT, None);
        let pack = quad_pipeline("vs_pack", "fs", HELD_FORMAT, None);
        let fill = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kept instance fill"),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.shader.vertex,
                entry_point: Some(self.vertex_entry),
                compilation_options: Default::default(),
                buffers: &[Some(metallib::uber_vertex_layout())],
            },
            primitive: metallib::uber_primitive(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader.fragment,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: HELD_FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Gpu { format: self.format, uber: self.pipeline.clone(), pipeline, fill, zero, pack, layout, texture: None, group: None, quads: None,
            quad_list: Vec::new(), grow: std::sync::Mutex::new(None), quad_at: Vec::new(), kept: Vec::new(), kept_at: Vec::new(), scissored: Vec::new(), instances: None, scratch: None, pack_group: None, texture_size: (0, 0), runs: Vec::new(), run_px: Vec::new() }
    }

    /// Fills this frame's planned runs: each run's held instances draw into the scratch target
    /// over zeros, on the parts the pass draws, and its strips move into the kept texture.
    pub(super) fn fill_replay(&self, encoder: &mut wgpu::CommandEncoder) {
        let r = &self.replay;
        if !r.pending.swap(false, Ordering::Relaxed) { return; }
        let Some(gpu) = &r.gpu else { return };
        let (Some((_, texture)), Some((_, scratch)), Some(scratch_group), Some(group), Some(quads), Some(held)) =
            (&gpu.texture, &gpu.scratch, &gpu.pack_group, &gpu.group, &gpu.quads, &gpu.instances) else { return };
        let pass_on = |encoder: &'_ mut wgpu::CommandEncoder, view: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>| {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kept instance fill"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            }).forget_lifetime()
        };
        let size = scratch.texture().size();
        if let Some((old, rows)) = gpu.grow.lock().unwrap().take() {
            let (width, _) = gpu.texture_size;
            let at = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All };
            if let Some((new, _)) = &gpu.texture {
                encoder.copy_texture_to_texture(at(&old), at(new), wgpu::Extent3d { width, height: rows, depth_or_array_layers: 1 });
            }
        }
        for run in r.planned.clone() {
            let slots = gpu.runs[run].clone();
            let strips = gpu.quad_at[slots.start as usize]..gpu.quad_at[slots.end as usize];
            {
                let mut pass = pass_on(encoder, scratch, wgpu::LoadOp::Load);
                pass.set_pipeline(&gpu.zero);
                pass.set_bind_group(0, group, &[]);
                pass.set_vertex_buffer(0, quads.slice(..));
                pass.draw(0..4, strips.clone());
                pass.set_pipeline(&gpu.fill);
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, held.slice(..));
                let mut slot = slots.start;
                while slot < slots.end {
                    if gpu.scissored[slot as usize] {
                        for p in parts(&gpu.kept, &gpu.kept_at, slot as usize) {
                            pass.set_scissor_rect(p[0] as u32, p[1] as u32, (p[2] - p[0]) as u32, (p[3] - p[1]) as u32);
                            pass.draw(0..4, slot..slot + 1);
                        }
                        pass.set_scissor_rect(0, 0, size.width, size.height);
                        slot += 1;
                        continue;
                    }
                    let start = slot;
                    while slot < slots.end && !gpu.scissored[slot as usize] { slot += 1; }
                    pass.draw(0..4, start..slot);
                }
            }
            let load = if run == 0 { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) } else { wgpu::LoadOp::Load };
            let mut pass = pass_on(encoder, texture, load);
            pass.set_pipeline(&gpu.pack);
            pass.set_bind_group(0, scratch_group, &[]);
            pass.set_vertex_buffer(0, quads.slice(..));
            pass.draw(0..4, strips);
        }
        r.filled.store(r.planned.end, Ordering::Relaxed);
    }

    /// Draws held instances `slots` from the kept texture.
    pub(super) fn draw_replayed(&self, pass: &mut wgpu::RenderPass<'_>, slots: std::ops::Range<u32>) {
        let Some(gpu) = &self.replay.gpu else { return };
        let (Some(group), Some(quads)) = (&gpu.group, &gpu.quads) else { return };
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, quads.slice(..));
        pass.draw(0..4, gpu.quad_at[slots.start as usize]..gpu.quad_at[slots.end as usize]);
    }
}
