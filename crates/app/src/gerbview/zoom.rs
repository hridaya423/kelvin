use kelvin_engine::settings::gerbview_settings::new_gerbview_settings;

use crate::dialogs::app_settings;
use crate::shell::{GERBER, State};

const SCREEN_DPI: f64 = 91.0;
const IU_PER_MM: f64 = 1e5;
const MM_PER_INCH: f64 = 25.4;

pub fn zoom_factor(points_per_unit: f64) -> f64 {
    points_per_unit * IU_PER_MM * MM_PER_INCH / SCREEN_DPI
}

fn points_per_unit(zoom: f64) -> f64 {
    zoom * SCREEN_DPI / (IU_PER_MM * MM_PER_INCH)
}

impl State {
    pub fn gerber_zoom_factors(&self) -> Vec<f64> {
        app_settings(new_gerbview_settings).base.window.inner.zoom_factors.clone()
    }

    pub fn gerber_zoom_indicator(&self) -> f64 {
        zoom_factor(self.canvases[GERBER].points_per_nm)
    }

    pub fn zoom_gerber_preset(&mut self, index: usize) {
        let Some(&factor) = self.gerber_zoom_factors().get(index) else { return };
        let canvas = &mut self.canvases[GERBER];
        canvas.jump_to((canvas.center, points_per_unit(factor)));
        self.show_gerbers();
    }
}
