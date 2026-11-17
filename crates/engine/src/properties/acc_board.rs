// Getters and setters of BOARD_ITEM, BOARD_CONNECTED_ITEM, PCB_TEXT, PCB_SHAPE, PCB_TRACK, PCB_VIA and FOOTPRINT (pcbnew/board_item.cpp, board_connected_item.cpp, pcb_text.cpp, pcb_shape.cpp, pcb_track.cpp, footprint.cpp).

use crate::geom::V2;
use crate::pcb::footprint::{FP_BOARD_ONLY, FP_DNP, FP_EXCLUDE_FROM_BOM, FP_EXCLUDE_FROM_POS_FILES, Footprint};
use crate::pcb::layer::{B_CU, F_CU, PcbLayerId};
use crate::pcb::padstack::PadstackMode;
use crate::pcb::track::Via;
use crate::pcb::trigo::{EdaAngle, calc_arc_center};

use super::access::*;
use super::core::Accessor;
use super::item::{ItemMut, ItemRef};
use super::value::Value;

pub fn accessor(class: &str, name: &str) -> Option<Accessor> {
    match class {
        "BOARD_ITEM" => board_item(name),
        "BOARD_CONNECTED_ITEM" => board_connected_item(name),
        "PCB_TEXT" => pcb_text(name),
        "PCB_TEXTBOX" if name == "Knockout" => pcb_text(name),
        "PCB_SHAPE" => pcb_shape(name),
        "PCB_TRACK" => pcb_track(name),
        "PCB_VIA" => pcb_via(name),
        "FOOTPRINT" => footprint(name),
        _ => None,
    }
}

/// `BOARD_ITEM::GetPosition`.
pub fn position(item: &ItemRef) -> Option<V2> {
    Some(match item {
        ItemRef::Footprint(f) => f.pos,
        ItemRef::Pad(p) => p.pos,
        ItemRef::PcbShape(s) => shape_position(&s.base),
        ItemRef::PcbText(t) => t.base.pos,
        ItemRef::PcbField(f) => f.text.base.pos,
        ItemRef::PcbTextBox(t) => shape_position(&t.shape),
        ItemRef::PcbTable(t) => shape_position(&t.cells.first()?.textbox.shape),
        ItemRef::Track(t) if t.mid.is_some() => calc_arc_center(t.start, t.mid?, t.end),
        ItemRef::Track(t) => t.start,
        ItemRef::Via(v) => v.pos,
        ItemRef::Dimension(d) => d.start,
        ItemRef::ReferenceImage(i) => i.pos,
        ItemRef::Barcode(b) => b.pos,
        ItemRef::Target(t) => t.pos,
        ItemRef::TuningPattern(g) => g.pattern.origin,
        ItemRef::Point(p) => p.pos,
        _ => return None,
    })
}

fn shape_position(shape: &crate::pcb::shape::EdaShape) -> V2 {
    use crate::pcb::shape::ShapeType;
    match shape.shape {
        ShapeType::Arc => shape.arc_center,
        ShapeType::Poly => crate::pcb::shape::poly_set_vertices(&shape.poly).next().unwrap_or_default(),
        _ => shape.start,
    }
}

fn set_position(item: &mut ItemMut, pos: V2) {
    match item {
        ItemMut::Footprint(f) => f.set_position(pos),
        ItemMut::Pad(p) => p.pos = pos,
        ItemMut::PcbShape(s) => {
            let delta = pos - shape_position(&s.base);
            s.base.move_by(delta);
        }
        ItemMut::PcbText(t) => t.base.pos = pos,
        ItemMut::PcbField(f) => f.text.base.pos = pos,
        ItemMut::PcbTextBox(t) => {
            let delta = pos - shape_position(&t.shape);
            t.shape.move_by(delta);
            t.text.pos = t.text.pos + delta;
        }
        ItemMut::Track(t) if t.mid.is_some() => {
            let delta = pos - calc_arc_center(t.start, t.mid.unwrap_or_default(), t.end);
            t.start = t.start + delta;
        }
        ItemMut::Track(t) => t.start = pos,
        ItemMut::Via(v) => v.pos = pos,
        ItemMut::Dimension(d) => d.start = pos,
        ItemMut::ReferenceImage(i) => i.pos = pos,
        ItemMut::Barcode(b) => b.pos = pos,
        ItemMut::Target(t) => t.pos = pos,
        ItemMut::TuningPattern(g) => g.pattern.origin = pos,
        ItemMut::Point(p) => p.pos = pos,
        _ => wrong_item(),
    }
}

