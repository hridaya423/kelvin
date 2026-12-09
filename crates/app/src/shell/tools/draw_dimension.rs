// Port of KiCad 10.0.8 pcbnew/tools/drawing_tool.cpp (DrawDimension: the origin, end and height steps, and the motion
// that sets the orientation of an orthogonal dimension and the height of an aligned and an orthogonal one). The
// geometry of the preview comes from the engine's dimension, which is the one that the command commits.

use std::f64::consts::FRAC_PI_2;

use kelvin_engine::geom::V2;
use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::geom::geometry_utils::get_vector_snapped45;
use kelvin_engine::pcb::dimension::DimensionKind;
use kelvin_engine::pcb::dimension_geom::{DimShape, dimension_shapes};
use rune::{El, Shape, canvas, text};
use serde_json::{Value, json};

use super::draw::{Draw, Kind, circle, halo_stroke, layer};
use super::{canvas as view_canvas, editor, screen};
use crate::shell::{State, View};
use crate::theme::text as ty;

pub fn two_steps(kind: Kind) -> bool {
    matches!(kind, Kind::DimAligned | Kind::DimOrthogonal)
}

pub fn free_height(d: &Draw) -> bool {
    match (d.kind, &d.points[..]) {
        (Kind::DimAligned, [start, end]) => start.x != end.x && start.y != end.y,
        _ => false,
    }
}

pub fn follow(d: &mut Draw, cursor: V2, constrain: bool) {
    let Some(&start) = d.points.first() else { return };
    let Some(&end) = d.points.get(1) else {
        d.end = if d.kind == Kind::DimCenter || constrain { start + get_vector_snapped45(cursor - start, false) } else { cursor };
        if d.kind == Kind::DimOrthogonal {
            let bounds = Box2I::from_size(start, d.end - start);
            d.vertical = bounds.width() < bounds.height();
        }
        return;
    };
    match d.kind {
        Kind::DimAligned => {
            let angle = f64::from(end.y - start.y).atan2(f64::from(end.x - start.x)) + FRAC_PI_2;
            let delta = cursor - end;
            d.height = (f64::from(delta.x) * angle.cos() + f64::from(delta.y) * angle.sin()) as i32;
        }
        Kind::DimOrthogonal => {
            let bounds = Box2I::from_size(start, end - start);
            if !bounds.contains(cursor) {
                let direction = cursor - bounds.centre();
                d.vertical = if bounds.width() == 0 {
                    true
                } else if bounds.height() == 0 {
                    false
                } else if cursor.x > bounds.left() && cursor.x < bounds.right() {
                    false
                } else if cursor.y > bounds.top() && cursor.y < bounds.bottom() {
                    true
                } else {
                    direction.y.abs() < direction.x.abs()
                };
            }
            let offset = cursor - start;
            d.height = if d.vertical { offset.x } else { offset.y };
        }
        _ => {}
    }
}

pub fn command(kind: Kind) -> &'static str {
    match kind {
        Kind::DimAligned => "board.add_dimension_aligned",
        Kind::DimOrthogonal => "board.add_dimension_orthogonal",
        Kind::DimCenter => "board.add_dimension_center",
        Kind::DimLeader => "board.add_dimension_leader",
        _ => "board.add_dimension_radial",
    }
}

fn point(p: V2) -> Value {
    json!([p.x, p.y])
}

pub fn args(d: &Draw) -> Option<Value> {
    let mut args = base_args(d)?;
    if !matches!(d.kind, Kind::DimCenter | Kind::DimLeader) {
        args["arrow_direction"] = json!(if d.inward { "inward" } else { "outward" });
    }
    Some(args)
}

fn base_args(d: &Draw) -> Option<Value> {
    let &start = d.points.first()?;
    Some(match (d.kind, d.points.get(1)) {
        (Kind::DimAligned, Some(&end)) => json!({ "start": point(start), "end": point(end), "height": d.height }),
        (Kind::DimAligned, None) => json!({ "start": point(start), "end": point(d.end), "height": 0 }),
        (Kind::DimOrthogonal, Some(&end)) => json!({ "start": point(start), "end": point(end), "height": d.height, "vertical": d.vertical }),
        (Kind::DimOrthogonal, None) => json!({ "start": point(start), "end": point(d.end), "height": 0, "vertical": d.vertical }),
        (Kind::DimLeader, _) => json!({ "start": point(start), "end": point(d.end) }),
        _ => json!({ "center": point(start), "end": point(d.end) }),
    })
}

