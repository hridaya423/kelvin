//! Instances of the window's own pass that later opaque ones hide. A rectangle filled with an
//! opaque colour, and an effect slot whose compositor declared it opaque
//! (`Renderer::set_opaque_effects`), overwrite every pixel they cover whatever lies under them, so
//! an earlier instance draws nothing that shows there. `prepare` finds the large instances that
//! such later ones cover; the pass skips each one that is wholly covered, and draws the others
//! inside a scissor on the part that can show. The instances themselves stay as uploaded, and
//! every pixel that shows meets the same instances in the same order as in a whole draw, so the
//! frame is the same.

use super::*;

/// Smaller instances are drawn as they are: what culling saves on them is less than it costs.
const MIN_PIXELS: i64 = 16 * 1024;
/// The occluders kept, the largest ones.
const MAX_OCCLUDERS: usize = 8;
/// The pieces a rectangle may break into while occluders are taken out of it.
const MAX_PIECES: usize = 16;

type Px = [i64; 4];

fn area(r: &Px) -> i64 { (r[2] - r[0]).max(0) * (r[3] - r[1]).max(0) }

fn empty(r: &Px) -> bool { r[2] <= r[0] || r[3] <= r[1] }

fn meet(a: &Px, b: &Px) -> Px { [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])] }

/// `r` without `o`, as up to four rectangles.
fn subtract(r: &Px, o: &Px, out: &mut Vec<Px>) {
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
fn reach(i: &Instance) -> Px {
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
    let x0 = (x - grow).max(i.clip[0] - 0.5);
    let y0 = (y - grow).max(i.clip[1] - 0.5);
    let x1 = (x + w + grow).min(i.clip[2] + 0.5);
    let y1 = (y + h + grow).min(i.clip[3] + 0.5);
    [x0.floor() as i64, y0.floor() as i64, x1.ceil() as i64, y1.ceil() as i64]
}

/// The pixels a plain rectangle fills with its opaque colour at full coverage: a margin of a
/// pixel and a half inside its corners' reach and its clip keeps interpolation error out.
fn opaque_fill(i: &Instance) -> Option<Px> {
    let plain = i.params[1] == KIND_RECT && i.params[0] == 0.0 && i.fill[3] == 1.0 && i.fade == [0; 4];
    if !plain { return None; }
    let inset = i.radii.iter().fold(0.0f32, |m, r| m.max(r.abs())) + i.params[2].max(0.5) + 1.0;
    let [x, y, w, h] = i.rect;
    let x0 = (x + inset).max(i.clip[0] + 1.5);
    let y0 = (y + inset).max(i.clip[1] + 1.5);
    let x1 = (x + w - inset).min(i.clip[2] - 1.5);
    let y1 = (y + h - inset).min(i.clip[3] - 1.5);
    Some([(x0 - 0.5).ceil() as i64, (y0 - 0.5).ceil() as i64, (x1 - 0.5).floor() as i64 + 1, (y1 - 0.5).floor() as i64 + 1])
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
    /// By index: left out (`None`), or drawn inside a scissor on the part that shows.
    pub(super) hidden: Vec<(u32, Option<[u32; 4]>)>,
    scopes: Vec<(u32, u32)>,
    occluders: Vec<Px>,
    pieces: Vec<Px>,
    next: Vec<Px>,
}

impl Renderer {
    /// Effect slots (by mark) whose compositor draws every pixel of the slot's rectangle, whole
    /// pixels inside its clip, with full alpha. Instances under them that nothing else shows are
    /// left out of the window's pass from the next `prepare` on.
    pub fn set_opaque_effects(&mut self, marks: impl IntoIterator<Item = u32>) {
        self.occlusion.opaque_effects.clear();
        self.occlusion.opaque_effects.extend(marks);
    }

    /// The window's pass leaves out, or scissors, the instances that later opaque ones cover.
    pub(super) fn find_hidden(&mut self, instances: &[Instance], viewport: (u32, u32)) {
        let mut o = std::mem::take(&mut self.occlusion);
        o.hidden.clear();
        o.occluders.clear();
        if self.springs.is_none() && !self.backdrop_used && self.surfaces.as_ref().is_none_or(|s| s.draws_nothing()) {
            self.layer_scopes(&mut o.scopes);
            o.find(instances, [0, 0, viewport.0 as i64, viewport.1 as i64]);
        }
        self.occlusion = o;
    }

    /// Draws `range` of the window's pass, leaving out what `find_hidden` found hidden.
    pub(super) fn draw_shown(&self, pass: &mut ActivePass<'_, '_>, format: wgpu::TextureFormat, range: std::ops::Range<u32>) {
        let hidden = &self.occlusion.hidden;
        let first = hidden.partition_point(|(at, _)| *at < range.start);
        let mut cursor = range.start;
        for &(at, scissor) in hidden[first..].iter().take_while(|(at, _)| *at < range.end) {
            self.draw_batches(pass, format, cursor..at, None);
            cursor = at + 1;
            let Some([x, y, w, h]) = scissor else { continue };
            let size = self.target_frame(None).1;
            let outer = pass.scissor();
            let [ox, oy, ow, oh] = outer.unwrap_or([0, 0, size[0], size[1]]);
            let (x0, y0) = (x.max(ox), y.max(oy));
            let (x1, y1) = ((x + w).min(ox + ow), (y + h).min(oy + oh));
            if x1 <= x0 || y1 <= y0 { continue; }
            pass.set_scissor(Some([x0, y0, x1 - x0, y1 - y0]), size);
            self.draw_batches(pass, format, at..at + 1, None);
            pass.set_scissor(outer, size);
        }
        self.draw_batches(pass, format, cursor..range.end, None);
    }
}

impl Occlusion {
    fn find(&mut self, instances: &[Instance], target: Px) {
        for index in (0..instances.len()).rev() {
            let at = index as u32;
            let in_scope = self.scopes.iter().take_while(|(begin, _)| *begin <= at).any(|(_, end)| at <= *end);
            if in_scope { continue; }
            let i = &instances[index];
            let kind = i.params[1];
            let cullable = kind < 7.5 || (kind > 9.5 && kind < 11.5);
            let turned = kind == KIND_GLYPH && i.params[0] != 0.0;
            if cullable && !turned && !self.occluders.is_empty() {
                self.cull(at, meet(&reach(i), &target));
            }
            let opaque = if kind == KIND_EFFECT {
                self.opaque_effects.contains(&super::effect_mark(i)).then(|| opaque_effect(i))
            } else {
                opaque_fill(i)
            };
            if let Some(o) = opaque.map(|o| meet(&o, &target)).filter(|o| area(o) >= MIN_PIXELS) {
                self.occluders.push(o);
                self.occluders.sort_unstable_by_key(|o| std::cmp::Reverse(area(o)));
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
            self.hidden.push((at, None));
            return;
        };
        if self.pieces.len() > MAX_PIECES { return; }
        let shown = self.pieces.iter().fold(*first, |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[2]), a[3].max(p[3])]);
        if area(&shown) * 4 <= area(&reach) * 3 {
            self.hidden.push((at, Some([shown[0] as u32, shown[1] as u32, (shown[2] - shown[0]) as u32, (shown[3] - shown[1]) as u32])));
        }
    }
}
