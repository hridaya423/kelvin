//! Instances of the window's own pass that later opaque ones hide. A rectangle filled with an
//! opaque colour, and an effect slot whose compositor declared it opaque
//! (`Renderer::set_opaque_effects`), overwrite every pixel they cover whatever lies under them, so
//! an earlier instance draws nothing that shows there. `prepare` finds the large instances that
//! such later ones cover; the pass skips each one that is wholly covered, and draws the others
//! inside a scissor on the part that can show. The instances themselves stay as uploaded, and
//! every pixel that shows meets the same instances in the same order as in a whole draw, so the
//! frame is the same.
//!
//! With `keep_opaque_regions`, the inside of a large opaque rectangle is kept from frame to frame
//! in a texture of the renderer's own: the rectangle and every later instance that reaches its
//! inside are drawn there, inside a scissor, only when one of them changed (or the glyph atlas or
//! the target did), and the inside is copied into the target after the pass. The same pipeline
//! draws the same instances over the same opaque fill, so the copy is what the pass would draw.
//! When only a run of plain instances in the middle changed, the scissor is the pixels that the
//! old and the new run reach: every pixel inside it meets the same instances in the same order.

use super::*;

/// Smaller instances are drawn as they are: what culling saves on them is less than it costs.
const MIN_PIXELS: i64 = 16 * 1024;
/// The occluders kept, the largest ones.
const MAX_OCCLUDERS: usize = 16;
/// The pieces a rectangle may break into while occluders are taken out of it.
const MAX_PIECES: usize = 16;
/// The scissored draws of one instance at most; past them it draws inside one scissor around
/// all of its pieces.
const MAX_DRAWS: usize = 8;
/// A kept region is at least this large, and there are at most `MAX_KEPT` of them.
const MIN_KEPT: i64 = 32 * 1024;
const MAX_KEPT: usize = 4;

type Px = [i64; 4];

fn area(r: &Px) -> i64 { (r[2] - r[0]).max(0) * (r[3] - r[1]).max(0) }

fn empty(r: &Px) -> bool { r[2] <= r[0] || r[3] <= r[1] }

fn meet(a: &Px, b: &Px) -> Px { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])] }

/// `r` without `o`, as up to four rectangles.
pub(super) fn subtract(r: &Px, o: &Px, out: &mut Vec<Px>) {
    let m = meet(r, o);
    if empty(&m) {
        out.push(*r);
        return;
    }
    let pieces = [
        [r[0], r[1], r[2], m[1]],
        [r[0], m[3], r[2], r[3]],
        [r[0], m[1], m[0], m[3]],
        [m[2], m[1], r[2], m[3]],
    ];
    out.extend(pieces.into_iter().filter(|p| !empty(p)));
}

/// The pixels an instance can change: its quad as the vertex shader grows it, inside its clip
/// (a clip edge lets half a pixel through), as whole pixels.
pub(super) fn reach(i: &Instance) -> Px {
    let kind = i.params[1];
    let grow = if kind > 0.5 && kind < 1.5 {
        i.params[2] * 3.0 + 1.0
    } else if kind > 1.5 && kind < 2.5 {
        0.0
    } else if (kind > 2.5 && kind < 3.5) || (kind > 4.5 && kind < 9.5) {
        1.0
    } else {
        1.0 + i.params[2] * 2.0
    }
    .max(0.0);
    let [x, y, w, h] = i.rect;
    if kind > 7.5 && kind < 8.5 && i.border[1] != 0.0 {
        let [px, py] = [i.border[2], i.border[3]];
        let far = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].iter().fold(0.0f32, |m, (cx, cy)| m.max(((cx - px).powi(2) + (cy - py).powi(2)).sqrt())) + grow;
        return [(px - far).floor() as i64, (py - far).floor() as i64, (px + far).ceil() as i64, (py + far).ceil() as i64];
    }
    let x0 = (x - grow).max(i.clip[0] - 0.5);
    let y0 = (y - grow).max(i.clip[1] - 0.5);
    let x1 = (x + w + grow).min(i.clip[2] + 0.5);
    let y1 = (y + h + grow).min(i.clip[3] + 0.5);
    [x0.floor() as i64, y0.floor() as i64, x1.ceil() as i64, y1.ceil() as i64]
}

