// Port of KiCad 10.0.8 pcbnew/exporters/step/step_pcb_model.cpp (MakeShapes: the planar faces of BRepPrimAPI_MakePrism of a polygon set).

use super::mesh::{contour_points, signed_area, Point};
use super::model::Solid;
use crate::geom::V2;

pub struct FaceSpec {
    pub loops: Vec<Vec<Point>>,
    pub normal: Point,
    pub reference: Point,
}

pub fn prism_faces(solid: &Solid, origin: V2) -> (Vec<FaceSpec>, bool) {
    let flat = solid.thickness == 0.0;
    let (low, high) = (solid.z.min(solid.z + solid.thickness), solid.z.max(solid.z + solid.thickness));
    let mut faces = Vec::new();
    for polygon in solid.polygons.cpolygons() {
        let mut traversals: Vec<Vec<[f64; 2]>> = Vec::new();
        for (index, chain) in polygon.iter().enumerate() {
            let mut points = contour_points(chain, origin);
            if points.len() < 3 {
                if index == 0 {
                    break;
                }
                continue;
            }
            if (signed_area(&points) > 0.0) != (index == 0) {
                points.reverse();
            }
            traversals.push(points);
        }
        if traversals.is_empty() {
            continue;
        }
        let ring = |points: &Vec<[f64; 2]>, z: f64| -> Vec<Point> { points.iter().map(|p| [p[0], p[1], z]).collect() };
        let top: Vec<Vec<Point>> = traversals.iter().map(|points| ring(points, high)).collect();
        if flat {
            if !solid.thickness.is_sign_negative() {
                faces.push(FaceSpec { loops: top, normal: [0.0, 0.0, 1.0], reference: [1.0, 0.0, 0.0] });
            } else {
                let reversed: Vec<Vec<Point>> = top.iter().map(|points| points.iter().rev().copied().collect()).collect();
                faces.push(FaceSpec { loops: reversed, normal: [0.0, 0.0, -1.0], reference: [1.0, 0.0, 0.0] });
            }
            continue;
        }
        faces.push(FaceSpec { loops: top, normal: [0.0, 0.0, 1.0], reference: [1.0, 0.0, 0.0] });
        let bottom: Vec<Vec<Point>> = traversals.iter().map(|points| ring(points, low).into_iter().rev().collect()).collect();
        faces.push(FaceSpec { loops: bottom, normal: [0.0, 0.0, -1.0], reference: [1.0, 0.0, 0.0] });
        for points in &traversals {
            for index in 0..points.len() {
                let (a, b) = (points[index], points[(index + 1) % points.len()]);
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let length = (dx * dx + dy * dy).sqrt();
                if length == 0.0 {
                    continue;
                }
                let quad = vec![[a[0], a[1], low], [b[0], b[1], low], [b[0], b[1], high], [a[0], a[1], high]];
                faces.push(FaceSpec { loops: vec![quad], normal: [dy / length, -dx / length, 0.0], reference: [dx / length, dy / length, 0.0] });
            }
        }
    }
    (faces, flat)
}