pub fn layer(item: &ItemRef) -> Option<PcbLayerId> {
    Some(match item {
        ItemRef::Footprint(f) => f.layer,
        ItemRef::PcbShape(s) => s.layer,
        ItemRef::PcbText(t) => t.layer,
        ItemRef::PcbField(f) => f.text.layer,
        ItemRef::PcbTextBox(t) => t.layer,
        ItemRef::PcbTableCell(c) => c.textbox.layer,
        ItemRef::PcbTable(t) => t.layer,
        ItemRef::Track(t) => t.layer,
        ItemRef::Via(v) => v.padstack.drill.start,
        ItemRef::Zone(z) => z.first_layer(),
        ItemRef::Dimension(d) => d.text.layer,
        ItemRef::ReferenceImage(i) => i.layer,
        ItemRef::Barcode(b) => b.layer,
        ItemRef::Target(t) => t.layer,
        ItemRef::TuningPattern(g) => g.layer,
        ItemRef::Point(p) => p.layer,
        _ => return None,
    })
}

fn set_layer(item: &mut ItemMut, layer: PcbLayerId) {
    match item {
        ItemMut::Footprint(f) => f.layer = layer,
        ItemMut::PcbShape(s) => s.set_layer(layer),
        ItemMut::PcbText(t) => t.layer = layer,
        ItemMut::PcbField(f) => f.text.layer = layer,
        ItemMut::PcbTextBox(t) => t.layer = layer,
        ItemMut::PcbTableCell(c) => c.textbox.layer = layer,
        ItemMut::PcbTable(t) => t.layer = layer,
        ItemMut::Track(t) => t.layer = layer,
        ItemMut::Via(v) => v.padstack.drill.start = layer,
        ItemMut::Dimension(d) => d.text.layer = layer,
        ItemMut::ReferenceImage(i) => i.layer = layer,
        ItemMut::Barcode(b) => b.layer = layer,
        ItemMut::Target(t) => t.layer = layer,
        ItemMut::TuningPattern(g) => g.layer = layer,
        ItemMut::Point(p) => p.layer = layer,
        _ => wrong_item(),
    }
}

fn locked(item: &ItemRef) -> Option<bool> {
    Some(match item {
        ItemRef::Footprint(f) => f.locked,
        ItemRef::PcbShape(s) => s.locked,
        ItemRef::PcbText(t) => t.locked,
        ItemRef::PcbField(f) => f.text.locked,
        ItemRef::PcbTextBox(t) => t.locked,
        ItemRef::PcbTableCell(c) => c.textbox.locked,
        ItemRef::PcbTable(t) => t.locked,
        ItemRef::Track(t) => t.locked,
        ItemRef::Via(v) => v.locked,
        ItemRef::Zone(z) => z.locked,
        ItemRef::Dimension(d) => d.text.locked,
        ItemRef::PcbGroup(g) => g.locked,
        ItemRef::ReferenceImage(i) => i.locked,
        ItemRef::Barcode(b) => b.locked,
        ItemRef::TuningPattern(g) => g.locked,
        _ => return None,
    })
}

