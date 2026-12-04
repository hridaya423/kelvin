use super::axial::{lead_radius, leg};
use super::chips::distance;
use super::leaded::{gull_wing, side_of};
use super::local::{Local, LocalPad, Rect};
use super::marking::{print, shown};
use super::mesh::{circle, rounded_rect, shift, triangulate, Builder, Frame, V2f};
use super::names::Name;
use super::palette::{self, Finish};

fn body_label(builder: &mut Builder, local: &Local, finish: Finish, body: Rect, z: f32, scale: f32) {
    let [w, h] = body.size();
    let upright = h > w * 1.2;
    let (long, short) = if upright { (h, w) } else { (w, h) };
    let text = shown(&local.value);
    let [cx, cy] = body.center();
    let frame = Frame::rotated([cx, cy, 0.0], if upright { std::f32::consts::FRAC_PI_2 } else { 0.0 });
    print(builder, finish, &frame, [0.0, 0.0, z], &text, short * scale, [long * 0.78, short * 0.42]);
}

fn metal_pads(builder: &mut Builder, local: &Local, body: Rect, height: f32) {
    for pad in local.electrical() {
        if pad.through_hole {
            leg(builder, local, [pad.at[0], pad.at[1], 0.3], pad.at, lead_radius(pad).min(0.45));
        } else if let Some(side) = side_of(pad, body) {
            gull_wing(builder, body.center(), &side, 0.02, height.min(1.4), 0.2);
        } else {
            let area = pad.area.inflated(-0.05);
            builder.boxed(palette::TIN, &Frame::IDENTITY, [area.min[0], area.min[1], 0.0], [area.max[0], area.max[1], 0.1]);
        }
    }
}

pub fn surface_crystal(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = local.body()?;
    let long = body.width().max(body.height());
    let height = name.height().filter(|value| *value > 0.3 && *value < 3.0).unwrap_or_else(|| (long * 0.28).clamp(0.5, 1.6));
    let base = height * 0.46;
    builder.body(palette::CERAMIC_GREY, &Frame::IDENTITY, body.center(), body.size(), [0.02, base], 0.18, 0.05);
    let inset = (body.width().min(body.height()) * 0.07).clamp(0.08, 0.35);
    let lid = [body.width() - 2.0 * inset, body.height() - 2.0 * inset];
    builder.body(palette::STEEL, &Frame::IDENTITY, body.center(), lid, [base, height], 0.35f32.min(lid[1] * 0.2), height * 0.14);
    for pad in local.electrical() {
        let area = pad.area;
        let low = [area.min[0].max(body.min[0] - 0.012), area.min[1].max(body.min[1] - 0.012), 0.0];
        let high = [area.max[0].min(body.max[0] + 0.012), area.max[1].min(body.max[1] + 0.012), base * 0.55];
        builder.boxed(palette::GOLD, &Frame::IDENTITY, low, high);
    }
    let inner = body.inflated(-inset * 2.0);
    body_label(builder, local, palette::PLASTIC_DARK, inner, height + 0.008, 0.22);
    if name.has("oscillator") {
        let radius = body.width().min(body.height()) * 0.06;
        if let Some(first) = local.pin_one() {
            let at = [first.at[0].clamp(inner.min[0] + radius, inner.max[0] - radius), first.at[1].clamp(inner.min[1] + radius, inner.max[1] - radius)];
            builder.flat(palette::PLASTIC_DARK, &Frame::IDENTITY, &triangulate(&shift(&circle(radius, 16), at)), height + 0.009);
        }
    }
    Some(())
}

pub fn can_crystal(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let pads: Vec<&LocalPad> = local.electrical().filter(|pad| pad.through_hole).collect();
    let body = local.body()?;
    if pads.is_empty() {
        return None;
    }
    let tall = name.labelled("H").unwrap_or(if name.has("4h") || name.has("-s") { 3.8 } else { 13.4 });
    let centre = body.center();
    let size = body.size();
    let stadium = |inset: f32| {
        let (w, h) = (size[0] - 2.0 * inset, size[1] - 2.0 * inset);
        shift(&rounded_rect(w, h, w.min(h) / 2.0, 12), centre)
    };
    builder.loft(palette::STEEL, &Frame::IDENTITY, &[(stadium(0.0), 0.35), (stadium(0.0), 0.85)], true, true);
    builder.loft(palette::ALUMINIUM, &Frame::IDENTITY, &[(stadium(0.28), 0.85), (stadium(0.28), tall - 0.25), (stadium(0.55), tall)], false, true);
    body_label(builder, local, palette::PLASTIC_DARK, body.inflated(-0.9), tall + 0.01, 0.3);
    for pad in pads {
        leg(builder, local, [pad.at[0], pad.at[1], 0.5], pad.at, 0.22);
    }
    Some(())
}

