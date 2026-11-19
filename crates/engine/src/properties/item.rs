use crate::pcb::barcode::Barcode;
use crate::pcb::dimension::{Dimension, DimensionKind};
use crate::pcb::footprint::Footprint;
use crate::pcb::generator::Generator;
use crate::pcb::group::Group as PcbGroup;
use crate::pcb::layer::Lset;
use crate::pcb::image::ReferenceImage;
use crate::pcb::legacy_settings::LegacySettings;
use crate::pcb::pad::Pad;
use crate::pcb::point::Point;
use crate::pcb::shape::Shape as PcbShape;
use crate::pcb::table::{Table as PcbTable, TableCell};
use crate::pcb::target::Target;
use crate::pcb::text::{Field as PcbField, Text as PcbText};
use crate::pcb::textbox::TextBox as PcbTextBox;
use crate::pcb::track::{Track, Via};
use crate::pcb::zone::Zone;
use crate::sch::items::{Bitmap, BusEntry, Group as SchGroup, Junction, Line, NoConnect, RuleArea, Table as SchTable};
use crate::sch::label::Label;
use crate::sch::lib_symbol::{LibSymbol, Pin as LibPin};
use crate::sch::shape::Shape as SchShape;
use crate::sch::sheet::{Sheet, SheetPin};
use crate::sch::symbol::{Symbol, SymbolPin};
use crate::sch::text::{Text as SchText, TextBox as SchTextBox};
use crate::sch::common::KiidPath;
use crate::sch::field::Field as SchField;

use super::symbol_view::{Owner, SymbolView};

/// The concrete item kinds that carry a property table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Footprint,
    Pad,
    PcbShape,
    PcbText,
    PcbField,
    PcbTextBox,
    PcbTableCell,
    PcbTable,
    PcbTrack,
    PcbArc,
    PcbVia,
    Zone,
    DimAligned,
    DimOrthogonal,
    DimRadial,
    DimLeader,
    DimCenter,
    PcbGroup,
    ReferenceImage,
    Barcode,
    Target,
    TuningPattern,
    Point,
    SchSymbol,
    SchPin,
    SchSymbolPin,
    SchField,
    SchLabel,
    SchGlobalLabel,
    SchHierLabel,
    SchDirectiveLabel,
    SchLine,
    SchJunction,
    SchNoConnect,
    SchBusWireEntry,
    SchBusBusEntry,
    SchShape,
    SchText,
    SchTextBox,
    SchTableCell,
    SchTable,
    SchSheet,
    SchSheetPin,
    SchBitmap,
    SchRuleArea,
    SchGroup,
    LibSymbol,
}

/// The first member track of a generator and the first member that has a net.
#[derive(Debug, Clone, Copy, Default)]
pub struct GeneratorView {
    pub track: Option<MemberTrack>,
    pub net: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MemberTrack {
    pub layer: crate::pcb::layer::PcbLayerId,
    pub width: i32,
    pub has_solder_mask: bool,
    pub solder_mask_margin: Option<i32>,
}

/// The schematic values of the effective net class of a connectable item (`GetEffectiveNetClass`), which only a caller that has run the connection graph knows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NetStyle {
    pub wire_width: i32,
    pub schematic_color: super::value::Rgba,
}