fn set_locked(item: &mut ItemMut, flag: bool) {
    match item {
        ItemMut::Footprint(f) => f.locked = flag,
        ItemMut::PcbShape(s) => s.locked = flag,
        ItemMut::PcbText(t) => t.locked = flag,
        ItemMut::PcbField(f) => f.text.locked = flag,
        ItemMut::PcbTextBox(t) => t.locked = flag,
        ItemMut::PcbTableCell(c) => c.textbox.locked = flag,
        ItemMut::PcbTable(t) => t.locked = flag,
        ItemMut::Track(t) => t.locked = flag,
        ItemMut::Via(v) => v.locked = flag,
        ItemMut::Zone(z) => z.locked = flag,
        ItemMut::Dimension(d) => d.text.locked = flag,
        ItemMut::PcbGroup(g) => g.locked = flag,
        ItemMut::ReferenceImage(i) => i.locked = flag,
        ItemMut::Barcode(b) => b.locked = flag,
        ItemMut::TuningPattern(g) => g.locked = flag,
        _ => wrong_item(),
    }
}

const NO_LOCK: &str = "the model keeps no locked flag for this item kind";

fn board_item(name: &str) -> Option<Accessor> {
    match name {
        "Parent" => partial_read_only(|_, _| unported("the parent of an item: the model holds no back reference"), "the parent of an item: the model holds no back reference"),
        "Position X" => partial(
            |_, i| position(i).map(|p| Value::Int(p.x)).ok_or(()).or_else(|_| unported("a position for this item kind")),
            |i, v| {
                let y = position(&i.as_ref()).map_or(0, |p| p.y);
                set_position(i, V2 { x: int(v), y });
                Ok(())
            },
            "the move of every child item (FOOTPRINT::SetPosition, PCB_GROUP::SetPosition, PCB_TABLE::SetPosition) and the arc and polygon moves of shapes",
        ),
        "Position Y" => partial(
            |_, i| position(i).map(|p| Value::Int(p.y)).ok_or(()).or_else(|_| unported("a position for this item kind")),
            |i, v| {
                let x = position(&i.as_ref()).map_or(0, |p| p.x);
                set_position(i, V2 { x, y: int(v) });
                Ok(())
            },
            "the move of every child item (FOOTPRINT::SetPosition, PCB_GROUP::SetPosition, PCB_TABLE::SetPosition) and the arc and polygon moves of shapes",
        ),
        "Layer" => partial(
            |_, i| layer(i).map(|l| Value::Enum(l.0)).ok_or(()).or_else(|_| unported("a layer for this item kind")),
            |i, v| {
                set_layer(i, PcbLayerId(int(v)));
                Ok(())
            },
            "the layer-set side effects of PCB_SHAPE::SetLayer and the flip of FOOTPRINT::SetLayerAndFlip",
        ),
        "Locked" => partial(
            |_, i| locked(i).map(Value::Bool).ok_or(()).or_else(|_| unported(NO_LOCK)),
            |i, v| {
                set_locked(i, boolean(v));
                Ok(())
            },
            NO_LOCK,
        ),
        _ => None,
    }
}

fn net_of(item: &ItemRef) -> Option<i32> {
    Some(match item {
        ItemRef::PcbShape(s) => s.net,
        ItemRef::Track(t) => t.net,
        ItemRef::Via(v) => v.net,
        ItemRef::Pad(p) => p.net,
        ItemRef::Zone(z) => z.net,
        _ => return None,
    })
}

fn teardrop<'a>(item: &'a ItemRef) -> Option<&'a crate::pcb::padstack::Teardrop> {
    match item {
        ItemRef::Pad(p) => Some(&p.teardrop),
        ItemRef::Via(v) => Some(&v.teardrop),
        _ => None,
    }
}

fn teardrop_mut<'a>(item: &'a mut ItemMut) -> Option<&'a mut crate::pcb::padstack::Teardrop> {
    match item {
        ItemMut::Pad(p) => Some(&mut p.teardrop),
        ItemMut::Via(v) => Some(&mut v.teardrop),
        _ => None,
    }
}

const NO_TEARDROP: &str = "teardrop parameters exist on pads and vias only";

