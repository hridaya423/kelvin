use super::local::{Local, LocalPad, Rect};
use super::marking::{print, shown};
use super::mesh::{circle, shift, Builder, Frame, V2f};
use super::names::Name;
use super::palette;

pub struct Outline {
    pub standoff: f32,
    pub height: f32,
    pub lead: f32,
    pub flat_leads: bool,
}

pub fn outline_of(name: &Name<'_>) -> Outline {
    let (standoff, height, lead, flat_leads) = if name.has("tqfp") {
        (0.1, 1.1, 0.15, false)
    } else if name.has("lqfp") {
        (0.1, 1.5, 0.15, false)
    } else if name.has("qfp") {
        (0.15, 2.1, 0.17, false)
    } else if name.has("tssop") || name.has("htssop") {
        (0.1, 1.1, 0.14, false)
    } else if name.has("vssop") || name.has("msop") {
        (0.1, 0.95, 0.13, false)
    } else if name.has("ssop") || name.has("qsop") {
        (0.15, 1.65, 0.18, false)
    } else if name.has("soij") || name.has("sow") || name.has("soic-16w") {
        (0.18, 2.35, 0.25, false)
    } else if name.has("soic") || name.starts("so-") || name.starts("sop") || name.has("sop-") {
        (0.15, 1.6, 0.22, false)
    } else if name.has("sot-223") || name.has("sot223") {
        (0.06, 1.7, 0.28, false)
    } else if name.has("sot-89") || name.has("sot89") {
        (0.02, 1.5, 0.35, true)
    } else if name.has("tsot") || name.has("tsop6") {
        (0.06, 0.95, 0.13, false)
    } else if name.has("sot-563") || name.has("sot-666") || name.has("sot563") || name.has("sot666") {
        (0.02, 0.56, 0.1, true)
    } else if name.has("sot-523") || name.has("sot-416") || name.has("sot-723") || name.has("sot-883") {
        (0.03, 0.75, 0.1, false)
    } else if name.has("sot-323") || name.has("sot-353") || name.has("sot-363") || name.has("sc-70") || name.has("sc70") {
        (0.05, 0.95, 0.12, false)
    } else {
        (0.07, 1.1, 0.13, false)
    };
    let height = name.height().filter(|value| *value > 0.3 && *value < 6.0).unwrap_or(height);
    Outline { standoff, height, lead, flat_leads }
}

#[derive(Clone, Copy)]
pub struct Side {
    pub outward: V2f,
    pub edge: f32,
    pub along: f32,
    pub inner: f32,
    pub outer: f32,
    pub across: f32,
}

pub fn side_of(pad: &LocalPad, body: Rect) -> Option<Side> {
    let [px, py] = pad.center();
    let [cx, cy] = body.center();
    let (dx, dy) = (px - cx, py - cy);
    let (over_x, over_y) = (dx.abs() - body.width() / 2.0, dy.abs() - body.height() / 2.0);
    if over_x.max(over_y) < -0.05 {
        return None;
    }
    let horizontal = over_x >= over_y;
    let (outward, edge, along, reach, length, across) = if horizontal {
        ([dx.signum(), 0.0], body.width() / 2.0, dy, dx.abs(), pad.size()[0], pad.size()[1])
    } else {
        ([0.0, dy.signum()], body.height() / 2.0, dx, dy.abs(), pad.size()[1], pad.size()[0])
    };
    Some(Side { outward, edge, along, inner: reach - length / 2.0, outer: reach + length / 2.0, across })
}

impl Side {
    pub fn frame(&self, centre: V2f) -> Frame {
        let origin = if self.outward[0] != 0.0 { [centre[0], centre[1] + self.along, 0.0] } else { [centre[0] + self.along, centre[1], 0.0] };
        Frame::side(origin, self.outward)
    }
}