pub fn tact_switch(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = local.body()?;
    let [w, h] = body.size();
    let tall = name.labelled("H").unwrap_or((w.min(h) * 0.42).clamp(0.8, 4.0));
    let base = tall * 0.55;
    builder.body(palette::PLASTIC_BLACK, &Frame::IDENTITY, body.center(), body.size(), [0.05, base], 0.2, 0.1);
    builder.body(palette::STEEL, &Frame::IDENTITY, body.center(), [w * 0.94, h * 0.94], [base, base + 0.18], 0.25, 0.04);
    let radius = (w.min(h) * 0.24).clamp(0.35, 2.0);
    let [cx, cy] = body.center();
    builder.revolve(palette::PLASTIC_DARK, &Frame::at([cx, cy, 0.0]), &[[radius, base + 0.18], [radius, tall - 0.12], [radius * 0.82, tall]], 28);
    metal_pads(builder, local, body, base);
    Some(())
}

pub fn usb_receptacle(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = local.body()?;
    let pads = local.pad_bounds()?;
    let toward = [body.center()[0] - pads.center()[0], body.center()[1] - pads.center()[1]];
    let horizontal = toward[0].abs() > toward[1].abs();
    let direction: V2f = if horizontal { [toward[0].signum(), 0.0] } else { [0.0, if toward[1] > 0.0 { 1.0 } else { -1.0 }] };
    let (depth, across) = if horizontal { (body.width(), body.height()) } else { (body.height(), body.width()) };
    let type_c = name.has("type-c") || name.has("usb-c") || name.has("usb_c") || name.has("typec");
    let tall = name.labelled("H").unwrap_or(if type_c { 3.2 } else if name.has("micro") { 2.6 } else { (across * 0.5).clamp(2.5, 7.5) });
    let centre = body.center();
    let frame = Frame::side([centre[0], centre[1], 0.0], direction);
    let outline = |w: f32, h: f32, z: f32, r: f32| shift(&rounded_rect(h, w, r, 8), [z, 0.0]);
    let radius = if type_c { tall * 0.46 } else { 0.35 };
    let shell = outline(across, tall, tall / 2.0 + 0.05, radius);
    let cross = Frame { origin: frame.origin, x: [0.0, 0.0, 1.0], y: frame.z, z: frame.x };
    builder.loft(palette::STEEL, &cross, &[(shell.clone(), -depth / 2.0), (shell, depth / 2.0)], true, true);
    let mouth = outline(across - 0.5, tall - 0.5, tall / 2.0 + 0.05, (radius - 0.25).max(0.1));
    builder.flat(palette::CAVITY, &cross, &triangulate(&mouth), depth / 2.0 + 0.012);
    let tongue = outline(across * 0.72, (tall * 0.22).max(0.5), tall / 2.0 + 0.05, 0.1);
    builder.loft(palette::PLASTIC_DARK, &cross, &[(tongue.clone(), depth / 2.0 - 0.2), (tongue, depth / 2.0 + 0.02)], false, true);
    metal_pads(builder, local, body, 0.9);
    Some(())
}

