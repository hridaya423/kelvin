// Port of KiCad 10.0.8 gerbview/gerbview_painter.cpp (drawFlashedShape, the GBR_ARC and GBR_SEGMENT cases) onto Kelvin scene shapes.

use kelvin_engine::geom::V2;
use kelvin_engine::geom::shape_poly_set::ShapePolySet;
use kelvin_engine::gerber::Geo;

use crate::scene::Shape;

const ARC_ERROR: f64 = 500.0;

fn point(p: [f64; 2]) -> V2 {
    V2::new(p[0].round() as i32, p[1].round() as i32)
}

fn on_circle(c: [f64; 2], r: f64, degrees: f64) -> [f64; 2] {
    let radians = degrees.to_radians();
    [c[0] + r * radians.cos(), c[1] + r * radians.sin()]
}

fn width(half: f64) -> i32 {
    (2.0 * half).round() as i32
}

pub fn of(geo: &Geo, out: &mut Vec<Shape>) {
    match geo {
        Geo::Disc { c, r } => out.push(Shape::Circle { center: point(*c), radius: r.round() as i32 }),
        Geo::Capsule { a, b, r } => out.push(Shape::Segment { a: point(*a), b: point(*b), width: width(*r) }),
        Geo::Polygon(points) => out.push(Shape::Polygon { outline: points.iter().map(|p| point(*p)).collect(), holes: Vec::new() }),
        Geo::Annulus { c, inner, outer } => out.push(Shape::Ring { center: point(*c), radius: ((inner + outer) / 2.0).round() as i32, width: (outer - inner).round() as i32 }),
        Geo::Arc { c, r, half_width, start, sweep } => {
            let (a, b) = (point(on_circle(*c, *r, *start)), point(on_circle(*c, *r, start + sweep)));
            out.push(if *sweep >= 360.0 {
                Shape::Ring { center: point(*c), radius: r.round() as i32, width: width(*half_width) }
            } else if a == b {
                Shape::Segment { a, b, width: width(*half_width) }
            } else {
                Shape::Arc { center: point(*c), radius: r.round() as i32, start: a, end: b, width: width(*half_width) }
            });
        }
        Geo::Compound(parts) if parts.iter().all(|(exposure, _)| *exposure) => {
            for (_, part) in parts {
                of(part, out);
            }
        }
        Geo::Compound(_) | Geo::Holed(..) => {
            let set = poly_set(geo);
            for polygon in set.cpolygons() {
                let mut contours = polygon.iter().map(|chain| chain.cpoints().to_vec());
                let Some(outline) = contours.next() else { continue };
                out.push(Shape::Polygon { outline, holes: contours.collect() });
            }
        }
    }
}

fn ring(c: [f64; 2], r: f64) -> Vec<V2> {
    let count = if r > ARC_ERROR { (std::f64::consts::PI / (1.0 - ARC_ERROR / r).acos()).ceil().clamp(8.0, 360.0) } else { 8.0 };
    (0..count as usize).map(|k| point(on_circle(c, r, 360.0 * k as f64 / count))).collect()
}

fn capsule(a: [f64; 2], b: [f64; 2], r: f64) -> Vec<V2> {
    let heading = (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
    let half = ring([0.0, 0.0], r).len() / 2;
    let step = 180.0 / half as f64;
    let mut points: Vec<V2> = (0..=half).map(|k| point(on_circle(b, r, heading - 90.0 + step * k as f64))).collect();
    points.extend((0..=half).map(|k| point(on_circle(a, r, heading + 90.0 + step * k as f64))));
    points
}

fn contours(geo: &Geo) -> Vec<Vec<V2>> {
    match geo {
        Geo::Disc { c, r } => vec![ring(*c, *r)],
        Geo::Capsule { a, b, r } => vec![capsule(*a, *b, *r)],
        Geo::Polygon(points) => vec![points.iter().map(|p| point(*p)).collect()],
        _ => Vec::new(),
    }
}

fn simple(rings: Vec<Vec<V2>>) -> ShapePolySet {
    let mut set = ShapePolySet::default();
    for ring in rings {
        let outline = set.new_outline();
        for p in ring {
            set.append(p, outline, -1);
        }
    }
    set
}

fn poly_set(geo: &Geo) -> ShapePolySet {
    match geo {
        Geo::Annulus { c, inner, outer } => {
            let mut set = simple(vec![ring(*c, *outer)]);
            set.boolean_subtract(&simple(vec![ring(*c, *inner)]));
            set
        }
        Geo::Holed(shape, hole) => {
            let mut set = poly_set(shape);
            set.boolean_subtract(&poly_set(hole));
            set
        }
        Geo::Compound(parts) => {
            let mut set = ShapePolySet::default();
            for (exposure, part) in parts {
                let part = poly_set(part);
                if *exposure { set.boolean_add(&part) } else { set.boolean_subtract(&part) }
            }
            set
        }
        _ => simple(contours(geo)),
    }
}