pub fn gull_wing(builder: &mut Builder, centre: V2f, side: &Side, standoff: f32, height: f32, thickness: f32) {
    let width = (side.across * 0.72).min(side.across - 0.03).max(0.08);
    let attach = standoff + (height - standoff) * 0.45;
    let pad_length = side.outer - side.inner;
    let tip = (side.outer - pad_length * 0.28).max(side.edge + 0.15);
    let foot = (tip - (pad_length * 0.75).min(0.75)).max(side.edge + (tip - side.edge) * 0.4);
    let shoulder = side.edge + (foot - side.edge) * 0.35;
    let low = thickness / 2.0;
    builder.ribbon(palette::TIN, &side.frame(centre), &[[side.edge - 0.06, attach], [shoulder, attach], [foot, low], [tip, low]], thickness, width);
}

fn flat_lead(builder: &mut Builder, centre: V2f, side: &Side, thickness: f32) {
    let width = (side.across * 0.82).max(0.08);
    let tip = (side.outer - (side.outer - side.inner) * 0.2).max(side.edge + 0.08);
    builder.ribbon(palette::TIN, &side.frame(centre), &[[side.edge - 0.25, thickness / 2.0], [tip, thickness / 2.0]], thickness, width);
}

pub fn dimple(builder: &mut Builder, local: &Local, body: Rect, z: f32) {
    let Some(first) = local.pin_one() else { return };
    let small = body.width().min(body.height());
    if small < 1.4 {
        return;
    }
    let radius = (small * 0.08).clamp(0.12, 0.45);
    let inset = radius * 1.9;
    let [px, py] = first.center();
    let x = px.clamp(body.min[0] + inset, body.max[0] - inset);
    let y = py.clamp(body.min[1] + inset, body.max[1] - inset);
    let disc: Vec<[V2f; 3]> = super::mesh::triangulate(&shift(&circle(radius, 20), [x, y]));
    builder.flat(palette::EPOXY_DIMPLE, &Frame::IDENTITY, &disc, z + 0.007);
}

pub fn label(builder: &mut Builder, local: &Local, body: Rect, z: f32) {
    let [w, h] = body.size();
    if w.min(h) < 1.15 {
        return;
    }
    let text = shown(&local.value);
    if text.is_empty() {
        return;
    }
    let [cx, cy] = body.center();
    let upright = h > w * 1.2;
    let (long, short) = if upright { (h, w) } else { (w, h) };
    let height = (short * 0.2).min(long * 1.35 / text.len() as f32).clamp(0.2, 1.4);
    let frame = Frame::rotated([cx, cy, 0.0], if upright { std::f32::consts::FRAC_PI_2 } else { 0.0 });
    print(builder, palette::MARKING, &frame, [0.0, 0.0, z + 0.009], &text, height, [long * 0.78, short * 0.4]);
}

fn leads_for(builder: &mut Builder, local: &Local, body: Rect, outline: &Outline) -> bool {
    let centre = body.center();
    let mut any = false;
    for pad in local.electrical() {
        let Some(side) = side_of(pad, body) else { continue };
        if pad.through_hole {
            continue;
        }
        any = true;
        if outline.flat_leads {
            flat_lead(builder, centre, &side, outline.lead.min(outline.height * 0.35));
        } else {
            gull_wing(builder, centre, &side, outline.standoff, outline.height, outline.lead);
        }
    }
    for pad in local.electrical() {
        if side_of(pad, body).is_none() && !pad.through_hole && pad.size()[0] * pad.size()[1] > 0.5 {
            let area = pad.area.inflated(-0.05);
            builder.boxed(palette::TIN, &Frame::IDENTITY, [area.min[0], area.min[1], 0.0], [area.max[0], area.max[1], outline.standoff.max(0.02)]);
        }
    }
    any
}

