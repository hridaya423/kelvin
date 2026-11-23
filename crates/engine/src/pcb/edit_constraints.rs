// Port of KiCad 10.0.8 common/tool/edit_constraints.cpp (EC_VERTICAL, EC_HORIZONTAL, EC_45DEGREE, EC_90DEGREE, EC_LINE, EC_CIRCLE)
// and pcbnew/tools/pcb_point_editor.cpp (getConstraintDirections): the constraints of a point of the point editor.

use crate::geom::V2;
use crate::geom::eda_angle::EdaAngle;
use crate::geom::geometry_utils::{get_vector_snapped45, get_vector_snapped90};
use crate::geom::seg::Seg;
use crate::geom::trigo::rotate_point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditConstraint {
    Vertical { constrainer: V2 },
    Horizontal { constrainer: V2 },
    Deg45 { constrainer: V2 },
    Deg90 { constrainer: V2 },
    Line { constrainer: V2, line: V2 },
    Circle { center: V2, end: V2 },
}

impl EditConstraint {
    pub fn line(constrained: V2, constrainer: V2) -> EditConstraint {
        EditConstraint::Line { constrainer, line: constrained - constrainer }
    }

    pub fn apply(self, handle: V2, snap_to_grid: bool, align_grid: &dyn Fn(V2) -> V2) -> V2 {
        match self {
            EditConstraint::Vertical { constrainer } => {
                let point = if snap_to_grid { align_grid(handle) } else { handle };
                V2::new(constrainer.x, point.y)
            }
            EditConstraint::Horizontal { constrainer } => {
                let point = if snap_to_grid { align_grid(handle) } else { handle };
                V2::new(point.x, constrainer.y)
            }
            EditConstraint::Deg45 { constrainer } => {
                let line_vector = get_vector_snapped45(handle - constrainer, false);
                if snap_to_grid && (line_vector.x == 0 || line_vector.y == 0) {
                    let snap = align_grid(constrainer + line_vector);
                    if line_vector.x == 0 { V2::new(constrainer.x, snap.y) } else { V2::new(snap.x, constrainer.y) }
                } else {
                    constrainer + line_vector
                }
            }
            EditConstraint::Deg90 { constrainer } => {
                let line_vector = get_vector_snapped90(handle - constrainer);
                if snap_to_grid {
                    let snap = align_grid(constrainer + line_vector);
                    if line_vector.x == 0 { V2::new(constrainer.x, snap.y) } else { V2::new(snap.x, constrainer.y) }
                } else {
                    constrainer + line_vector
                }
            }
            EditConstraint::Line { constrainer, line } => {
                let main = Seg::new(constrainer, constrainer + line);
                let mut position = handle;
                if snap_to_grid && (line.x == 0 || line.y == 0) {
                    let snapped = align_grid(position);
                    position = if line.x == 0 { V2::new(position.x, snapped.y) } else { V2::new(snapped.x, position.y) };
                }
                let projection = Seg::new(position, position + line.perpendicular());
                projection.intersect_lines(&main).unwrap_or(position)
            }
            EditConstraint::Circle { center, end } => {
                let center_to_end = end - center;
                let center_to_point = handle - center;
                let radius = center_to_end.euclidean_norm();
                let angle = EdaAngle::from_vector(center_to_point);
                let mut new_line = V2::new(radius, 0);
                rotate_point(&mut new_line, -angle);
                center + new_line
            }
        }
    }

    pub fn directions(self) -> Vec<V2> {
        let mut directions = Vec::new();
        let mut push = |direction: V2| {
            if direction.x != 0 || direction.y != 0 {
                directions.push(direction);
            }
        };
        match self {
            EditConstraint::Deg90 { .. } => {
                push(V2::new(1, 0));
                push(V2::new(0, 1));
            }
            EditConstraint::Deg45 { .. } => {
                push(V2::new(1, 0));
                push(V2::new(0, 1));
                push(V2::new(1, 1));
                push(V2::new(1, -1));
            }
            EditConstraint::Vertical { .. } => push(V2::new(0, 1)),
            EditConstraint::Horizontal { .. } => push(V2::new(1, 0)),
            EditConstraint::Line { line, .. } => push(line),
            EditConstraint::Circle { .. } => {}
        }
        directions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(at: V2) -> V2 {
        V2::new((f64::from(at.x) / 100.0).round() as i32 * 100, (f64::from(at.y) / 100.0).round() as i32 * 100)
    }

    #[test]
    fn vertical_and_horizontal_keep_one_coordinate_of_the_constrainer_and_grid_the_other() {
        let origin = V2::new(1000, 2000);
        assert_eq!(EditConstraint::Vertical { constrainer: origin }.apply(V2::new(1234, 2149), true, &grid), V2::new(1000, 2100));
        assert_eq!(EditConstraint::Horizontal { constrainer: origin }.apply(V2::new(1234, 2149), false, &grid), V2::new(1234, 2000));
    }

    #[test]
    fn the_45_and_90_degree_constraints_snap_the_vector_from_the_constrainer() {
        let origin = V2::new(0, 0);
        assert_eq!(EditConstraint::Deg45 { constrainer: origin }.apply(V2::new(1000, 900), false, &grid), V2::new(1000, 1000), "near the diagonal");
        assert_eq!(EditConstraint::Deg45 { constrainer: origin }.apply(V2::new(1049, 120), true, &grid), V2::new(1000, 0), "near the axis the grid aligns the free coordinate");
        assert_eq!(EditConstraint::Deg90 { constrainer: origin }.apply(V2::new(1049, 600), false, &grid), V2::new(1049, 0));
        assert_eq!(EditConstraint::Deg90 { constrainer: origin }.apply(V2::new(300, 1049), true, &grid), V2::new(0, 1000));
    }

    #[test]
    fn the_line_constraint_projects_the_handle_on_the_line_and_the_circle_keeps_the_radius() {
        let line = EditConstraint::line(V2::new(1000, 1000), V2::new(0, 0));
        assert_eq!(line.apply(V2::new(2000, 1000), false, &grid), V2::new(1500, 1500));
        assert_eq!(line.directions(), vec![V2::new(1000, 1000)]);
        let circle = EditConstraint::Circle { center: V2::new(0, 0), end: V2::new(1000, 0) };
        assert_eq!(circle.apply(V2::new(0, 3000), false, &grid), V2::new(0, 1000));
        assert!(circle.directions().is_empty());
    }

    #[test]
    fn the_directions_of_a_constraint_are_the_snap_line_directions() {
        let origin = V2::new(0, 0);
        assert_eq!(EditConstraint::Deg90 { constrainer: origin }.directions(), vec![V2::new(1, 0), V2::new(0, 1)]);
        assert_eq!(EditConstraint::Deg45 { constrainer: origin }.directions().len(), 4);
        assert_eq!(EditConstraint::Vertical { constrainer: origin }.directions(), vec![V2::new(0, 1)]);
        assert_eq!(EditConstraint::Horizontal { constrainer: origin }.directions(), vec![V2::new(1, 0)]);
        assert!(EditConstraint::line(origin, origin).directions().is_empty(), "a zero line has no direction");
    }
}