fn board_connected_item(name: &str) -> Option<Accessor> {
    macro_rules! td {
        ($t:ident => $get:expr, $v:ident => $set:expr) => {
            partial(
                |_, i| teardrop(i).map(|$t| $get).ok_or(()).or_else(|_| unported(NO_TEARDROP)),
                |i, $v| {
                    if let Some($t) = teardrop_mut(i) {
                        $set
                    }
                    Ok(())
                },
                NO_TEARDROP,
            )
        };
    }
    match name {
        "Layer" => board_item("Layer"),
        "Net" => partial(
            |_, i| net_of(i).map(Value::Enum).ok_or(()).or_else(|_| unported("a net for this item kind")),
            |i, v| {
                let code = int(v);
                match i {
                    ItemMut::PcbShape(s) => s.net = code,
                    ItemMut::Track(t) => t.net = code,
                    ItemMut::Via(x) => x.net = code,
                    ItemMut::Pad(p) => p.net = code,
                    ItemMut::Zone(z) => z.net = code,
                    _ => wrong_item(),
                }
                Ok(())
            },
            "BOARD_CONNECTED_ITEM::SetNet: the net lookup in the board's net list and the connectivity update",
        ),
        "Net Class" | "NetClass" => partial_read_only(|_, _| unported("net class resolution (project net classes and net patterns)"), "net class resolution (project net classes and net patterns)"),
        "NetName" => read_only(|cx, i| {
            let code = net_of(i).map_or(0, |c| c);
            Ok(Value::Str(usize::try_from(code).ok().and_then(|c| cx.nets.get(c)).cloned().unwrap_or_default()))
        }),
        "Enable Teardrops" => td!(t => Value::Bool(t.enabled), v => t.enabled = boolean(v)),
        "Best Length Ratio" => td!(t => Value::Double(t.best_length_ratio), v => t.best_length_ratio = double(v)),
        "Max Length" => td!(t => Value::Int(t.max_len), v => t.max_len = int(v)),
        "Best Width Ratio" => td!(t => Value::Double(t.best_width_ratio), v => t.best_width_ratio = double(v)),
        "Max Width" => td!(t => Value::Int(t.max_width), v => t.max_width = int(v)),
        "Curved Teardrops" => td!(t => Value::Bool(t.curved_edges), v => t.curved_edges = boolean(v)),
        "Prefer Zone Connections" => td!(t => Value::Bool(!t.on_pads_in_zones), v => t.on_pads_in_zones = !boolean(v)),
        "Allow Teardrops To Span Two Tracks" => td!(t => Value::Bool(t.allow_two_tracks), v => t.allow_two_tracks = boolean(v)),
        "Max Width Ratio" => td!(t => Value::Double(t.filter_ratio), v => t.filter_ratio = double(v)),
        _ => None,
    }
}

fn pcb_text(name: &str) -> Option<Accessor> {
    match name {
        "Knockout" => partial(
            |_, i| match i {
                ItemRef::PcbText(t) => Ok(Value::Bool(t.knockout)),
                ItemRef::PcbTextBox(t) => Ok(Value::Bool(t.knockout)),
                ItemRef::PcbField(f) => Ok(Value::Bool(f.text.knockout)),
                ItemRef::Dimension(d) => Ok(Value::Bool(d.text.knockout)),
                ItemRef::Barcode(b) => Ok(Value::Bool(b.knockout)),
                _ => unported("knockout for this item kind"),
            },
            |i, v| {
                let flag = boolean(v);
                match i {
                    ItemMut::PcbText(t) => t.knockout = flag,
                    ItemMut::PcbTextBox(t) => t.knockout = flag,
                    ItemMut::PcbField(f) => f.text.knockout = flag,
                    ItemMut::Dimension(d) => d.text.knockout = flag,
                    ItemMut::Barcode(b) => b.knockout = flag,
                    _ => {}
                }
                Ok(())
            },
            "knockout for item kinds that the model gives none",
        ),
        "Keep Upright" => read_write(
            |_, i| match crate::properties::access::text_ref(i) {
                TextRef::Pcb(t) => Ok(Value::Bool(t.keep_upright)),
                TextRef::Sch(_) => wrong_item(),
            },
            |i, v| {
                if let TextMut::Pcb(t) = crate::properties::access::text_mut(i) {
                    t.keep_upright = boolean(v);
                }
                Ok(())
            },
        ),
        _ => None,
    }
}