pub fn connector(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = local.body()?;
    let [w, h] = body.size();
    let low = w.min(h);
    let cage = name.has("cage") || name.has("sfp") || name.has("rj45") || name.has("hdmi") || name.has("dsub") && !name.has("housed");
    let cream = name.has("jst") || name.has("picoblade") || name.has("mini-fit") || name.has("molex") && !name.has("usb") && !name.has("hermaphroditic") && !name.has("mezzanine") || name.has("natural");
    let finish = if cage { palette::STEEL } else if cream { palette::PLASTIC_CREAM } else { palette::PLASTIC_BLACK };
    let tall = name.labelled("H").or_else(|| name.height()).filter(|value| *value > 0.5 && *value < 30.0).unwrap_or_else(|| {
        if name.has("m.2") || name.has("ffc") || name.has("fpc") {
            low.min(2.4).max(1.2)
        } else {
            (low * 0.85).clamp(2.0, 9.0)
        }
    });
    let wall = (low * 0.14).clamp(0.3, 1.1);
    builder.body(finish, &Frame::IDENTITY, body.center(), body.size(), [0.05, tall * 0.4], 0.2, 0.08);
    let [cx, cy] = body.center();
    let sides = [([cx, body.max[1] - wall / 2.0], [w, wall]), ([cx, body.min[1] + wall / 2.0], [w, wall]), ([body.min[0] + wall / 2.0, cy], [wall, h - 2.0 * wall]), ([body.max[0] - wall / 2.0, cy], [wall, h - 2.0 * wall])];
    if low > 2.0 && !cage {
        for (centre, size) in sides {
            builder.body(finish, &Frame::IDENTITY, centre, size, [tall * 0.4, tall], 0.12, 0.1);
        }
        let inner = body.inflated(-wall);
        if inner.width() > 0.2 && inner.height() > 0.2 {
            builder.boxed(palette::CAVITY, &Frame::IDENTITY, [inner.min[0], inner.min[1], tall * 0.4], [inner.max[0], inner.max[1], tall * 0.4 + 0.012]);
        }
        let contacts: Vec<&LocalPad> = local.electrical().collect();
        for pad in &contacts {
            let at = [pad.at[0].clamp(inner.min[0] + 0.15, (inner.max[0] - 0.15).max(inner.min[0] + 0.15)), pad.at[1].clamp(inner.min[1] + 0.15, (inner.max[1] - 0.15).max(inner.min[1] + 0.15))];
            let thin = (pad.size()[0].min(pad.size()[1]) * 0.35).clamp(0.08, 0.5);
            builder.boxed(palette::GOLD, &Frame::IDENTITY, [at[0] - thin / 2.0, at[1] - thin / 2.0, tall * 0.4], [at[0] + thin / 2.0, at[1] + thin / 2.0, tall * 0.82]);
        }
    } else {
        builder.body(finish, &Frame::IDENTITY, body.center(), body.size(), [tall * 0.4, tall], 0.2, 0.12);
        if cage {
            let inner = body.inflated(-wall);
            builder.boxed(palette::CAVITY, &Frame::IDENTITY, [inner.min[0], inner.min[1], tall], [inner.max[0], inner.max[1], tall + 0.012]);
        }
    }
    metal_pads(builder, local, body, tall * 0.35);
    Some(())
}

pub fn spacer(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let tall = name.labelled("H")?;
    let drill = name.labelled("Drill").unwrap_or(3.2);
    let ring = local.pads.iter().map(|pad| pad.size()[0].min(pad.size()[1])).fold(0.0f32, f32::max);
    let outer = (if ring > drill + 0.5 { ring * 0.88 } else { drill + 2.0 }) / 2.0;
    let inner = (drill / 2.0).min(outer - 0.3);
    let centre = local.pads.first().map_or([0.0, 0.0], |pad| pad.at);
    let frame = Frame::at([centre[0], centre[1], 0.0]);
    let profile = [[inner, 0.0], [outer - 0.15, 0.0], [outer, 0.15], [outer, tall - 0.15], [outer - 0.15, tall], [inner, tall], [inner, 0.0]];
    for pair in profile.windows(2) {
        let ring_of = |p: V2f| (circle(p[0], 36), p[1]);
        builder.loft(palette::BRASS, &frame, &[ring_of(pair[0]), ring_of(pair[1])], false, false);
    }
    Some(())
}

