// Port of KiCad 10.0.8 gerbview/tools/gerbview_inspection_tool.cpp (MeasureTool) and common/preview_items/ruler_item.cpp (the distance, delta and angle that the ruler shows).

use kelvin_engine::geom::V2;
use kelvin_render::{Handle, LayerId, LayerStyle, Shape};
use rune::LiveText;

use super::super::model::length;
use super::super::{GERBER, State};

const NM_PER_IU: i64 = 10;
const PROMPT: &str = "Click to start measuring";

pub struct Measure {
    pub origin: Option<V2>,
    pub end: V2,
    pub fixed: bool,
    pub text: LiveText,
}

pub struct Ruler {
    layer: LayerId,
    line: Option<Handle>,
}

impl State {
    pub fn toggle_measure(&mut self) {
        self.draw_ruler(None);
        self.gerbview.measure = match self.gerbview.measure.take() {
            Some(_) => None,
            None => Some(Measure { origin: None, end: V2::ZERO, fixed: false, text: LiveText::new(PROMPT) }),
        };
    }

    pub fn measure_click(&mut self, at: V2) {
        let Some(m) = self.gerbview.measure.as_mut() else { return };
        if m.origin.is_none() || m.fixed {
            m.origin = Some(at);
            m.fixed = false;
        } else {
            m.fixed = true;
        }
        m.end = at;
        self.update_ruler();
    }

    /// `IsCancelInteractive`: the first cancel drops the ruler, the second leaves the tool.
    pub fn cancel_measure(&mut self) -> bool {
        let Some(m) = self.gerbview.measure.as_mut() else { return false };
        if m.origin.take().is_some() {
            m.fixed = false;
            m.text.set(PROMPT);
        } else {
            self.gerbview.measure = None;
        }
        self.draw_ruler(None);
        true
    }

    pub fn track_measure(&mut self) -> bool {
        let (Some(m), Some(p)) = (self.gerbview.measure.as_mut(), self.ui.pointer) else { return false };
        if m.origin.is_none() || m.fixed {
            return false;
        }
        let w = self.canvases[GERBER].world_at([f64::from(p[0]), f64::from(p[1])]);
        let end = V2::new(w[0].round() as i32, w[1].round() as i32);
        if end == m.end {
            return false;
        }
        m.end = end;
        self.update_ruler();
        true
    }

    fn update_ruler(&mut self) {
        let Some(m) = self.gerbview.measure.as_ref() else { return };
        let Some(origin) = m.origin else { return };
        let units = self.doc.cursor.units;
        let dx = i64::from(m.end.x - origin.x) * NM_PER_IU;
        let dy = i64::from(origin.y - m.end.y) * NM_PER_IU;
        let distance = (dx as f64).hypot(dy as f64).round() as i64;
        let angle = (dy as f64).atan2(dx as f64).to_degrees();
        let (d, unit) = length(distance, units);
        m.text.set(format!("D {d} {unit}   \u{394}X {}   \u{394}Y {}   {angle:.1}\u{b0}", length(dx, units).0, length(dy, units).0));
        let end = m.end;
        self.draw_ruler(Some((origin, end)));
    }

    fn draw_ruler(&mut self, line: Option<(V2, V2)>) {
        let scene = &mut self.canvases[GERBER].scene;
        let ruler = self.gerbview.ruler.get_or_insert_with(|| Ruler { layer: scene.add_layer(LayerStyle { color: [1.0; 3], opacity: 1.0, visible: true }), line: None });
        match (ruler.line, line) {
            (Some(h), Some((a, b))) => scene.replace(h, &Shape::Hairline { a, b }),
            (Some(h), None) => {
                scene.remove(h);
                ruler.line = None;
            }
            (None, Some((a, b))) => ruler.line = Some(scene.insert(ruler.layer, &Shape::Hairline { a, b })),
            (None, None) => {}
        }
    }
}
