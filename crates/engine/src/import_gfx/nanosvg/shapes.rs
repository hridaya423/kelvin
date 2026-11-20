// Port of KiCad 10.0.8 thirdparty/nanosvg/nanosvg.cpp (nsvg__pathMoveTo to nsvg__pathArcTo, nsvg__parsePath,
// nsvg__parseRect, nsvg__parseCircle, nsvg__parseEllipse, nsvg__parseLine, nsvg__parsePoly, nsvg__parseSVG).

use super::parser::Parser;
use super::scalar::*;
use super::xform;

const PI: f32 = 3.14159265358979323846264338327;
const KAPPA90: f32 = 0.5522847493;

type Attrs<'a> = [(&'a [u8], &'a [u8])];

fn args_per_element(cmd: u8) -> usize {
    match cmd {
        b'v' | b'V' | b'h' | b'H' => 1,
        b'm' | b'M' | b'l' | b'L' | b't' | b'T' => 2,
        b'q' | b'Q' | b's' | b'S' => 4,
        b'c' | b'C' => 6,
        b'a' | b'A' => 7,
        _ => 0,
    }
}

struct Current {
    x: f32,
    y: f32,
    x2: f32,
    y2: f32,
}

fn vec_rat(ux: f32, uy: f32, vx: f32, vy: f32) -> f32 {
    let mag = |x: f32, y: f32| (x * x + y * y).sqrt();
    (ux * vx + uy * vy) / (mag(ux, uy) * mag(vx, vy))
}

fn vec_ang(ux: f32, uy: f32, vx: f32, vy: f32) -> f32 {
    let r = vec_rat(ux, uy, vx, vy).clamp(-1.0, 1.0);
    (if ux * vy < uy * vx { -1.0 } else { 1.0 }) * r.acos()
}

fn path_move_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    if rel {
        cur.x += args[0];
        cur.y += args[1];
    } else {
        cur.x = args[0];
        cur.y = args[1];
    }
    p.move_to(cur.x, cur.y);
}

fn path_line_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    if rel {
        cur.x += args[0];
        cur.y += args[1];
    } else {
        cur.x = args[0];
        cur.y = args[1];
    }
    p.line_to(cur.x, cur.y);
}

fn path_h_line_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    if rel {
        cur.x += args[0];
    } else {
        cur.x = args[0];
    }
    p.line_to(cur.x, cur.y);
}

fn path_v_line_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    if rel {
        cur.y += args[0];
    } else {
        cur.y = args[0];
    }
    p.line_to(cur.x, cur.y);
}

fn path_cubic_bez_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    let (ox, oy) = if rel { (cur.x, cur.y) } else { (0.0, 0.0) };
    let (cx1, cy1, cx2, cy2, x2, y2) = if rel {
        (ox + args[0], oy + args[1], ox + args[2], oy + args[3], ox + args[4], oy + args[5])
    } else {
        (args[0], args[1], args[2], args[3], args[4], args[5])
    };
    p.cubic_bez_to(cx1, cy1, cx2, cy2, x2, y2);
    cur.x2 = cx2;
    cur.y2 = cy2;
    cur.x = x2;
    cur.y = y2;
}

fn path_cubic_bez_short_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    let (x1, y1) = (cur.x, cur.y);
    let (cx2, cy2, x2, y2) = if rel { (cur.x + args[0], cur.y + args[1], cur.x + args[2], cur.y + args[3]) } else { (args[0], args[1], args[2], args[3]) };
    let cx1 = 2.0 * x1 - cur.x2;
    let cy1 = 2.0 * y1 - cur.y2;
    p.cubic_bez_to(cx1, cy1, cx2, cy2, x2, y2);
    cur.x2 = cx2;
    cur.y2 = cy2;
    cur.x = x2;
    cur.y = y2;
}