/// The pixels a rectangle fills with its opaque colour at full coverage: inside its border and
/// its corners' reach, and inside its clip and the clip's corners, with a margin of a pixel that
/// keeps interpolation error out. A band window (negative `uv.z`) draws only part of its
/// rectangle; a faded clip edge lets the pixels under it through.
pub(super) fn opaque_fill(i: &Instance) -> Option<Px> {
    opaque_bands(i).map(|[wide, tall]| meet(&wide, &tall))
}

/// The two bands of a rounded rectangle's opaque fill: the wide one leaves out the corners'
/// reach at the top and bottom, the tall one at the left and right. Away from a corner, the
/// distance to the shape (and to a rounded clip) is the distance to the nearer straight edge.
pub(super) fn opaque_bands(i: &Instance) -> Option<[Px; 2]> {
    let plain = i.params[1] == KIND_RECT && i.fill[3] == 1.0 && i.fade[..3] == [0; 3] && i.uv[2] >= 0.0;
    if !plain { return None; }
    let clip_corner = if i.fade[3] == 0 { 0.0 } else { super::unpack_clip_radii(i.fade[3]).iter().fold(0.0f32, |m, r| m.max(corner_extent(*r))) };
    let border = if i.params[0] > 0.0 { i.uv.iter().fold(i.params[0], |m, w| m.max(*w)) } else { 0.0 };
    let edge = i.params[2].max(0.5) + border + 1.0;
    let corner = i.radii.iter().fold(0.0f32, |m, r| m.max(corner_extent(*r))) + edge;
    let [x, y, w, h] = i.rect;
    let band = |across: f32, along: f32, clip_across: f32, clip_along: f32| {
        let x0 = (x + across).max(i.clip[0] + clip_across);
        let y0 = (y + along).max(i.clip[1] + clip_along);
        let x1 = (x + w - across).min(i.clip[2] - clip_across);
        let y1 = (y + h - along).min(i.clip[3] - clip_along);
        [(x0 - 0.5).ceil() as i64, (y0 - 0.5).ceil() as i64, (x1 - 0.5).floor() as i64 + 1, (y1 - 0.5).floor() as i64 + 1]
    };
    Some([band(edge, corner, 1.5, clip_corner + 1.5), band(corner, edge, clip_corner + 1.5, 1.5)])
}

/// The pixels a declared opaque effect slot fills: whole pixels of its rectangle, inside the
/// scissor its hook draws in.
fn opaque_effect(i: &Instance) -> Px {
    let [x, y, w, h] = i.rect;
    let c = i.clip;
    meet(&[x.ceil() as i64, y.ceil() as i64, (x + w).floor() as i64, (y + h).floor() as i64],
        &[c[0].floor() as i64, c[1].floor() as i64, c[2].ceil() as i64, c[3].ceil() as i64])
}

/// What `find_hidden` found, and the lists it reuses from frame to frame.
#[derive(Default)]
pub(super) struct Occlusion {
    /// Marks of the effect slots whose compositor draws them opaque (`set_opaque_effects`).
    opaque_effects: Vec<u32>,
    keep: bool,
    /// By index, the instances left out (no scissor) or drawn once inside each of the scissors
    /// `shown[start..end]` on the parts that show.
    pub(super) hidden: Vec<(u32, u32, u32)>,
    shown: Vec<[u32; 4]>,
    /// This frame's kept regions.
    regions: Vec<Region>,
    /// What the kept texture holds.
    kept: std::sync::Mutex<Kept>,
    last_key: Option<Key>,
    /// Set while the kept regions draw: every instance of their runs draws, none is hidden.
    pub(super) whole: std::sync::atomic::AtomicBool,
    scopes: Vec<(u32, u32)>,
    occluders: Vec<Px>,
    pieces: Vec<Px>,
    next: Vec<Px>,
    spare_runs: Vec<Vec<std::ops::Range<u32>>>,
}