pub fn trimmer(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let pads: Vec<&LocalPad> = local.electrical().filter(|pad| pad.through_hole).collect();
    let body = local.body()?;
    let [w, h] = body.size();
    let Some(row) = Rect::around(pads.iter().map(|pad| pad.at)) else {
        let tall = name.labelled("H").unwrap_or((w.min(h) * 0.5).clamp(1.0, 3.0));
        builder.body(palette::PLASTIC_CREAM, &Frame::IDENTITY, body.center(), body.size(), [0.05, tall], 0.3, 0.12);
        screw(builder, body.center(), (w.min(h) * 0.3).clamp(0.4, 1.4), tall);
        metal_pads(builder, local, body, tall * 0.4);
        return Some(());
    };
    let along_x = w >= h;
    let (long, short) = if along_x { (w.min(row.width() + 7.0), h.min(7.0)) } else { (w.min(7.0), h.min(row.height() + 7.0)) };
    let tall = name.labelled("H").unwrap_or((long.max(short) * 0.95).clamp(4.0, 10.0));
    let centre = body.center();
    builder.body(palette::PLASTIC_BLUE, &Frame::IDENTITY, centre, [long, short], [0.4, tall], 0.45, 0.25);
    let radius = (long.min(short) * 0.24).clamp(0.5, 1.2);
    let reach = (long.max(short) / 2.0 - radius * 1.5).max(0.0);
    let at = if along_x { [centre[0] - reach, centre[1]] } else { [centre[0], centre[1] - reach] };
    screw(builder, at, radius, tall);
    let label = if along_x { Rect { min: [centre[0] - long / 2.0 + radius * 3.0, centre[1] - short / 2.0], max: [centre[0] + long / 2.0, centre[1] + short / 2.0] } } else { Rect { min: [centre[0] - short.min(long) / 2.0, centre[1] - short / 2.0 + radius * 3.0], max: [centre[0] + long / 2.0, centre[1] + short / 2.0] } };
    body_label(builder, local, palette::MARKING, label, tall + 0.009, 0.3);
    for pad in pads {
        leg(builder, local, [pad.at[0], pad.at[1], 0.6], pad.at, lead_radius(pad).min(0.35));
    }
    Some(())
}

fn screw(builder: &mut Builder, at: V2f, radius: f32, z: f32) {
    builder.revolve(palette::BRASS, &Frame::at([at[0], at[1], 0.0]), &[[radius, z], [radius, z + 0.5], [radius * 0.85, z + 0.65]], 28);
    builder.boxed(palette::CAVITY, &Frame::rotated([at[0], at[1], 0.0], 0.8), [-radius * 0.82, -radius * 0.17, z + 0.65], [radius * 0.82, radius * 0.17, z + 0.665]);
}

pub fn terminal_block(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = local.body()?;
    let tall = name.labelled("H").unwrap_or((body.width().min(body.height()) * 1.2).clamp(7.0, 14.0));
    let pads: Vec<&LocalPad> = local.electrical().filter(|pad| pad.through_hole).collect();
    if pads.is_empty() {
        return None;
    }
    let along_x = body.width() >= body.height();
    builder.body(palette::PLASTIC_GREEN, &Frame::IDENTITY, body.center(), body.size(), [0.05, tall * 0.62], 0.3, 0.2);
    let [cx, cy] = body.center();
    let upper = if along_x { [body.width(), body.height() * 0.66] } else { [body.width() * 0.66, body.height()] };
    builder.body(palette::PLASTIC_GREEN, &Frame::IDENTITY, [cx, cy], upper, [tall * 0.62, tall], 0.3, 0.25);
    let radius = ((if along_x { body.width() } else { body.height() }) / pads.len() as f32 * 0.3).clamp(0.8, 2.0);
    for pad in &pads {
        let at = if along_x { [pad.at[0], cy] } else { [cx, pad.at[1]] };
        builder.revolve(palette::STEEL, &Frame::at([at[0], at[1], 0.0]), &[[radius, tall], [radius, tall + 0.25], [radius * 0.8, tall + 0.4]], 28);
        builder.boxed(palette::CAVITY, &Frame::rotated([at[0], at[1], 0.0], 0.6), [-radius * 0.85, -radius * 0.14, tall + 0.4], [radius * 0.85, radius * 0.14, tall + 0.415]);
        let face = if along_x {
            Frame { origin: [at[0], body.min[1] - 0.012, tall * 0.32], x: [1.0, 0.0, 0.0], y: [0.0, 0.0, 1.0], z: [0.0, -1.0, 0.0] }
        } else {
            Frame { origin: [body.max[0] + 0.012, at[1], tall * 0.32], x: [0.0, 1.0, 0.0], y: [0.0, 0.0, 1.0], z: [1.0, 0.0, 0.0] }
        };
        builder.flat(palette::CAVITY, &face, &triangulate(&rounded_rect(radius * 1.5, tall * 0.3, 0.3, 4)), 0.0);
        leg(builder, local, [pad.at[0], pad.at[1], 0.4], pad.at, lead_radius(pad));
    }
    Some(())
}

