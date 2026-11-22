// Port of KiCad 10.0.8 common/tool/common_tools.cpp (COMMON_TOOLS::GridPreset, ZoomPreset, doZoomToPreset, CenterContents, doCenter).

use super::{State, View, grid_slot};

const SCREEN_DPI: f64 = 91.0;
const MM_PER_INCH: f64 = 25.4;

impl State {
    pub fn grid_preset(&mut self, index: i64) {
        let slot = grid_slot(self.ui.view);
        let count = self.ui.grids[slot].len();
        if count == 0 {
            return;
        }
        self.ui.grid[slot] = index.clamp(0, count as i64 - 1) as usize;
        self.grid_feedback();
    }

    pub fn zoom_factors(&self) -> Vec<f64> {
        match self.ui.view {
            View::Board | View::Footprint => self.ui.pcbnew.base.window.inner.zoom_factors.clone(),
            View::Schematic | View::Symbol => self.ui.eeschema.base.window.inner.zoom_factors.clone(),
            View::Gerber => self.gerber_zoom_factors(),
            View::Board3d => Vec::new(),
        }
    }

    pub fn points_per_nm_of_zoom(&self, factor: f64) -> f64 {
        let (iu_per_mm, nm_per_iu) = match self.ui.view {
            View::Schematic | View::Symbol => (1e4, 100.0),
            _ => (1e6, 1.0),
        };
        factor * SCREEN_DPI / (iu_per_mm * MM_PER_INCH) / nm_per_iu
    }

    pub fn zoom_preset(&mut self, index: usize) {
        if index == 0 {
            self.fit(self.ui.view, true);
            return;
        }
        let Some(&factor) = self.zoom_factors().get(index - 1) else { return };
        let scale = self.points_per_nm_of_zoom(factor);
        let canvas = &mut self.canvases[self.ui.view.canvas()];
        canvas.jump_to((canvas.center, scale));
    }

    pub fn center_contents(&mut self) {
        let Some((lo, hi)) = self.view_extent(self.ui.view) else { return };
        let canvas = &mut self.canvases[self.ui.view.canvas()];
        canvas.jump_to(([(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0], canvas.points_per_nm));
    }
}