/// The kept texture, and for each region it holds, the instances it is drawn with. `pending` is
/// set while `prepare` recorded instances that `draw_kept` has not drawn yet.
#[derive(Default)]
struct Kept {
    texture: Option<(wgpu::Texture, wgpu::TextureView)>,
    held: Vec<(Px, Vec<Instance>)>,
    pending: bool,
}

/// The inside of an opaque rectangle, the runs of instances that draw there (the rectangle and
/// each later instance that reaches it), and the pixels of it that the kept texture lacks.
pub(super) struct Region {
    pub(super) rect: Px,
    pub(super) runs: Vec<std::ops::Range<u32>>,
    damage: Option<Px>,
}

/// What else the kept pixels depend on: the viewport, sRGB blending, byte sources and LCD text.
type Key = ((u32, u32), bool, bool, bool);

impl Renderer {
    /// Effect slots (by mark) whose compositor draws every pixel of the slot's rectangle, whole
    /// pixels inside its clip, with full alpha. Instances under them that nothing else shows are
    /// left out of the window's pass from the next `prepare` on.
    pub fn set_opaque_effects(&mut self, marks: impl IntoIterator<Item = u32>) {
        self.occlusion.opaque_effects.clear();
        self.occlusion.opaque_effects.extend(marks);
    }

    /// Keeps the inside of large opaque rectangles between frames (see the module). Only for a
    /// renderer drawn with `draw_with` or `draw_with_backdrop`, which copy the kept regions in.
    pub fn keep_opaque_regions(&mut self, keep: bool) {
        self.occlusion.keep = keep;
    }

    /// The window's pass leaves out, or scissors, the instances that later opaque ones cover.
    pub(super) fn find_hidden(&mut self, device: &wgpu::Device, instances: &[Instance], viewport: (u32, u32), atlas_moved: bool, byte_source: bool) {
        let mut o = std::mem::take(&mut self.occlusion);
        o.hidden.clear();
        o.shown.clear();
        o.occluders.clear();
        o.spare_runs.extend(o.regions.drain(..).map(|mut r| {
            r.runs.clear();
            r.runs
        }));
        if self.springs.is_none() && !self.backdrop_used && self.surfaces.as_ref().is_none_or(|s| s.draws_nothing()) {
            self.layer_scopes(&mut o.scopes);
            let target = [0, 0, viewport.0 as i64, viewport.1 as i64];
            if o.keep {
                o.find_regions(instances, target, (viewport, self.srgb_blend, byte_source, self.lcd_frame), atlas_moved);
                o.make_texture(device, viewport, self.format);
            }
            o.find(instances, target);
        }
        let plain = o.keep && self.springs.is_none() && !self.backdrop_used && !byte_source && self.surfaces.as_ref().is_none_or(|s| s.draws_nothing());
        self.find_replay(device, instances, &o.scopes, &o.hidden, &o.shown, &o.regions, viewport, plain);
        self.occlusion = o;
    }

    /// Draws `range` of the window's pass, leaving out what `find_hidden` found hidden.
    pub(super) fn draw_shown(&self, pass: &mut ActivePass<'_, '_>, format: wgpu::TextureFormat, range: std::ops::Range<u32>) {
        let Occlusion { hidden, shown, .. } = &self.occlusion;
        let first = hidden.partition_point(|(at, _, _)| *at < range.start);
        let mut cursor = range.start;
        let size = self.target_frame(None).1;
        for &(at, start, end) in hidden[first..].iter().take_while(|(at, _, _)| *at < range.end) {
            self.draw_batches(pass, format, cursor..at, None);
            cursor = at + 1;
            let outer = pass.scissor();
            let [ox, oy, ow, oh] = outer.unwrap_or([0, 0, size[0], size[1]]);
            for &[x, y, w, h] in &shown[start as usize..end as usize] {
                let (x0, y0) = (x.max(ox), y.max(oy));
                let (x1, y1) = ((x + w).min(ox + ow), (y + h).min(oy + oh));
                if x1 <= x0 || y1 <= y0 { continue; }
                pass.set_scissor(Some([x0, y0, x1 - x0, y1 - y0]), size);
                self.draw_batches(pass, format, at..at + 1, None);
            }
            if start < end { pass.set_scissor(outer, size); }
        }
        self.draw_batches(pass, format, cursor..range.end, None);
    }