fn pcb_shape(name: &str) -> Option<Accessor> {
    match name {
        "Layer" => board_item("Layer"),
        "Soldermask" => read_write(
            |_, i| match i {
                ItemRef::PcbShape(s) => Ok(Value::Bool(s.has_solder_mask)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::PcbShape(s) = i {
                    s.has_solder_mask = boolean(v);
                }
                Ok(())
            },
        ),
        "Soldermask Margin Override" => read_write(
            |_, i| match i {
                ItemRef::PcbShape(s) => Ok(Value::OptInt(s.local_solder_mask_margin)),
                _ => wrong_item(),
            },
            |i, v| {
                if let ItemMut::PcbShape(s) = i {
                    s.local_solder_mask_margin = opt_int(v);
                }
                Ok(())
            },
        ),
        "Number Box" | "Thermal Spoke Template" => {
            partial_read_only(|_, _| Ok(Value::Bool(false)), "the proxy flag of pad primitives (the pad model keeps it on Primitive, not on board shapes)")
        }
        _ => None,
    }
}

fn track_of<'a>(item: &'a ItemRef) -> &'a crate::pcb::track::Track {
    match item {
        ItemRef::Track(t) => t,
        _ => wrong_item(),
    }
}

fn track_mut<'a>(item: &'a mut ItemMut) -> &'a mut crate::pcb::track::Track {
    match item {
        ItemMut::Track(t) => t,
        _ => wrong_item(),
    }
}

fn pcb_track(name: &str) -> Option<Accessor> {
    match name {
        "Width" => read_write(|_, i| Ok(Value::Int(track_of(i).width)), |i, v| {
            track_mut(i).width = int(v);
            Ok(())
        }),
        "Start X" => read_write(|_, i| Ok(Value::Int(track_of(i).start.x)), |i, v| {
            track_mut(i).start.x = int(v);
            Ok(())
        }),
        "Start Y" => read_write(|_, i| Ok(Value::Int(track_of(i).start.y)), |i, v| {
            track_mut(i).start.y = int(v);
            Ok(())
        }),
        "End X" => read_write(|_, i| Ok(Value::Int(track_of(i).end.x)), |i, v| {
            track_mut(i).end.x = int(v);
            Ok(())
        }),
        "End Y" => read_write(|_, i| Ok(Value::Int(track_of(i).end.y)), |i, v| {
            track_mut(i).end.y = int(v);
            Ok(())
        }),
        "Soldermask" => read_write(|_, i| Ok(Value::Bool(track_of(i).has_solder_mask)), |i, v| {
            track_mut(i).has_solder_mask = boolean(v);
            Ok(())
        }),
        "Soldermask Margin Override" => read_write(|_, i| Ok(Value::OptInt(track_of(i).local_solder_mask_margin)), |i, v| {
            track_mut(i).local_solder_mask_margin = opt_int(v);
            Ok(())
        }),
        _ => None,
    }
}

fn via_of<'a>(item: &'a ItemRef) -> &'a Via {
    match item {
        ItemRef::Via(v) => v,
        _ => wrong_item(),
    }
}

fn via_mut<'a>(item: &'a mut ItemMut) -> &'a mut Via {
    match item {
        ItemMut::Via(v) => v,
        _ => wrong_item(),
    }
}

/// `TENTING_MODE`, `COVERING_MODE` and `PLUGGING_MODE`: unset is from the board stackup, then the first mode, then the second.
fn mode_of(value: Option<bool>) -> i32 {
    match value {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    }
}