fn lead_body(local: &Local) -> Option<Rect> {
    let body = local.body()?;
    if local.fab.is_some() {
        return Some(body);
    }
    let pads = local.pad_bounds()?;
    let centres: Vec<V2f> = local.electrical().map(LocalPad::center).collect();
    let span = Rect::around(centres)?;
    let shrunk = if span.width() > span.height() {
        Rect { min: [span.min[0] + 0.6, pads.min[1]], max: [span.max[0] - 0.6, pads.max[1]] }
    } else {
        Rect { min: [pads.min[0], span.min[1] + 0.6], max: [pads.max[0], span.max[1] - 0.6] }
    };
    (shrunk.width() > 0.3 && shrunk.height() > 0.3).then_some(shrunk).or(Some(body))
}

pub fn small_outline(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = lead_body(local)?;
    let outline = outline_of(name);
    if !leads_for(builder, local, body, &outline) {
        return None;
    }
    let bevel = (outline.height * 0.14).min(0.22);
    builder.body(palette::EPOXY, &Frame::IDENTITY, body.center(), body.size(), [outline.standoff, outline.height], 0.07, bevel);
    dimple(builder, local, body, outline.height);
    label(builder, local, body, outline.height);
    Some(())
}

pub fn dpak(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let pads: Vec<&LocalPad> = local.electrical().collect();
    let tab = pads.iter().copied().max_by(|a, b| (a.size()[0] * a.size()[1]).total_cmp(&(b.size()[0] * b.size()[1])))?;
    let legs: Vec<&LocalPad> = pads.iter().copied().filter(|pad| pad.size()[0] * pad.size()[1] < tab.size()[0] * tab.size()[1] * 0.4).collect();
    if legs.is_empty() {
        return None;
    }
    let mean = legs.iter().fold([0.0f32; 2], |sum, pad| [sum[0] + pad.center()[0] / legs.len() as f32, sum[1] + pad.center()[1] / legs.len() as f32]);
    let toward = [tab.center()[0] - mean[0], tab.center()[1] - mean[1]];
    let horizontal = toward[0].abs() > toward[1].abs();
    let direction: V2f = if horizontal { [toward[0].signum(), 0.0] } else { [0.0, toward[1].signum()] };
    let large = name.has("263") || tab.size()[0].max(tab.size()[1]) > 8.0;
    let (along, across, height) = if large { (9.2, 10.2, 4.5) } else { (6.1, 6.6, 2.35) };
    let reach = (toward[0] * direction[0] + toward[1] * direction[1]).abs();
    let centre_distance = reach - along * 0.12;
    let centre = [
        if horizontal { mean[0] + direction[0] * centre_distance } else { tab.center()[0] },
        if horizontal { tab.center()[1] } else { mean[1] + direction[1] * centre_distance },
    ];
    let size: V2f = if horizontal { [along, across] } else { [across, along] };
    let body = Rect { min: [centre[0] - size[0] / 2.0, centre[1] - size[1] / 2.0], max: [centre[0] + size[0] / 2.0, centre[1] + size[1] / 2.0] };
    let plate_along = along * 0.5 + 1.0;
    let plate_centre = [centre[0] + direction[0] * (along / 2.0 - plate_along / 2.0 + 0.9), centre[1] + direction[1] * (along / 2.0 - plate_along / 2.0 + 0.9)];
    let plate: V2f = if horizontal { [plate_along, across * 0.8] } else { [across * 0.8, plate_along] };
    builder.body(palette::TIN, &Frame::IDENTITY, plate_centre, plate, [0.02, 0.52], 0.2, 0.06);
    builder.body(palette::EPOXY, &Frame::IDENTITY, body.center(), body.size(), [0.14, height], 0.15, 0.25);
    for pad in &legs {
        if let Some(side) = side_of(pad, body) {
            gull_wing(builder, body.center(), &Side { across: side.across * 0.7, ..side }, 0.14, height * 0.62, 0.5);
        }
    }
    label(builder, local, body, height);
    Some(())
}