    /// After the pass: draws the kept regions whose instances changed into the kept texture, and
    /// copies every kept region into `view`. A target that can't be copied into gets the
    /// regions' instances drawn into it directly.
    pub(super) fn draw_kept(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, format: wgpu::TextureFormat) {
        let regions = &self.occlusion.regions;
        if regions.is_empty() { return; }
        let target = view.texture();
        let mut kept = self.occlusion.kept.lock().unwrap();
        kept.pending = false;
        let copyable = target.usage().contains(wgpu::TextureUsages::COPY_DST) && format == self.format
            && target.format().remove_srgb_suffix() == self.format.remove_srgb_suffix();
        let Some((texture, kept_view)) = kept.texture.as_ref().filter(|(t, _)| copyable && t.size() == target.size()) else {
            self.draw_regions(encoder, view, format, regions.iter().map(|r| (r.rect, r)));
            kept.held.clear();
            return;
        };
        if regions.iter().any(|r| r.damage.is_some()) {
            self.draw_regions(encoder, kept_view, format, regions.iter().filter_map(|r| r.damage.map(|d| (d, r))));
        }
        for r in regions {
            let [x0, y0, x1, y1] = r.rect.map(|v| v as u32);
            let origin = wgpu::Origin3d { x: x0, y: y0, z: 0 };
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyTextureInfo { texture: &target, mip_level: 0, origin, aspect: wgpu::TextureAspect::All },
                wgpu::Extent3d { width: x1 - x0, height: y1 - y0, depth_or_array_layers: 1 },
            );
        }
    }

    fn draw_regions<'r>(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, format: wgpu::TextureFormat, regions: impl Iterator<Item = (Px, &'r Region)>) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kept regions"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let size = self.target_frame(None).1;
        self.occlusion.whole.store(true, std::sync::atomic::Ordering::Relaxed);
        for (scissor, r) in regions {
            let [x0, y0, x1, y1] = scissor.map(|v| v as u32);
            let mut active = ActivePass::borrowed_within(&mut pass, [x0, y0, x1 - x0, y1 - y0]);
            active.set_scissor(None, size);
            for run in &r.runs {
                self.draw_layer_range(&mut active, format, run.clone(), None, &mut |_, _| {});
            }
        }
        self.occlusion.whole.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

fn same(a: &Instance, b: &Instance) -> bool {
    bytemuck::bytes_of(a) == bytemuck::bytes_of(b)
}