fn mode_to(value: i32) -> Option<bool> {
    match value {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

const NO_BACKDRILL: &str = "backdrill and post-machining of vias: the via model keeps them in secondary and tertiary drills that need PCB_VIA::GetBackdrillMode and the post-machining accessors";

fn pcb_via(name: &str) -> Option<Accessor> {
    match name {
        "Automatically Update Net" => read_write(|_, i| Ok(Value::Bool(!via_of(i).is_free)), |i, v| {
            via_mut(i).is_free = !boolean(v);
            Ok(())
        }),
        "Diameter" => partial(
            |_, i| Ok(Value::Int(via_of(i).padstack.copper_layer(F_CU).shape.size.x)),
            |i, v| {
                let width = int(v);
                let padstack = &mut via_mut(i).padstack;
                let layers: Vec<PcbLayerId> = padstack.copper_props.keys().copied().collect();
                for layer in layers {
                    padstack.copper_layer_mut(layer).shape.size = V2 { x: width, y: width };
                }
                Ok(())
            },
            "the via diameter validator that needs the board's design rules",
        ),
        "Hole" => partial(
            |_, i| Ok(Value::Int(via_of(i).padstack.drill.size.x)),
            |i, v| {
                let drill = int(v);
                via_mut(i).padstack.drill.size = V2 { x: drill, y: drill };
                Ok(())
            },
            "the default drill of the via's net class when the drill is undefined, and the drill validator",
        ),
        "Layer Top" => partial(
            |_, i| Ok(Value::Enum(via_of(i).padstack.drill.start.0)),
            |i, v| {
                via_mut(i).padstack.drill.start = PcbLayerId(int(v));
                Ok(())
            },
            "the start layer validator",
        ),
        "Layer Bottom" => partial(
            |_, i| Ok(Value::Enum(via_of(i).padstack.drill.end.0)),
            |i, v| {
                via_mut(i).padstack.drill.end = PcbLayerId(int(v));
                Ok(())
            },
            "the end layer validator",
        ),
        "Via Type" => read_write(
            |_, i| Ok(Value::Enum(match via_of(i).via_type {
                crate::pcb::track::ViaType::Through => 4,
                crate::pcb::track::ViaType::Blind => 2,
                crate::pcb::track::ViaType::Buried => 3,
                crate::pcb::track::ViaType::Micro => 1,
            })),
            |i, v| {
                via_mut(i).via_type = match int(v) {
                    2 => crate::pcb::track::ViaType::Blind,
                    3 => crate::pcb::track::ViaType::Buried,
                    1 => crate::pcb::track::ViaType::Micro,
                    _ => crate::pcb::track::ViaType::Through,
                };
                Ok(())
            },
        ),
        "Front tenting" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.front_mask))), |i, v| {
            via_mut(i).padstack.front_mask = mode_to(int(v));
            Ok(())
        }),
        "Back tenting" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.back_mask))), |i, v| {
            via_mut(i).padstack.back_mask = mode_to(int(v));
            Ok(())
        }),
        "Front covering" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.front_covering))), |i, v| {
            via_mut(i).padstack.front_covering = mode_to(int(v));
            Ok(())
        }),
        "Back covering" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.back_covering))), |i, v| {
            via_mut(i).padstack.back_covering = mode_to(int(v));
            Ok(())
        }),
        "Front plugging" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.front_plugging))), |i, v| {
            via_mut(i).padstack.front_plugging = mode_to(int(v));
            Ok(())
        }),
        "Back plugging" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.back_plugging))), |i, v| {
            via_mut(i).padstack.back_plugging = mode_to(int(v));
            Ok(())
        }),
        "Capping" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.drill.is_capped))), |i, v| {
            via_mut(i).padstack.drill.is_capped = mode_to(int(v));
            Ok(())
        }),
        "Filling" => read_write(|_, i| Ok(Value::Enum(mode_of(via_of(i).padstack.drill.is_filled))), |i, v| {
            via_mut(i).padstack.drill.is_filled = mode_to(int(v));
            Ok(())
        }),
        "Backdrill Mode"
        | "Bottom Backdrill Size"
        | "Bottom Backdrill Must-Cut"
        | "Top Backdrill Size"
        | "Top Backdrill Must-Cut"
        | "Front Post-machining"
        | "Front Post-machining Size"
        | "Front Post-machining Depth"
        | "Front Post-machining Angle"
        | "Back Post-machining"
        | "Back Post-machining Size"
        | "Back Post-machining Depth"
        | "Back Post-machining Angle" => None,
        _ => {
            let _ = (NO_BACKDRILL, PadstackMode::Normal, B_CU);
            None
        }
    }
}

