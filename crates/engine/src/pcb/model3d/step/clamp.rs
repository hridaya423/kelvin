use truck_meshalgo::prelude::Cut;
use truck_stepio::r#in::alias::{Curve3D, Surface};

macro_rules! clamp_domain {
    ($surface:expr) => {{
        let surface = $surface;
        let degree = surface.udegree();
        if !surface.uknot_vec().is_clamped(degree) {
            let (low, high) = (surface.uknot(degree), surface.uknot(surface.uknot_vec().len() - degree - 1));
            *surface = surface.ucut(low);
            surface.ucut(high);
        }
        let degree = surface.vdegree();
        if !surface.vknot_vec().is_clamped(degree) {
            let (low, high) = (surface.vknot(degree), surface.vknot(surface.vknot_vec().len() - degree - 1));
            *surface = surface.vcut(low);
            surface.vcut(high);
        }
    }};
}

pub fn clamp_surface(surface: &mut Surface) {
    match surface {
        Surface::BSplineSurface(surface) => clamp_domain!(&mut **surface),
        Surface::NurbsSurface(surface) => clamp_domain!(surface.non_rationalized_mut()),
        Surface::ElementarySurface(_) | Surface::SweptCurve(_) => {}
    }
}

macro_rules! clamp_range {
    ($curve:expr) => {{
        let curve = $curve;
        if !curve.is_clamped() {
            let degree = curve.degree();
            let (low, high) = (curve.knot(degree), curve.knot(curve.knot_vec().len() - degree - 1));
            *curve = curve.cut(low);
            curve.cut(high);
        }
    }};
}

pub fn clamp_curve(curve: &mut Curve3D) {
    match curve {
        Curve3D::BSplineCurve(curve) => clamp_range!(curve),
        Curve3D::NurbsCurve(curve) => clamp_range!(curve),
        Curve3D::Line(_) | Curve3D::Polyline(_) | Curve3D::Conic(_) | Curve3D::PCurve(_) => {}
    }
}