/// Records the instances of region `rect` as the kept texture will hold them, and returns the
/// pixels to draw again: none when nothing changed, the whole region when its rectangle or a
/// layer scope changed, else the pixels that the changed run reached before and reaches now.
fn hold(held: &mut Vec<(Px, Vec<Instance>)>, rect: Px, runs: &[std::ops::Range<u32>], instances: &[Instance]) -> Option<Px> {
    let new = || runs.iter().flat_map(|r| instances[r.start as usize..r.end as usize].iter());
    let count = runs.iter().map(|r| r.len()).sum::<usize>();
    let Some(at) = held.iter().position(|(r, _)| *r == rect) else {
        held.push((rect, new().copied().collect()));
        return Some(rect);
    };
    let old = &mut held[at].1;
    let prefix = new().zip(old.iter()).take_while(|(a, b)| same(a, b)).count();
    if prefix == count && prefix == old.len() { return None; }
    let most = count.min(old.len()) - prefix;
    let suffix = runs.iter().rev().flat_map(|r| instances[r.start as usize..r.end as usize].iter().rev())
        .zip(old.iter().rev()).take(most).take_while(|(a, b)| same(a, b)).count();
    let depth = old[..prefix].iter().fold(0i32, |d, i| d + i32::from(i.params[1] == KIND_LAYER) - i32::from(i.params[1] == KIND_LAYER_END));
    let mut whole = prefix == 0 || depth != 0;
    let mut around: Option<Px> = None;
    let mut widen = |i: &Instance| {
        whole |= i.params[1] == KIND_LAYER || i.params[1] == KIND_LAYER_END;
        let r = reach(i);
        around = Some(around.map_or(r, |a| [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])]));
    };
    old[prefix..old.len() - suffix].iter().for_each(&mut widen);
    new().skip(prefix).take(count - suffix - prefix).for_each(&mut widen);
    old.clear();
    old.extend(new().copied());
    if whole { return Some(rect); }
    around.map(|a| meet(&a, &rect)).filter(|a| !empty(a))
}

fn in_scope(scopes: &[(u32, u32)], at: u32) -> bool {
    scopes.iter().take_while(|(begin, _)| *begin <= at).any(|(_, end)| at <= *end)
}

impl Occlusion {
    /// Drops the kept texture and returns its bytes; the next frame makes it and draws every region.
    pub(super) fn release(&mut self) -> u64 {
        let kept = self.kept.get_mut().unwrap();
        let bytes = kept.texture.take().map_or(0, |(t, _)| u64::from(t.width()) * u64::from(t.height()) * 4);
        kept.held.clear();
        kept.pending = false;
        self.last_key = None;
        bytes
    }

    fn make_texture(&mut self, device: &wgpu::Device, viewport: (u32, u32), format: wgpu::TextureFormat) {
        let kept = self.kept.get_mut().unwrap();
        let size = wgpu::Extent3d { width: viewport.0.max(1), height: viewport.1.max(1), depth_or_array_layers: 1 };
        if self.regions.is_empty() || kept.texture.as_ref().is_some_and(|(t, _)| t.size() == size && t.format() == format) { return; }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kept regions"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        kept.texture = Some((texture, view));
        kept.pending = true;
        for r in &mut self.regions { r.damage = Some(r.rect); }
    }

    /// The insides of large opaque rectangles of the window's pass that only plain instances and
    /// whole layer scopes without images reach after them, and whether the kept texture holds
    /// each one as this frame draws it.
    fn find_regions(&mut self, instances: &[Instance], target: Px, key: Key, atlas_moved: bool) {
        let kept = self.kept.get_mut().unwrap();
        if self.last_key != Some(key) || atlas_moved || kept.pending {
            kept.held.clear();
        }
        self.last_key = Some(key);
        for (index, i) in instances.iter().enumerate() {
            if self.regions.len() == MAX_KEPT { break; }
            let at = index as u32;
            if in_scope(&self.scopes, at) { continue; }
            let Some(rect) = opaque_fill(i).map(|r| meet(&r, &target)).filter(|r| area(r) >= MIN_KEPT) else { continue };
            if self.regions.iter().any(|r| !empty(&meet(&r.rect, &rect))) { continue; }
            let mut runs = self.spare_runs.pop().unwrap_or_default();
            runs.push(at..at + 1);
            let mut plain = true;
            let mut later = at + 1;
            while (later as usize) < instances.len() {
                let l = &instances[later as usize];
                let kind = l.params[1];
                let scope = (kind > 7.5 && kind < 8.5).then(|| self.scopes.iter().find(|(begin, _)| *begin == later).map(|s| s.1)).flatten();
                let last = scope.unwrap_or(later);
                if empty(&meet(&reach(l), &rect)) {
                    later = last + 1;
                    continue;
                }
                let members = &instances[later as usize..=last as usize];
                let turned = kind == KIND_GLYPH && l.params[0] != 0.0;
                let effect = members.iter().any(|m| m.params[1] > 11.5 || (m.params[1] > 6.5 && m.params[1] < 7.5));
                let drawn_plainly = scope.is_some() || kind < 6.5 || (kind > 9.5 && kind < 11.5);
                if turned || effect || !drawn_plainly {
                    plain = false;
                    break;
                }
                match runs.last_mut() {
                    Some(run) if run.end == later => run.end = last + 1,
                    _ => runs.push(later..last + 1),
                }
                later = last + 1;
            }
            if !plain {
                runs.clear();
                self.spare_runs.push(runs);
                continue;
            }
            let damage = hold(&mut kept.held, rect, &runs, instances);
            self.regions.push(Region { rect, runs, damage });
        }
        kept.held.retain(|(rect, _)| self.regions.iter().any(|r| r.rect == *rect));
        kept.pending = self.regions.iter().any(|r| r.damage.is_some());
    }