pub fn overlay(s: &State, d: &Draw, mut out: Vec<El>) -> Vec<El> {
    let Some((name, _)) = layer(s, d) else { return out };
    let Some(mut args) = args(d) else { return out };
    args["layer"] = json!(name);
    let footprint = s.ui.view == View::Footprint;
    if footprint {
        args["document"] = json!(s.footprint_editor.open);
    }
    let Some(engine) = s.engine.as_ref() else { return out };
    let Ok(dimension) = engine.dimension_preview(command(d.kind), &args) else { return out };
    let board = if footprint { s.footprint_editor.board.as_ref() } else { engine.design().board.as_ref().map(|(_, board)| &**board) };
    let Some(board) = board else { return out };
    let c = &s.theme.c;
    let scale = view_canvas(s).points_per_nm as f32;
    let to_screen = |p: V2| screen(s, editor(s).mirror(s, p));
    let halo = rune::Color { a: 0.7, ..c.ground };
    let ink = rune::Color { a: 0.8, ..s.layer_color(s.doc.active_layer) };
    let stroke = (dimension.line_thickness as f32 * scale).max(1.0);
    let mut shape = Shape::new();
    for part in dimension_shapes(board, None, &dimension) {
        shape = match part {
            DimShape::Segment(segment) => halo_stroke(shape, vec![to_screen(segment.a), to_screen(segment.b)], false, stroke, ink, halo),
            DimShape::Circle(center, radius) => halo_stroke(shape, circle(to_screen(center), radius as f32 * scale), true, stroke, ink, halo),
        };
    }
    out.push(canvas(shape).key("draw").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)));
    if !matches!(dimension.kind, DimensionKind::Center) {
        let label = dimension.text.base.text.clone();
        let at = to_screen(dimension.text.base.pos);
        let half = label.chars().count() as f32 * 3.4;
        out.push(text(label).key("dimension-value").font(ty::MICRO).color(c.ink).pin(Some(at[0] - half), Some(at[1] - 7.0), None, None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(kind: Kind, points: &[V2]) -> Draw {
        let mut d = Draw::new(kind);
        d.points = points.to_vec();
        d
    }

#[test]
    fn dimension_follow_cases() {
        let label = "an_aligned_height_is_the_cursor_distance_from_the_end_across_the_measured_line";
        let mut d = started(Kind::DimAligned, &[V2::new(0, 0), V2::new(1000, 0)]);
        follow(&mut d, V2::new(400, 250), false);
        assert!((d.height - 250).abs() <= 1, "{label}: the cosine of a right angle leaves a rounding error that the cast to an integer keeps, as in KiCad");
        follow(&mut d, V2::new(400, -90), false);
        assert_eq!(d.height, -90, "{label}");
        let label = "an_orthogonal_dimension_measures_the_longer_side_until_the_cursor_leaves_the_box";
        let mut d = started(Kind::DimOrthogonal, &[V2::new(0, 0)]);
        follow(&mut d, V2::new(1000, 400), false);
        assert!(!d.vertical, "{label}");
        follow(&mut d, V2::new(300, -800), false);
        assert!(d.vertical, "{label}");
        d.points.push(V2::new(1000, 400));
        follow(&mut d, V2::new(500, 200), false);
        assert!(d.vertical, "{label}: inside the box the orientation stays");
        follow(&mut d, V2::new(500, 900), false);
        assert!(!d.vertical, "{label}: above or below the box it is horizontal");
        assert_eq!(d.height, 900, "{label}");
        let label = "a_center_mark_arm_keeps_to_a_multiple_of_45_degrees";
        let mut d = started(Kind::DimCenter, &[V2::new(0, 0)]);
        follow(&mut d, V2::new(1000, 300), false);
        assert_eq!(d.end, V2::new(1000, 0), "{label}");
        let label = "the_angle_snap_setting_limits_the_end_of_an_aligned_dimension";
        let mut d = started(Kind::DimAligned, &[V2::new(0, 0)]);
        follow(&mut d, V2::new(1000, 300), true);
        assert_eq!(d.end, V2::new(1000, 0), "{label}");
        follow(&mut d, V2::new(1000, 300), false);
        assert_eq!(d.end, V2::new(1000, 300), "{label}");
    }

}