fn quad_to_cubic(p: &mut Parser, cur: &mut Current, cx: f32, cy: f32, x2: f32, y2: f32) {
    let (x1, y1) = (cur.x, cur.y);
    let cx1 = x1 + 2.0 / 3.0 * (cx - x1);
    let cy1 = y1 + 2.0 / 3.0 * (cy - y1);
    let cx2 = x2 + 2.0 / 3.0 * (cx - x2);
    let cy2 = y2 + 2.0 / 3.0 * (cy - y2);
    p.cubic_bez_to(cx1, cy1, cx2, cy2, x2, y2);
    cur.x2 = cx;
    cur.y2 = cy;
    cur.x = x2;
    cur.y = y2;
}

fn path_quad_bez_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    let (cx, cy, x2, y2) = if rel { (cur.x + args[0], cur.y + args[1], cur.x + args[2], cur.y + args[3]) } else { (args[0], args[1], args[2], args[3]) };
    quad_to_cubic(p, cur, cx, cy, x2, y2);
}

fn path_quad_bez_short_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    let (x2, y2) = if rel { (cur.x + args[0], cur.y + args[1]) } else { (args[0], args[1]) };
    let cx = 2.0 * cur.x - cur.x2;
    let cy = 2.0 * cur.y - cur.y2;
    quad_to_cubic(p, cur, cx, cy, x2, y2);
}

fn path_arc_to(p: &mut Parser, cur: &mut Current, args: &[f32], rel: bool) {
    let mut rx = args[0].abs();
    let mut ry = args[1].abs();
    let rotx = args[2] / 180.0 * PI;
    let fa = args[3].abs() > 1e-6;
    let fs = args[4].abs() > 1e-6;
    let (x1, y1) = (cur.x, cur.y);
    let (x2, y2) = if rel { (cur.x + args[5], cur.y + args[6]) } else { (args[5], args[6]) };
    let mut dx = x1 - x2;
    let mut dy = y1 - y2;
    let mut d = (dx * dx + dy * dy).sqrt();
    if d < 1e-6 || rx < 1e-6 || ry < 1e-6 {
        p.line_to(x2, y2);
        cur.x = x2;
        cur.y = y2;
        return;
    }
    let (sinrx, cosrx) = (rotx.sin(), rotx.cos());
    let sqr = |x: f32| x * x;
    let x1p = cosrx * dx / 2.0 + sinrx * dy / 2.0;
    let y1p = -sinrx * dx / 2.0 + cosrx * dy / 2.0;
    d = sqr(x1p) / sqr(rx) + sqr(y1p) / sqr(ry);
    if d > 1.0 {
        d = d.sqrt();
        rx *= d;
        ry *= d;
    }
    let mut s = 0.0;
    let mut sa = sqr(rx) * sqr(ry) - sqr(rx) * sqr(y1p) - sqr(ry) * sqr(x1p);
    let sb = sqr(rx) * sqr(y1p) + sqr(ry) * sqr(x1p);
    if sa < 0.0 {
        sa = 0.0;
    }
    if sb > 0.0 {
        s = (sa / sb).sqrt();
    }
    if fa == fs {
        s = -s;
    }
    let cxp = s * rx * y1p / ry;
    let cyp = s * -ry * x1p / rx;
    let cx = (x1 + x2) / 2.0 + cosrx * cxp - sinrx * cyp;
    let cy = (y1 + y2) / 2.0 + sinrx * cxp + cosrx * cyp;
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let a1 = vec_ang(1.0, 0.0, ux, uy);
    let mut da = vec_ang(ux, uy, vx, vy);
    if !fs && da > 0.0 {
        da -= 2.0 * PI;
    } else if fs && da < 0.0 {
        da += 2.0 * PI;
    }
    let t = [cosrx, sinrx, -sinrx, cosrx, cx, cy];
    let ndivs = (da.abs() / (PI * 0.5) + 1.0) as i32;
    let hda = (da / ndivs as f32) / 2.0;
    let mut kappa = (4.0 / 3.0 * (1.0 - hda.cos()) / hda.sin()).abs();
    if da < 0.0 {
        kappa = -kappa;
    }
    let (mut px, mut py, mut ptanx, mut ptany) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..=ndivs {
        let a = a1 + da * (i as f32 / ndivs as f32);
        dx = a.cos();
        dy = a.sin();
        let (x, y) = xform::point(dx * rx, dy * ry, &t);
        let (tanx, tany) = xform::vec(-dy * rx * kappa, dx * ry * kappa, &t);
        if i > 0 {
            p.cubic_bez_to(px + ptanx, py + ptany, x - tanx, y - tany, x, y);
        }
        px = x;
        py = y;
        ptanx = tanx;
        ptany = tany;
    }
    cur.x = x2;
    cur.y = y2;
}