/// Where an item sits, for the properties whose availability asks `GetBoard()` or `GetParentFootprint()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cx<'a> {
    /// The net names of the board, indexed by net code.
    pub nets: &'a [String],
    /// The legacy setup values of the board, which give a via without a drill its drill (`PCB_VIA::GetDrillValue`).
    pub legacy: Option<&'a LegacySettings>,
    /// `item->GetBoard() != nullptr`.
    pub has_board: bool,
    /// `BOARD::IsFootprintHolder`: the footprint editor's board.
    pub footprint_holder: bool,
    /// `BOARD::LegacyTeardrops`.
    pub legacy_teardrops: bool,
    /// The item is a child of a footprint.
    pub in_footprint: bool,
    /// The editor is a library editor (symbol or footprint editor).
    pub library_editor: bool,
    /// `isPadEditMode`: the board is the footprint editor's and holds a footprint with pads.
    pub pad_edit_mode: bool,
    /// `GetParentSymbol() != nullptr`: the item is a drawing item of a library symbol.
    pub in_symbol: bool,
    /// `SCH_SYMBOL::GetLibSymbolRef() != nullptr`: the schematic holds the cached library symbol of the symbol.
    pub has_lib_part: bool,
    /// `GetParentSymbol()->IsMultiUnit()`.
    pub parent_multi_unit: bool,
    /// `GetParentSymbol()->IsMultiBodyStyle()`.
    pub parent_multi_body_style: bool,
    /// `GetParentAsString`: the reference of the parent footprint, else the identifier of the board.
    pub parent: &'a str,
    /// The effective net class name of each net, indexed by net code (`NET_SETTINGS::GetEffectiveNetClass`). Empty without a project.
    pub net_classes: &'a [String],
    /// `BoardCopperLayerCount`.
    pub copper_layer_count: i32,
    /// `BOARD::GetEnabledLayers`.
    pub enabled_layers: Lset,
    /// `GetParentGroup()->IsLocked()`.
    pub in_locked_group: bool,
    /// The width of the column and the height of the row of a table cell, which the parent table holds.
    pub cell_column_width: i32,
    pub cell_row_height: i32,
    /// What a generator reads from its member items.
    pub generator: GeneratorView,
    /// `GetParentSymbol()`: the symbol that owns the item.
    pub symbol: Option<&'a SymbolView>,
    /// `SCH_SYMBOL::GetLibSymbolRef()`: the cached library symbol of a placed symbol.
    pub part: Option<&'a LibSymbol>,
    /// `SCHEMATIC::CurrentSheet().Path()`.
    pub sheet_path: Option<&'a KiidPath>,
    /// The symbol, sheet, or label that owns a field.
    pub owner: Owner,
    /// The net class values of the item, when the connection graph is clean (`IsConnectable() && !IsConnectivityDirty()`); none reads the last resolved values.
    pub net_style: Option<NetStyle>,
    /// `FOOTPRINT::GetComponentClassAsString` when the caller has the project's component class assignment rules;
    /// none reads the footprint's static classes.
    pub component_class: Option<&'a str>,
    /// Where a setter sends its changes to other items.
    pub effects: Option<&'a super::effects::Sink>,
}

macro_rules! items {
    ($($variant:ident($ty:ty)),* $(,)?) => {
        pub enum ItemRef<'a> { $($variant(&'a $ty)),* }
        pub enum ItemMut<'a> { $($variant(&'a mut $ty)),* }
        impl<'a> ItemMut<'a> {
            pub fn as_ref(&self) -> ItemRef<'_> {
                match self { $(ItemMut::$variant(item) => ItemRef::$variant(item)),* }
            }
        }
        impl<'a> ItemRef<'a> {
            pub fn variant_name(&self) -> &'static str {
                match self { $(ItemRef::$variant(_) => stringify!($variant)),* }
            }
        }
    };
}

items! {
    Footprint(Footprint),
    Pad(Pad),
    PcbShape(PcbShape),
    PcbText(PcbText),
    PcbField(PcbField),
    PcbTextBox(PcbTextBox),
    PcbTableCell(TableCell),
    PcbTable(PcbTable),
    Track(Track),
    Via(Via),
    Zone(Zone),
    Dimension(Dimension),
    PcbGroup(PcbGroup),
    ReferenceImage(ReferenceImage),
    Barcode(Barcode),
    Target(Target),
    TuningPattern(Generator),
    Point(Point),
    SchSymbol(Symbol),
    SchPin(LibPin),
    SchSymbolPin(SymbolPin),
    SchField(SchField),
    SchLabel(Label),
    SchLine(Line),
    SchJunction(Junction),
    SchNoConnect(NoConnect),
    SchBusEntry(BusEntry),
    SchShape(SchShape),
    SchText(SchText),
    SchTextBox(SchTextBox),
    SchTable(SchTable),
    SchSheet(Sheet),
    SchSheetPin(SheetPin),
    SchBitmap(Bitmap),
    SchRuleArea(RuleArea),
    SchGroup(SchGroup),
    LibSymbol(LibSymbol),
}

