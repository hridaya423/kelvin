use truck_stepio::r#in::alias::Surface;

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