    fn find(&mut self, instances: &[Instance], target: Px) {
        self.occluders.extend(self.regions.iter().map(|r| r.rect));
        for index in (0..instances.len()).rev() {
            let at = index as u32;
            if in_scope(&self.scopes, at) { continue; }
            let i = &instances[index];
            let kind = i.params[1];
            let cullable = kind < 7.5 || (kind > 9.5 && kind < 11.5);
            let turned = kind == KIND_GLYPH && i.params[0] != 0.0;
            if cullable && !turned && !self.occluders.is_empty() {
                let reach = meet(&reach(i), &target);
                if self.regions.iter().any(|r| meet(&reach, &r.rect) == reach) {
                    let start = self.shown.len() as u32;
                    self.hidden.push((at, start, start));
                } else {
                    self.cull(at, reach);
                }
            }
            let opaque = if kind == KIND_EFFECT {
                self.opaque_effects.contains(&super::effect_mark(i)).then(|| [opaque_effect(i); 2])
            } else {
                opaque_bands(i)
            };
            let large = opaque.into_iter().flatten().map(|o| meet(&o, &target)).filter(|o| area(o) >= MIN_PIXELS);
            let before = self.occluders.len();
            self.occluders.extend(large);
            if self.occluders.len() > before {
                self.occluders.sort_unstable_by_key(|o| std::cmp::Reverse(area(o)));
                self.occluders.dedup();
                self.occluders.truncate(MAX_OCCLUDERS);
            }
        }
        self.hidden.reverse();
    }

    /// Records instance `at` as hidden, or scissored to what shows of `reach`, when the
    /// occluders cover all of it or a quarter or more.
    fn cull(&mut self, at: u32, reach: Px) {
        if area(&reach) < MIN_PIXELS { return; }
        self.pieces.clear();
        self.pieces.push(reach);
        for o in &self.occluders {
            self.next.clear();
            for p in &self.pieces { subtract(p, o, &mut self.next); }
            std::mem::swap(&mut self.pieces, &mut self.next);
            if self.pieces.is_empty() || self.pieces.len() > MAX_PIECES { break; }
        }
        let Some(first) = self.pieces.first() else {
            let start = self.shown.len() as u32;
            self.hidden.push((at, start, start));
            return;
        };
        if self.pieces.len() > MAX_PIECES { return; }
        let around = self.pieces.iter().fold(*first, |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[2]), a[3].max(p[3])]);
        let parts: &[Px] = if self.pieces.len() <= MAX_DRAWS { &self.pieces } else { std::slice::from_ref(&around) };
        if parts.iter().map(area).sum::<i64>() * 4 > area(&reach) * 3 { return; }
        let start = self.shown.len() as u32;
        self.shown.extend(parts.iter().map(|p| [p[0] as u32, p[1] as u32, (p[2] - p[0]) as u32, (p[3] - p[1]) as u32]));
        self.hidden.push((at, start, self.shown.len() as u32));
    }
}