pub fn dual_inline(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let pads: Vec<&LocalPad> = local.electrical().filter(|pad| pad.through_hole).collect();
    if pads.len() < 4 {
        return None;
    }
    let span = Rect::around(pads.iter().map(|pad| pad.at))?;
    let vertical = span.height() >= span.width() || pads.len() >= 12 && span.height() > span.width() * 0.8;
    let (across, along) = if vertical { (span.width(), span.height()) } else { (span.height(), span.width()) };
    let centre = span.center();
    let socket = name.has("socket");
    let width = (across - 1.27).max(2.5);
    let length = along + 2.2;
    let base = if socket { 3.9 } else { 0.55 };
    let top = base + 3.3;
    let frame = Frame::rotated([centre[0], centre[1], 0.0], if vertical { 0.0 } else { std::f32::consts::FRAC_PI_2 });
    if socket {
        let outer = across + 2.54;
        let rail = 2.35;
        for side in [-1.0f32, 1.0] {
            builder.body(palette::PLASTIC_BLACK, &frame, [side * (outer / 2.0 - rail / 2.0), 0.0], [rail, length + 0.2], [0.0, 3.9], 0.25, 0.25);
        }
        for end in [-1.0f32, 0.0, 1.0] {
            builder.boxed(palette::PLASTIC_BLACK, &frame, [-outer / 2.0 + rail, end * (length / 2.0 - 0.7) - 0.6, 1.2], [outer / 2.0 - rail, end * (length / 2.0 - 0.7) + 0.6, 3.2]);
        }
    }
    builder.body(palette::EPOXY, &frame, [0.0, 0.0], [width, length], [base, top], 0.15, 0.3);
    let first = local.pin_one()?.at;
    let to_local = |p: V2f| -> V2f { if vertical { [p[0] - centre[0], p[1] - centre[1]] } else { [p[1] - centre[1], -(p[0] - centre[0])] } };
    let start = to_local(first);
    let end = if start[1] >= 0.0 { 1.0f32 } else { -1.0 };
    let notch: Vec<[V2f; 3]> = super::mesh::triangulate(&(0..=16)
        .map(|i| {
            let angle = std::f32::consts::PI * i as f32 / 16.0;
            [angle.cos() * 0.85, end * (length / 2.0 - 0.31) - end * angle.sin() * 0.85]
        })
        .collect::<Vec<_>>());
    builder.flat(palette::CAVITY, &frame, &notch, top + 0.007);
    let dot: Vec<[V2f; 3]> = super::mesh::triangulate(&shift(&circle(0.42, 20), [start[0].signum() * (width / 2.0 - 1.05), end * (length / 2.0 - 1.9)]));
    builder.flat(palette::EPOXY_DIMPLE, &frame, &dot, top + 0.008);
    let text = shown(&local.value);
    let turned = Frame { origin: frame.origin, x: frame.y, y: frame.x.map(|v| -v), z: frame.z };
    print(builder, palette::MARKING, &turned, [0.0, 0.0, top + 0.009], &text, (width * 0.24).min(1.6), [length * 0.66, width * 0.34]);
    let shoulder = base + 1.55;
    for pad in &pads {
        let at = to_local(pad.at);
        let outward = at[0].signum();
        let reach = at[0].abs();
        let side = Frame { origin: frame.point([0.0, at[1], 0.0]), x: frame.x.map(|v| v * outward), y: [0.0, 0.0, 1.0], z: frame.y.map(|v| -v * outward) };
        let foot = shoulder - 1.15;
        builder.ribbon(palette::TIN, &side, &[[width / 2.0 - 0.05, shoulder], [reach - 0.28, shoulder], [reach, shoulder - 0.32], [reach, foot]], 0.26, 1.45);
        builder.ribbon(palette::TIN, &side, &[[reach, foot + 0.05], [reach, local.legs_reach() + 0.4], [reach, local.legs_reach()]], 0.26, 0.46);
    }
    Some(())
}
