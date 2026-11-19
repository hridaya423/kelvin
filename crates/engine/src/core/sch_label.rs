// Port of KiCad 10.0.8 eeschema/tools/sch_edit_tool.cpp (SCH_EDIT_TOOL::ChangeTextType, for labels converted to
// labels).

use crate::font::strings::{EscapeContext, escape_string};
use crate::geom::shape::FlipDirection;
use crate::sch::common::unescape_string;
use crate::sch::connectivity::connection::parse_bus_group;
use crate::sch::field::FieldId;
use crate::sch::label::{Label, LabelKind, LabelShape, SpinStyle, set_spin_style, spin_style};
use crate::sch::screen::SchItem;
use crate::sch::transform::label_mirror;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::{CommandError, sch_edit};

const KINDS: &[&str] = &["label", "global_label", "hierarchical_label", "netclass_flag"];

pub(super) const LABEL_CONVERT: CommandDef = CommandDef {
    name: "label.convert",
    title: "Change the kind of labels",
    description: "Replaces each label with a label of another kind at the same place, as KiCad's change-to commands do. \
                  The new label has a new identifier and takes the text as a valid net name, the shape, the \
                  orientation, the text attributes, and the fields. A local label made from a global or hierarchical \
                  label, or the reverse, is mirrored as in KiCad. A label made from a netclass flag has the text \
                  <empty>. A label of the new kind stays as it is. Texts and text boxes are not converted yet.",
    args: &[
        ArgDef::new("ids", ArgKind::Ids, "The labels.").required(),
        ArgDef::new("kind", ArgKind::Text, "The new kind.").values(KINDS).required(),
    ],
    kicad_actions: &[
        "eeschema.InteractiveEdit.toLabel",
        "eeschema.InteractiveEdit.toCLabel",
        "eeschema.InteractiveEdit.toHLabel",
        "eeschema.InteractiveEdit.toGLabel",
    ],
    run: label_convert,
};

/// The `getValidNetname` lambda of `ChangeTextType`.
fn valid_netname(text: &str) -> String {
    let mut local = text.replace(['\n', '\r', '\t'], "_");
    if parse_bus_group(text).is_none() {
        local = local.replace(' ', "_");
    }
    let local = escape_string(&local, EscapeContext::NetName);
    if local.is_empty() { "<empty>".to_string() } else { local }
}

fn label_convert(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let target = match args.text("kind") {
        "global_label" => LabelKind::Global,
        "hierarchical_label" => LabelKind::Hierarchical,
        "netclass_flag" => LabelKind::Directive,
        _ => LabelKind::Local,
    };
    for &id in args.ids("ids") {
        let doc = commit.find(id)?;
        let found = match doc {
            DocId::Screen(_) => commit.design().screen(doc).items.iter().find(|item| item.uuid() == id),
            DocId::Board | DocId::Footprint(_) | DocId::SymbolLib(_) => None,
        };
        let Some(SchItem::Label(source)) = found else {
            return Err(CommandError::argument("ids", format!("{id} is not a schematic label")));
        };
        if source.kind == target {
            continue;
        }
        let source = source.clone();
        let position = source.text.pos;
        let spin = spin_style(&source.text);
        let (text, shape) = match source.kind {
            LabelKind::Directive => ("<empty>".to_string(), LabelShape::Unspecified),
            _ => (unescape_string(&source.text.text), source.shape),
        };
        let mut label = Label::new(target);
        let mut attributes = source.text.clone();
        attributes.text = if target == LabelKind::Directive { String::new() } else { valid_netname(&text) };
        attributes.pos = position;
        label.text = attributes;
        label.shape = if target == LabelKind::Directive { LabelShape::Round } else { shape };
        let centers = label.centers_vertically();
        set_spin_style(&mut label.text, spin, centers);
        let local_and_global = |kind: LabelKind| matches!(kind, LabelKind::Global | LabelKind::Hierarchical);
        if (target == LabelKind::Local && local_and_global(source.kind)) || (source.kind == LabelKind::Local && local_and_global(target)) {
            match spin {
                SpinStyle::Up | SpinStyle::Bottom => label_mirror(&mut label, position.y, FlipDirection::TopBottom),
                SpinStyle::Left | SpinStyle::Right => label_mirror(&mut label, position.x, FlipDirection::LeftRight),
            }
        }
        sch_edit::autoplace_placed_label(commit.design(), doc, &mut label);
        label.fields.extend(source.fields.iter().cloned());
        if target != LabelKind::Global {
            label.fields.retain(|field| field.id != FieldId::IntersheetRefs);
        }
        commit.remove(doc, id)?;
        commit.add(doc, Item::Sch(SchItem::Label(label)))?;
    }
    Ok(())
}