fn parse_class_attribs(p: &mut Parser, attrs: &Attrs) {
    for &(name, value) in attrs {
        if name == b"class" {
            p.parse_attribs(&[(name, value)]);
        }
    }
}

pub(super) fn parse_path(p: &mut Parser, attrs: &Attrs) {
    parse_class_attribs(p, attrs);
    let mut data: Option<&[u8]> = None;
    for &(name, value) in attrs {
        if name == b"d" {
            data = Some(value);
        } else if name != b"class" {
            p.parse_attribs(&[(name, value)]);
        }
    }
    if let Some(mut s) = data {
        p.reset_path();
        let mut cur = Current { x: 0.0, y: 0.0, x2: 0.0, y2: 0.0 };
        let mut cmd = 0u8;
        let mut closed = false;
        let mut args = [0.0f32; 10];
        let (mut nargs, mut rargs) = (0usize, 0usize);
        while !s.is_empty() {
            let (item, rest) = next_path_item(s);
            s = rest;
            if item.is_empty() {
                break;
            }
            if is_num(item[0]) {
                if nargs < 10 {
                    args[nargs] = atof(&item) as f32;
                    nargs += 1;
                }
                if nargs >= rargs {
                    match cmd {
                        b'm' | b'M' => {
                            path_move_to(p, &mut cur, &args, cmd == b'm');
                            cmd = if cmd == b'm' { b'l' } else { b'L' };
                            rargs = args_per_element(cmd);
                            cur.x2 = cur.x;
                            cur.y2 = cur.y;
                        }
                        b'l' | b'L' => {
                            path_line_to(p, &mut cur, &args, cmd == b'l');
                            cur.x2 = cur.x;
                            cur.y2 = cur.y;
                        }
                        b'H' | b'h' => {
                            path_h_line_to(p, &mut cur, &args, cmd == b'h');
                            cur.x2 = cur.x;
                            cur.y2 = cur.y;
                        }
                        b'V' | b'v' => {
                            path_v_line_to(p, &mut cur, &args, cmd == b'v');
                            cur.x2 = cur.x;
                            cur.y2 = cur.y;
                        }
                        b'C' | b'c' => path_cubic_bez_to(p, &mut cur, &args, cmd == b'c'),
                        b'S' | b's' => path_cubic_bez_short_to(p, &mut cur, &args, cmd == b's'),
                        b'Q' | b'q' => path_quad_bez_to(p, &mut cur, &args, cmd == b'q'),
                        b'T' | b't' => path_quad_bez_short_to(p, &mut cur, &args, cmd == b't'),
                        b'A' | b'a' => {
                            path_arc_to(p, &mut cur, &args, cmd == b'a');
                            cur.x2 = cur.x;
                            cur.y2 = cur.y;
                        }
                        _ => {
                            if nargs >= 2 {
                                cur.x = args[nargs - 2];
                                cur.y = args[nargs - 1];
                                cur.x2 = cur.x;
                                cur.y2 = cur.y;
                            }
                        }
                    }
                    nargs = 0;
                }
            } else {
                cmd = item[0];
                rargs = args_per_element(cmd);
                if cmd == b'M' || cmd == b'm' {
                    if !p.pts.is_empty() {
                        p.add_path(closed);
                    }
                    p.reset_path();
                    closed = false;
                    nargs = 0;
                } else if cmd == b'Z' || cmd == b'z' {
                    closed = true;
                    if !p.pts.is_empty() {
                        cur.x = p.pts[0];
                        cur.y = p.pts[1];
                        cur.x2 = cur.x;
                        cur.y2 = cur.y;
                        p.add_path(closed);
                    }
                    p.reset_path();
                    p.move_to(cur.x, cur.y);
                    closed = false;
                    nargs = 0;
                }
            }
        }
        if !p.pts.is_empty() {
            p.add_path(closed);
        }
    }
    p.add_shape();
}

