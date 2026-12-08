// Port of KiCad 10.0.8 eeschema/sch_edit_frame.cpp (StartCrossProbeFlash, OnCrossProbeFlashTimer) and pcbnew/pcb_edit_frame.cpp (StartCrossProbeFlash, OnCrossProbeFlashTimer): the selection of a cross-probe clears and returns every 500 ms and ends restored.

use std::collections::HashSet;

use kelvin_engine::kiid::Kiid;

use super::State;

const PERIOD_SECONDS: f64 = 0.5;
const LAST_PHASE: u32 = 6;

pub struct CrossFlash {
    items: HashSet<Kiid>,
    phase: u32,
    due: f64,
}

impl State {
    pub(super) fn start_cross_flash(&mut self) {
        if !self.cross_probing().cross_probing_flash_selection || self.selected.is_empty() {
            return;
        }
        self.cross_flash = Some(CrossFlash { items: HashSet::clone(&self.selected), phase: 0, due: self.ui.now + PERIOD_SECONDS });
    }

    #[cfg(test)]
    pub(super) fn cross_flash_running(&self) -> bool {
        self.cross_flash.is_some()
    }

    pub(super) fn tick_cross_flash(&mut self, now: f64) -> bool {
        let Some(flash) = self.cross_flash.as_mut().filter(|flash| now >= flash.due) else { return false };
        flash.due = now + PERIOD_SECONDS;
        let items = flash.items.clone();
        let restored = flash.phase % 2 == 1;
        flash.phase += 1;
        let finished = flash.phase > LAST_PHASE;
        if finished {
            self.cross_flash = None;
        }
        self.set_selection(if restored || finished { items } else { HashSet::new() });
        true
    }
}