pub fn module(builder: &mut Builder, local: &Local) -> Option<()> {
    let body = local.body()?;
    let [w, h] = body.size();
    let lift = if w.max(h) > 40.0 { 4.0 } else { 0.05 };
    builder.body(palette::MODULE_BOARD, &Frame::IDENTITY, body.center(), body.size(), [lift, lift + 1.2], 1.0f32.min(w.min(h) * 0.05), 0.05);
    let shield = [w * 0.62, h * 0.62];
    builder.body(palette::STEEL, &Frame::IDENTITY, body.center(), shield, [lift + 1.2, lift + 3.2], 0.8f32.min(shield[0].min(shield[1]) * 0.1), 0.2);
    let inner = Rect { min: [body.center()[0] - shield[0] / 2.0, body.center()[1] - shield[1] / 2.0], max: [body.center()[0] + shield[0] / 2.0, body.center()[1] + shield[1] / 2.0] };
    body_label(builder, local, palette::PLASTIC_DARK, inner, lift + 3.21, 0.12);
    if lift > 1.0 {
        for pad in local.pads.iter().filter(|pad| pad.drill_diameter() > 2.0) {
            builder.revolve(palette::BRASS, &Frame::at([pad.at[0], pad.at[1], 0.0]), &[[2.4, 0.0], [2.4, lift]], 24);
        }
    }
    metal_pads(builder, local, body, 0.8);
    Some(())
}

pub fn block(builder: &mut Builder, local: &Local, name: &Name<'_>) -> Option<()> {
    let body = local.body()?;
    let [w, h] = body.size();
    if w < 0.35 || h < 0.25 || distance(body.min, body.max) < 0.5 {
        return None;
    }
    let through = local.electrical().any(|pad| pad.through_hole) && !local.electrical().any(|pad| !pad.through_hole);
    let tall = name.labelled("H").or_else(|| name.height()).filter(|value| *value > 0.2 && *value < 40.0).unwrap_or_else(|| {
        if through { (w.min(h) * 0.8).clamp(2.0, 8.0) } else { (w.min(h) * 0.42).clamp(0.4, 3.0) }
    });
    builder.body(palette::PLASTIC_DARK, &Frame::IDENTITY, body.center(), body.size(), [if through { 0.05 } else { 0.06 }, tall], (w.min(h) * 0.08).min(0.8), (tall * 0.12).min(0.35));
    metal_pads(builder, local, body, tall);
    let contacts: Vec<&LocalPad> = local.electrical().filter(|pad| pad.through_hole && body.inflated(-0.3).holds(pad.at)).collect();
    if through && contacts.len() >= 8 {
        for pad in &contacts {
            builder.boxed(palette::CAVITY, &Frame::IDENTITY, [pad.at[0] - 0.55, pad.at[1] - 0.4, tall], [pad.at[0] + 0.55, pad.at[1] + 0.4, tall + 0.012]);
            builder.boxed(palette::TIN, &Frame::IDENTITY, [pad.at[0] - 0.4, pad.at[1] - 0.1, tall + 0.012], [pad.at[0] + 0.4, pad.at[1] + 0.1, tall + 0.022]);
        }
        let rows = Rect::around(contacts.iter().map(|pad| pad.at))?;
        let gap = if rows.width() < rows.height() { Rect { min: [rows.min[0] + 1.2, rows.min[1]], max: [rows.max[0] - 1.2, rows.max[1]] } } else { Rect { min: [rows.min[0], rows.min[1] + 1.2], max: [rows.max[0], rows.max[1] - 1.2] } };
        if gap.width() > 2.0 && gap.height() > 2.0 {
            body_label(builder, local, palette::MARKING, gap, tall + 0.009, 0.18);
        }
        return Some(());
    }
    super::leaded::dimple(builder, local, body, tall);
    body_label(builder, local, palette::MARKING, body.inflated(-0.2), tall + 0.009, 0.18);
    Some(())
}