fn coordinate_x(p: &mut Parser, value: &[u8]) -> f32 {
    let (orig, length) = (p.view_minx, p.actual_width());
    p.parse_coordinate(value, orig, length)
}

fn coordinate_y(p: &mut Parser, value: &[u8]) -> f32 {
    let (orig, length) = (p.view_miny, p.actual_height());
    p.parse_coordinate(value, orig, length)
}

fn length_x(p: &mut Parser, value: &[u8]) -> f32 {
    let length = p.actual_width();
    p.parse_coordinate(value, 0.0, length)
}

fn length_y(p: &mut Parser, value: &[u8]) -> f32 {
    let length = p.actual_height();
    p.parse_coordinate(value, 0.0, length)
}

pub(super) fn parse_rect(p: &mut Parser, attrs: &Attrs) {
    let (mut x, mut y, mut w, mut h, mut rx, mut ry) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, -1.0f32, -1.0f32);
    for &(name, value) in attrs {
        if p.parse_attr(name, value) {
            continue;
        }
        match name {
            b"x" => x = coordinate_x(p, value),
            b"y" => y = coordinate_y(p, value),
            b"width" => w = length_x(p, value),
            b"height" => h = length_y(p, value),
            b"rx" => rx = length_x(p, value).abs(),
            b"ry" => ry = length_y(p, value).abs(),
            _ => {}
        }
    }
    if rx < 0.0 && ry > 0.0 {
        rx = ry;
    }
    if ry < 0.0 && rx > 0.0 {
        ry = rx;
    }
    rx = rx.max(0.0).min(w / 2.0);
    ry = ry.max(0.0).min(h / 2.0);
    if w != 0.0 && h != 0.0 {
        p.reset_path();
        if rx < 0.00001 || ry < 0.0001 {
            p.move_to(x, y);
            p.line_to(x + w, y);
            p.line_to(x + w, y + h);
            p.line_to(x, y + h);
        } else {
            let k = 1.0 - KAPPA90;
            p.move_to(x + rx, y);
            p.line_to(x + w - rx, y);
            p.cubic_bez_to(x + w - rx * k, y, x + w, y + ry * k, x + w, y + ry);
            p.line_to(x + w, y + h - ry);
            p.cubic_bez_to(x + w, y + h - ry * k, x + w - rx * k, y + h, x + w - rx, y + h);
            p.line_to(x + rx, y + h);
            p.cubic_bez_to(x + rx * k, y + h, x, y + h - ry * k, x, y + h - ry);
            p.line_to(x, y + ry);
            p.cubic_bez_to(x, y + ry * k, x + rx * k, y, x + rx, y);
        }
        p.add_path(true);
        p.add_shape();
    }
}

fn ellipse_path(p: &mut Parser, cx: f32, cy: f32, rx: f32, ry: f32) {
    p.reset_path();
    p.move_to(cx + rx, cy);
    p.cubic_bez_to(cx + rx, cy + ry * KAPPA90, cx + rx * KAPPA90, cy + ry, cx, cy + ry);
    p.cubic_bez_to(cx - rx * KAPPA90, cy + ry, cx - rx, cy + ry * KAPPA90, cx - rx, cy);
    p.cubic_bez_to(cx - rx, cy - ry * KAPPA90, cx - rx * KAPPA90, cy - ry, cx, cy - ry);
    p.cubic_bez_to(cx + rx * KAPPA90, cy - ry, cx + rx, cy - ry * KAPPA90, cx + rx, cy);
    p.add_path(true);
    p.add_shape();
}