impl ItemRef<'_> {
    /// The class of the item as `TYPE_HASH( *item )` names it.
    pub fn kind(&self) -> Kind {
        use crate::sch::label::LabelKind;
        match self {
            ItemRef::Footprint(_) => Kind::Footprint,
            ItemRef::Pad(_) => Kind::Pad,
            ItemRef::PcbShape(_) => Kind::PcbShape,
            ItemRef::PcbText(_) => Kind::PcbText,
            ItemRef::PcbField(_) => Kind::PcbField,
            ItemRef::PcbTextBox(_) => Kind::PcbTextBox,
            ItemRef::PcbTableCell(_) => Kind::PcbTableCell,
            ItemRef::PcbTable(_) => Kind::PcbTable,
            ItemRef::Track(track) => if track.mid.is_some() { Kind::PcbArc } else { Kind::PcbTrack },
            ItemRef::Via(_) => Kind::PcbVia,
            ItemRef::Zone(_) => Kind::Zone,
            ItemRef::Dimension(dimension) => match dimension.kind {
                DimensionKind::Aligned { .. } => Kind::DimAligned,
                DimensionKind::Orthogonal { .. } => Kind::DimOrthogonal,
                DimensionKind::Leader { .. } => Kind::DimLeader,
                DimensionKind::Center => Kind::DimCenter,
                DimensionKind::Radial { .. } => Kind::DimRadial,
            },
            ItemRef::PcbGroup(_) => Kind::PcbGroup,
            ItemRef::ReferenceImage(_) => Kind::ReferenceImage,
            ItemRef::Barcode(_) => Kind::Barcode,
            ItemRef::Target(_) => Kind::Target,
            ItemRef::TuningPattern(_) => Kind::TuningPattern,
            ItemRef::Point(_) => Kind::Point,
            ItemRef::SchSymbol(_) => Kind::SchSymbol,
            ItemRef::SchPin(_) => Kind::SchPin,
            ItemRef::SchSymbolPin(_) => Kind::SchSymbolPin,
            ItemRef::SchField(_) => Kind::SchField,
            ItemRef::SchLabel(label) => match label.kind {
                LabelKind::Local => Kind::SchLabel,
                LabelKind::Global => Kind::SchGlobalLabel,
                LabelKind::Hierarchical => Kind::SchHierLabel,
                LabelKind::Directive => Kind::SchDirectiveLabel,
            },
            ItemRef::SchLine(_) => Kind::SchLine,
            ItemRef::SchJunction(_) => Kind::SchJunction,
            ItemRef::SchNoConnect(_) => Kind::SchNoConnect,
            ItemRef::SchBusEntry(_) => Kind::SchBusWireEntry,
            ItemRef::SchShape(_) => Kind::SchShape,
            ItemRef::SchText(_) => Kind::SchText,
            ItemRef::SchTextBox(text_box) => if text_box.span.is_some() { Kind::SchTableCell } else { Kind::SchTextBox },
            ItemRef::SchTable(_) => Kind::SchTable,
            ItemRef::SchSheet(_) => Kind::SchSheet,
            ItemRef::SchSheetPin(_) => Kind::SchSheetPin,
            ItemRef::SchBitmap(_) => Kind::SchBitmap,
            ItemRef::SchRuleArea(_) => Kind::SchRuleArea,
            ItemRef::SchGroup(_) => Kind::SchGroup,
            ItemRef::LibSymbol(_) => Kind::LibSymbol,
        }
    }
}

impl ItemRef<'_> {
    /// The identifier of the item; a schematic field and a library pin have none.
    pub fn uuid(&self) -> Option<crate::kiid::Kiid> {
        Some(match self {
            ItemRef::Footprint(i) => i.uuid,
            ItemRef::Pad(i) => i.uuid,
            ItemRef::PcbShape(i) => i.uuid,
            ItemRef::PcbText(i) => i.uuid,
            ItemRef::PcbField(i) => i.text.uuid,
            ItemRef::PcbTextBox(i) => i.uuid,
            ItemRef::PcbTableCell(i) => i.textbox.uuid,
            ItemRef::PcbTable(i) => i.uuid,
            ItemRef::Track(i) => i.uuid,
            ItemRef::Via(i) => i.uuid,
            ItemRef::Zone(i) => i.uuid,
            ItemRef::Dimension(i) => i.text.uuid,
            ItemRef::PcbGroup(i) => i.uuid,
            ItemRef::ReferenceImage(i) => i.uuid,
            ItemRef::Barcode(i) => i.uuid,
            ItemRef::Target(i) => i.uuid,
            ItemRef::TuningPattern(i) => i.uuid,
            ItemRef::Point(i) => i.uuid,
            ItemRef::SchSymbol(i) => i.uuid,
            ItemRef::SchSymbolPin(i) => i.uuid,
            ItemRef::SchLabel(i) => i.uuid,
            ItemRef::SchLine(i) => i.uuid,
            ItemRef::SchJunction(i) => i.uuid,
            ItemRef::SchNoConnect(i) => i.uuid,
            ItemRef::SchBusEntry(i) => i.uuid,
            ItemRef::SchShape(i) => i.uuid,
            ItemRef::SchText(i) => i.uuid,
            ItemRef::SchTextBox(i) => i.uuid,
            ItemRef::SchTable(i) => i.uuid,
            ItemRef::SchSheet(i) => i.uuid,
            ItemRef::SchSheetPin(i) => i.uuid,
            ItemRef::SchBitmap(i) => i.uuid,
            ItemRef::SchRuleArea(i) => i.polyline.uuid,
            ItemRef::SchGroup(i) => i.uuid,
            ItemRef::SchField(_) | ItemRef::SchPin(_) | ItemRef::LibSymbol(_) => return None,
        })
    }
}

impl ItemMut<'_> {
    pub fn kind(&self) -> Kind {
        self.as_ref().kind()
    }
}