fn footprint_of<'a>(item: &'a ItemRef) -> &'a Footprint {
    match item {
        ItemRef::Footprint(f) => f,
        _ => wrong_item(),
    }
}

fn footprint_mut<'a>(item: &'a mut ItemMut) -> &'a mut Footprint {
    match item {
        ItemMut::Footprint(f) => f,
        _ => wrong_item(),
    }
}

fn attribute(name: &'static str, flag: i32) -> Option<Accessor> {
    let _ = name;
    let _ = flag;
    None
}

const NO_FLIP: &str = "the children of the footprint: pads, drawings, zones and groups move and rotate with it (FOOTPRINT::SetPosition, SetOrientation, Flip)";

fn footprint(name: &str) -> Option<Accessor> {
    macro_rules! attr {
        ($flag:expr) => {
            read_write(
                |_, i| Ok(Value::Bool(footprint_of(i).attributes & $flag != 0)),
                |i, v| {
                    let f = footprint_mut(i);
                    f.attributes = if boolean(v) { f.attributes | $flag } else { f.attributes & !$flag };
                    Ok(())
                },
            )
        };
    }
    let _ = attribute;
    match name {
        "Layer" => partial(
            |_, i| Ok(Value::Enum(footprint_of(i).layer.0)),
            |i, v| {
                footprint_mut(i).layer = PcbLayerId(int(v));
                Ok(())
            },
            NO_FLIP,
        ),
        "Orientation" => partial(
            |_, i| Ok(Value::Double(footprint_of(i).orient.degrees())),
            |i, v| {
                footprint_mut(i).set_orientation(EdaAngle(double(v)));
                Ok(())
            },
            NO_FLIP,
        ),
        "Reference" => read_write(
            |_, i| Ok(Value::Str(footprint_of(i).fields[0].text.base.text.clone())),
            |i, v| {
                footprint_mut(i).fields[0].text.base.text = string(v);
                Ok(())
            },
        ),
        "Library Link" => read_only(|_, i| Ok(Value::Str(footprint_of(i).fpid.format()))),
        "Library Description" => read_only(|_, i| Ok(Value::Str(footprint_of(i).lib_description.clone()))),
        "Keywords" => read_only(|_, i| Ok(Value::Str(footprint_of(i).keywords.clone()))),
        "Component Class" => partial_read_only(
            |_, i| Ok(Value::Str(footprint_of(i).component_classes.join(","))),
            "the component classes that the board's component class rules assign",
        ),
        "Not in Schematic" => attr!(FP_BOARD_ONLY),
        "Exclude From Position Files" => attr!(FP_EXCLUDE_FROM_POS_FILES),
        "Exclude From Bill of Materials" => attr!(FP_EXCLUDE_FROM_BOM),
        "Do not Populate" => attr!(FP_DNP),
        "Exempt From Courtyard Requirement" => read_write(
            |_, i| Ok(Value::Bool(footprint_of(i).allow_missing_courtyard)),
            |i, v| {
                footprint_mut(i).allow_missing_courtyard = boolean(v);
                Ok(())
            },
        ),
        "Clearance Override" => read_write(|_, i| Ok(Value::OptInt(footprint_of(i).clearance)), |i, v| {
            footprint_mut(i).clearance = opt_int(v);
            Ok(())
        }),
        "Solderpaste Margin Override" => read_write(|_, i| Ok(Value::OptInt(footprint_of(i).solder_paste_margin)), |i, v| {
            footprint_mut(i).solder_paste_margin = opt_int(v);
            Ok(())
        }),
        "Solderpaste Margin Ratio Override" => read_write(|_, i| Ok(Value::OptDouble(footprint_of(i).solder_paste_margin_ratio)), |i, v| {
            footprint_mut(i).solder_paste_margin_ratio = opt_double(v);
            Ok(())
        }),
        "Zone Connection Style" => read_write(|_, i| Ok(Value::Enum(footprint_of(i).zone_connection)), |i, v| {
            footprint_mut(i).zone_connection = int(v);
            Ok(())
        }),
        _ => None,
    }
}