pub(super) fn parse_circle(p: &mut Parser, attrs: &Attrs) {
    let (mut cx, mut cy, mut r) = (0.0f32, 0.0f32, 0.0f32);
    for &(name, value) in attrs {
        if p.parse_attr(name, value) {
            continue;
        }
        match name {
            b"cx" => cx = coordinate_x(p, value),
            b"cy" => cy = coordinate_y(p, value),
            b"r" => {
                let length = p.actual_length();
                r = p.parse_coordinate(value, 0.0, length).abs();
            }
            _ => {}
        }
    }
    if r > 0.0 {
        ellipse_path(p, cx, cy, r, r);
    }
}

pub(super) fn parse_ellipse(p: &mut Parser, attrs: &Attrs) {
    let (mut cx, mut cy, mut rx, mut ry) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for &(name, value) in attrs {
        if p.parse_attr(name, value) {
            continue;
        }
        match name {
            b"cx" => cx = coordinate_x(p, value),
            b"cy" => cy = coordinate_y(p, value),
            b"rx" => rx = length_x(p, value).abs(),
            b"ry" => ry = length_y(p, value).abs(),
            _ => {}
        }
    }
    if rx > 0.0 && ry > 0.0 {
        ellipse_path(p, cx, cy, rx, ry);
    }
}

pub(super) fn parse_line(p: &mut Parser, attrs: &Attrs) {
    let (mut x1, mut y1, mut x2, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for &(name, value) in attrs {
        if p.parse_attr(name, value) {
            continue;
        }
        match name {
            b"x1" => x1 = coordinate_x(p, value),
            b"y1" => y1 = coordinate_y(p, value),
            b"x2" => x2 = coordinate_x(p, value),
            b"y2" => y2 = coordinate_y(p, value),
            _ => {}
        }
    }
    p.reset_path();
    p.move_to(x1, y1);
    p.line_to(x2, y2);
    p.add_path(false);
    p.add_shape();
}

pub(super) fn parse_poly(p: &mut Parser, attrs: &Attrs, close: bool) {
    p.reset_path();
    let mut npts = 0;
    for &(name, value) in attrs {
        if p.parse_attr(name, value) || name != b"points" {
            continue;
        }
        let mut s = value;
        let mut args = [0.0f32; 2];
        let mut nargs = 0;
        while !s.is_empty() {
            let (item, rest) = next_path_item(s);
            s = rest;
            args[nargs] = atof(&item) as f32;
            nargs += 1;
            if nargs >= 2 {
                if npts == 0 {
                    p.move_to(args[0], args[1]);
                } else {
                    p.line_to(args[0], args[1]);
                }
                nargs = 0;
                npts += 1;
            }
        }
    }
    p.add_path(close);
    p.add_shape();
}

pub(super) fn parse_svg(p: &mut Parser, attrs: &Attrs) {
    for &(name, value) in attrs {
        if p.parse_attr(name, value) {
            continue;
        }
        match name {
            b"width" => p.width = p.parse_coordinate(value, 0.0, 0.0),
            b"height" => p.height = p.parse_coordinate(value, 0.0, 0.0),
            b"viewBox" => {
                let values = scan_view_box(value);
                let slots = [&mut p.view_minx, &mut p.view_miny, &mut p.view_width, &mut p.view_height];
                for (slot, value) in slots.into_iter().zip(values) {
                    *slot = value;
                }
            }
            b"preserveAspectRatio" => {
                let has = |needle: &[u8]| value.windows(needle.len()).any(|window| window == needle);
                if has(b"none") {
                    p.align_type = super::ALIGN_NONE;
                } else {
                    if has(b"xMin") {
                        p.align_x = super::ALIGN_MIN;
                    } else if has(b"xMid") {
                        p.align_x = super::ALIGN_MID;
                    } else if has(b"xMax") {
                        p.align_x = super::ALIGN_MAX;
                    }
                    if has(b"yMin") {
                        p.align_y = super::ALIGN_MIN;
                    } else if has(b"yMid") {
                        p.align_y = super::ALIGN_MID;
                    } else if has(b"yMax") {
                        p.align_y = super::ALIGN_MAX;
                    }
                    p.align_type = if has(b"slice") { super::ALIGN_SLICE } else { super::ALIGN_MEET };
                }
            }
            _ => {}
        }
    }
}
