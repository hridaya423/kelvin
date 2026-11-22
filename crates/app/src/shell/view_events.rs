// Port of KiCad 10.0.8 common/tool/common_tools.cpp (COMMON_TOOLS::GridPreset, ZoomPreset, doZoomToPreset, CenterContents, doCenter).

use super::{State, grid_slot};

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

    pub fn zoom_to_preset(&mut self, index: usize) {
        if index == 0 {
            self.fit(self.ui.view, true);
            return;
        }
        self.zoom_preset(index - 1);
    }

    pub fn center_contents(&mut self) {
        let Some((lo, hi)) = self.view_extent(self.ui.view) else { return };
        let canvas = &mut self.canvases[self.ui.view.canvas()];
        canvas.jump_to(([(f64::from(lo.x) + f64::from(hi.x)) / 2.0, (f64::from(lo.y) + f64::from(hi.y)) / 2.0], canvas.points_per_nm));
    }
}
