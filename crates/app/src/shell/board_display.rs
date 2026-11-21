// Port of KiCad 10.0.8 pcbnew/tools/pcb_control.cpp (TrackDisplayMode, ViaDisplayMode, ZoneDisplayMode) and pcbnew/tools/pcb_viewer_tools.cpp (ShowPadNumbers, PadDisplayMode, GraphicOutlines, TextOutlines): the display modes of the board and footprint views.

use kelvin_engine::settings::footprint_editor_settings::new_footprint_editor_settings;
use kelvin_engine::settings::layer_ids::LAYER_RATSNEST;
use kelvin_engine::settings::pcbnew_settings::new_pcbnew_settings;
use kelvin_render::pcb::{DisplayOptions, TrackClearanceMode, ZoneDisplayMode};

use super::keymap::Action;
use super::{BOARD, FOOTPRINT, State, View};
use crate::dialogs::save_app_settings;

fn track_clearance(mode: i32) -> TrackClearanceMode {
    match mode {
        0 => TrackClearanceMode::DoNotShow,
        1 => TrackClearanceMode::ShowWhileRouting,
        3 => TrackClearanceMode::ShowWithViaWhileRoutingOrDragging,
        4 => TrackClearanceMode::ShowWithViaAlways,
        _ => TrackClearanceMode::ShowWithViaWhileRouting,
    }
}

impl State {
    pub fn board_display_options(&self) -> DisplayOptions {
        let p = &self.ui.pcbnew;
        DisplayOptions {
            net_names: p.pcb_display_net_names_mode,
            pad_clearance: p.pcb_display_pad_clearance,
            track_clearance: track_clearance(p.pcb_display_track_clearance_mode),
            pad_fill: p.pcb_display_pad_fill,
            track_fill: p.pcb_display_track_fill,
            via_fill: p.pcb_display_via_fill,
            graphics_fill: p.pcb_display_graphics_fill,
            text_fill: p.pcb_display_text_fill,
            pad_numbers: p.pcb_display_pad_numbers,
            use_via_color_for_normal_th_padstacks: p.pcb_display_pad_use_via_color_for_normal_th_padstacks,
            zone_display: self.appearance.zone_display,
            show_page_limits: p.pcb_display_show_page_borders,
            printing: false,
            plotting: false,
        }
    }

    pub fn footprint_display_options(&self) -> DisplayOptions {
        let f = &self.ui.footprint_editor;
        DisplayOptions {
            pad_fill: f.pcb_display_pad_fill,
            graphics_fill: f.pcb_display_graphics_fill,
            text_fill: f.pcb_display_text_fill,
            pad_numbers: f.pcb_display_pad_numbers,
            ..DisplayOptions::default()
        }
    }

    pub fn apply_board_display(&mut self) {
        let options = self.board_display_options();
        if let (Some(pcb), Some((_, board))) = (self.pcb.as_mut(), self.engine.as_ref().and_then(|e| e.design().board.as_ref())) {
            pcb.display(&mut self.canvases[BOARD].scene, board, options);
        }
        let options = self.footprint_display_options();
        let editor = &mut self.footprint_editor;
        if let (Some(pcb), Some(board)) = (editor.pcb.as_mut(), editor.board.as_ref()) {
            pcb.display(&mut self.canvases[FOOTPRINT].scene, board, options);
        }
        self.emphasize();
    }

    pub fn toggle_ratsnest(&mut self) {
        let p = &mut self.ui.pcbnew;
        p.pcb_display_ratsnest_global = !p.pcb_display_ratsnest_global;
        let shown = p.pcb_display_ratsnest_global;
        save_app_settings(new_pcbnew_settings, &self.ui.pcbnew);
        self.appearance.set_visible(LAYER_RATSNEST, shown);
        self.show_appearance();
    }

    pub fn display_mode(&mut self, action: Action) {
        let in_footprint = self.ui.view == View::Footprint;
        let zone = match action {
            Action::ZoneFilled => Some(ZoneDisplayMode::ShowFilled),
            Action::ZoneOutline => Some(ZoneDisplayMode::ShowZoneOutline),
            Action::ZoneFractured => Some(ZoneDisplayMode::ShowFractureBorders),
            Action::ZoneTriangulated => Some(ZoneDisplayMode::ShowTriangulation),
            Action::ZoneToggle => Some(if self.appearance.zone_display == ZoneDisplayMode::ShowFilled { ZoneDisplayMode::ShowZoneOutline } else { ZoneDisplayMode::ShowFilled }),
            _ => None,
        };
        if let Some(mode) = zone {
            if in_footprint {
                return;
            }
            self.appearance.zone_display = mode;
        } else if in_footprint {
            let f = &mut self.ui.footprint_editor;
            let flag = match action {
                Action::SketchPads => &mut f.pcb_display_pad_fill,
                Action::SketchGraphics => &mut f.pcb_display_graphics_fill,
                Action::SketchText => &mut f.pcb_display_text_fill,
                Action::ShowPadNumbers => &mut f.pcb_display_pad_numbers,
                _ => return,
            };
            *flag = !*flag;
            save_app_settings(new_footprint_editor_settings, &self.ui.footprint_editor);
        } else {
            let p = &mut self.ui.pcbnew;
            let flag = match action {
                Action::SketchPads => &mut p.pcb_display_pad_fill,
                Action::SketchVias => &mut p.pcb_display_via_fill,
                Action::SketchTracks => &mut p.pcb_display_track_fill,
                Action::SketchGraphics => &mut p.pcb_display_graphics_fill,
                Action::SketchText => &mut p.pcb_display_text_fill,
                Action::ShowPadNumbers => &mut p.pcb_display_pad_numbers,
                _ => return,
            };
            *flag = !*flag;
            save_app_settings(new_pcbnew_settings, &self.ui.pcbnew);
        }
        self.apply_board_display();
    }

    pub fn board_display_checked(&self, action: Action) -> Option<bool> {
        let p = &self.ui.pcbnew;
        let f = &self.ui.footprint_editor;
        let in_footprint = self.ui.view == View::Footprint;
        let zone = self.appearance.zone_display;
        Some(match action {
            Action::SketchPads => !if in_footprint { f.pcb_display_pad_fill } else { p.pcb_display_pad_fill },
            Action::SketchGraphics => !if in_footprint { f.pcb_display_graphics_fill } else { p.pcb_display_graphics_fill },
            Action::SketchText => !if in_footprint { f.pcb_display_text_fill } else { p.pcb_display_text_fill },
            Action::ShowPadNumbers => {
                if in_footprint {
                    f.pcb_display_pad_numbers
                } else {
                    p.pcb_display_pad_numbers
                }
            }
            Action::SketchVias => !p.pcb_display_via_fill,
            Action::SketchTracks => !p.pcb_display_track_fill,
            Action::ZoneFilled => zone == ZoneDisplayMode::ShowFilled,
            Action::ZoneOutline => zone == ZoneDisplayMode::ShowZoneOutline,
            Action::ZoneFractured => zone == ZoneDisplayMode::ShowFractureBorders,
            Action::ZoneTriangulated => zone == ZoneDisplayMode::ShowTriangulation,
            _ => return None,
        })
    }
}
