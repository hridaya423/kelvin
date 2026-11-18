// Port of KiCad 10.0.8 pcbnew/plot_brditems_plotter.cpp (the PCB_TEXTBOX_T cases of PlotBoardGraphicItem and
// PlotFootprintGraphicItems).

use crate::pcb::shape::Shape;
use crate::pcb::text::Text;
use crate::pcb::textbox::TextBox;
use crate::pcb::textbox_geom::textbox_draw_pos;
use crate::pcb::text_vars::textbox_shown_text;
use crate::plot::plotter::PlotTextMode;

use super::brditems::BrdItemsPlotter;

impl BrdItemsPlotter<'_> {
    /// The `PCB_TEXTBOX_T` case: the text, then the border when it is enabled.
    pub fn plot_textbox(&mut self, textbox: &TextBox, footprint: Option<usize>) {
        self.out.p().set_text_mode(PlotTextMode::Stroke);
        let board = self.board;
        let shown = textbox_shown_text(board, footprint.map(|index| &board.footprints[index]), textbox, 0);
        self.plot_textbox_text(textbox, &shown);
        if textbox.border_enabled {
            let mut shape = Shape::new(textbox.shape.shape);
            shape.base = textbox.shape.clone();
            shape.layer = textbox.layer;
            self.plot_shape(&shape, footprint);
        }
        self.out.p().set_text_mode(self.opts.text_mode);
    }

    /// `PlotText` of a text box or a table cell, with its shown text.
    pub(super) fn plot_textbox_text(&mut self, textbox: &TextBox, shown: &str) {
        if textbox.knockout {
            todo!("PlotText of a knockout text box needs PCB_TEXTBOX::TransformTextToPolySet");
        }
        let mut text = Text { base: textbox.text.clone(), layer: textbox.layer, knockout: false, locked: textbox.locked, uuid: textbox.uuid };
        text.base.pos = textbox_draw_pos(self.board, textbox, false);
        text.base.multiline = true;
        self.plot_shown_text(&text, shown, textbox.text.angle, false, textbox.layer, false, false);
    }
}
