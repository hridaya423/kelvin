// Port of KiCad 10.0.8 common/io/cadstar/cadstar_archive_parser.cpp (attributes, figures, texts, parts and nets).

use std::collections::BTreeMap;

use super::archive::*;
use super::archive_parser::*;

#[derive(Debug, Clone, Default)]
pub struct AttributeLocation {
    pub text_code_id: String,
    pub layer_id: String,
    pub position: Point,
    pub orient_angle: i64,
    pub mirror: bool,
    pub fixed: bool,
    pub justification: Justification,
    pub alignment: Alignment,
}

impl AttributeLocation {
    pub fn parse_identifiers(&mut self, node: &XNode) -> Result<()> {
        self.text_code_id = attr(node, 0)?;
        self.layer_id = attr(node, 1)?;
        Ok(())
    }

    pub fn parse_sub_node(&mut self, c: &XNode, ctx: &mut ParserContext) -> Result<bool> {
        match c.name.as_str() {
            "PT" => self.position.parse(c)?,
            "ORIENT" => self.orient_angle = attr_long(c, 0)?,
            "MIRROR" => self.mirror = true,
            "FIX" => self.fixed = true,
            "ALIGN" => self.alignment = parse_alignment(c, ctx)?,
            "JUSTIFICATION" => self.justification = parse_justification(c, ctx)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.parse_identifiers(node)?;
        for c in &node.children {
            if !self.parse_sub_node(c, ctx)? {
                ctx.log.warn_unknown_node(&c.name, "ATTRLOC");
            }
        }
        if self.position.x == UNDEFINED_VALUE as i32 || self.position.y == UNDEFINED_VALUE as i32 {
            return Err(missing_node("PT", "ATTRLOC"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AttrOwner {
    #[default]
    AllItems,
    Area,
    Board,
    Component,
    Connection,
    Copper,
    DocSymbol,
    Figure,
    Net,
    NetClass,
    Part,
    PartDefinition,
    Pin,
    SignalRef,
    Symbol,
    Symdef,
    Template,
    Testpoint,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AttrUsage {
    Both,
    Component,
    PartDefinition,
    PartLibrary,
    Symbol,
    #[default]
    Undefined,
}

#[derive(Debug, Clone, Default)]
pub struct ColumnOrder {
    pub id: i64,
    pub order: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ColumnWidth {
    pub id: i64,
    pub width: i64,
}

#[derive(Debug, Clone, Default)]
pub struct AttrName {
    pub id: String,
    pub name: String,
    pub attribute_owner: AttrOwner,
    pub attribute_usage: AttrUsage,
    pub no_transfer: bool,
    pub column_orders: Vec<ColumnOrder>,
    pub column_widths: Vec<ColumnWidth>,
    pub column_invisible: bool,
}

impl AttrName {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.id = attr(node, 0)?;
        self.name = attr(node, 1)?;
        let location = format!("ATTRNAME -> {}", self.name);
        for c in &node.children {
            match c.name.as_str() {
                "ATTROWNER" => {
                    let value = attr(c, 0)?;
                    use AttrOwner::*;
                    self.attribute_owner = match value.as_str() {
                        "ALL_ITEMS" => AllItems,
                        "AREA" => Area,
                        "BOARD" => Board,
                        "COMPONENT" => Component,
                        "CONNECTION" => Connection,
                        "COPPER" => Copper,
                        "DOCSYMBOL" => DocSymbol,
                        "FIGURE" => Figure,
                        "NET" => Net,
                        "NETCLASS" => NetClass,
                        "PART" => Part,
                        "PART_DEFINITION" => PartDefinition,
                        "PIN" => Pin,
                        "SIGNALREF" => SignalRef,
                        "SYMBOL" => Symbol,
                        "SYMDEF" => Symdef,
                        "TEMPLATE" => Template,
                        "TESTPOINT" => Testpoint,
                        _ => {
                            ctx.log.warn_unknown_parameter(&value, &location);
                            self.attribute_owner
                        }
                    };
                }
                "ATTRUSAGE" => {
                    let value = attr(c, 0)?;
                    self.attribute_usage = match value.as_str() {
                        "BOTH" => AttrUsage::Both,
                        "COMPONENT" => AttrUsage::Component,
                        "PART_DEFINITION" => AttrUsage::PartDefinition,
                        "PART_LIBRARY" => AttrUsage::PartLibrary,
                        "SYMBOL" => AttrUsage::Symbol,
                        _ => {
                            ctx.log.warn_unknown_parameter(&value, &location);
                            self.attribute_usage
                        }
                    };
                }
                "NOTRANSFER" => self.no_transfer = true,
                "COLUMNORDER" => {
                    let order = ColumnOrder { id: attr_long(c, 0)?, order: attr_long(c, 1)? };
                    check_no_child_nodes(c, &mut ctx.log);
                    self.column_orders.push(order);
                }
                "COLUMNWIDTH" => {
                    let width = ColumnWidth { id: attr_long(c, 0)?, width: attr_long(c, 1)? };
                    check_no_child_nodes(c, &mut ctx.log);
                    self.column_widths.push(width);
                }
                "COLUMNINVISIBLE" => self.column_invisible = true,
                _ => ctx.log.warn_unknown_node(&c.name, &location),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct AttributeValue {
    pub attribute_id: String,
    pub value: String,
    pub read_only: bool,
    pub has_location: bool,
    pub attribute_location: AttributeLocation,
}

impl AttributeValue {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.attribute_id = attr(node, 0)?;
        self.value = attr(node, 1)?;
        for c in &node.children {
            match c.name.as_str() {
                "READONLY" => self.read_only = true,
                "ATTRLOC" => {
                    self.attribute_location.parse(c, ctx)?;
                    self.has_location = true;
                }
                _ => ctx.log.warn_unknown_node(&c.name, "ATTR"),
            }
        }
        Ok(())
    }

    pub fn parse_new(node: &XNode, ctx: &mut ParserContext) -> Result<AttributeValue> {
        let mut value = AttributeValue::default();
        value.parse(node, ctx)?;
        Ok(value)
    }
}

/// `TEXT_LOCATION`: an attribute location whose default alignment is bottom left.
#[derive(Debug, Clone)]
pub struct TextLocation {
    pub location: AttributeLocation,
    pub attribute_id: String,
}

impl Default for TextLocation {
    fn default() -> TextLocation {
        TextLocation { location: AttributeLocation { alignment: Alignment::BottomLeft, ..Default::default() }, attribute_id: String::new() }
    }
}

impl TextLocation {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        let attribute = attr(node, 0)?;
        let mut attribute_id_is_set = false;
        let known = match attribute.as_str() {
            "PART_NAME" => Some(PART_NAME_ATTRID),
            "COMP_NAME" => Some(COMPONENT_NAME_ATTRID),
            "COMP_NAME2" => Some(COMPONENT_NAME_2_ATTRID),
            "SYMBOL_NAME" => Some(SYMBOL_NAME_ATTRID),
            "LINK_ORIGIN" => Some(LINK_ORIGIN_ATTRID),
            "SIGNALNAME_ORIGIN" => Some(SIGNALNAME_ORIGIN_ATTRID),
            "ATTRREF" => None,
            _ => {
                ctx.log.warn_unknown_parameter(&attribute, "TEXTLOC");
                None
            }
        };
        if let Some(id) = known {
            self.attribute_id = id.to_string();
            attribute_id_is_set = true;
        }
        self.location.text_code_id = attr(node, 1)?;
        self.location.layer_id = get_xml_attribute_id_string(node, 2, false)?;
        for c in &node.children {
            if self.location.parse_sub_node(c, ctx)? {
                continue;
            }
            if !attribute_id_is_set && c.name == "ATTRREF" {
                self.attribute_id = attr(c, 0)?;
                attribute_id_is_set = true;
            } else {
                ctx.log.warn_unknown_node(&c.name, "TEXTLOC");
            }
        }
        if self.location.position.x == UNDEFINED_VALUE as i32 || self.location.position.y == UNDEFINED_VALUE as i32 {
            return Err(missing_node("PT", "TEXTLOC"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct CadstarNetclass {
    pub id: String,
    pub name: String,
    pub attributes: Vec<AttributeValue>,
}

#[derive(Debug, Clone, Default)]
pub struct SpcClassName {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default)]
pub struct CodeDefs {
    pub line_codes: BTreeMap<String, LineCode>,
    pub hatch_codes: BTreeMap<String, HatchCode>,
    pub text_codes: BTreeMap<String, TextCode>,
    pub route_codes: BTreeMap<String, RouteCode>,
    pub attribute_names: BTreeMap<String, AttrName>,
    pub net_classes: BTreeMap<String, CadstarNetclass>,
    pub spacing_class_names: BTreeMap<String, SpcClassName>,
}

impl CodeDefs {
    pub fn parse_sub_node(&mut self, c: &XNode, ctx: &mut ParserContext) -> Result<bool> {
        match c.name.as_str() {
            "LINECODE" => {
                let mut code = LineCode::default();
                code.parse(c, ctx)?;
                insert_first(&mut self.line_codes, code.id.clone(), code);
            }
            "HATCHCODE" => {
                let mut code = HatchCode::default();
                code.parse(c, ctx)?;
                insert_first(&mut self.hatch_codes, code.id.clone(), code);
            }
            "TEXTCODE" => {
                let mut code = TextCode::default();
                code.parse(c, ctx)?;
                insert_first(&mut self.text_codes, code.id.clone(), code);
            }
            "ROUTECODE" => {
                let mut code = RouteCode::default();
                code.parse(c, ctx)?;
                insert_first(&mut self.route_codes, code.id.clone(), code);
            }
            "ATTRNAME" => {
                let mut name = AttrName::default();
                name.parse(c, ctx)?;
                insert_first(&mut self.attribute_names, name.id.clone(), name);
            }
            "NETCLASS" => {
                let mut netclass = CadstarNetclass { id: attr(c, 0)?, name: attr(c, 1)?, attributes: Vec::new() };
                let location = format!("NETCLASS -> {}", netclass.name);
                for a in &c.children {
                    if a.name == "ATTR" {
                        netclass.attributes.push(AttributeValue::parse_new(a, ctx)?);
                    } else {
                        ctx.log.warn_unknown_node(&a.name, &location);
                    }
                }
                insert_first(&mut self.net_classes, netclass.id.clone(), netclass);
            }
            "SPCCLASSNAME" => {
                let name = SpcClassName { id: attr(c, 0)?, name: attr(c, 1)? };
                insert_first(&mut self.spacing_class_names, name.id.clone(), name);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ReuseBlock {
    pub id: String,
    pub name: String,
    pub file_name: String,
    pub mirror: bool,
    pub orient_angle: i64,
}

impl ReuseBlock {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.id = attr(node, 0)?;
        self.name = attr(node, 1)?;
        self.file_name = attr(node, 2)?;
        for c in &node.children {
            match c.name.as_str() {
                "MIRROR" => self.mirror = true,
                "ORIENT" => self.orient_angle = attr_long(c, 0)?,
                _ => ctx.log.warn_unknown_node(&c.name, "REUSEBLOCK"),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct ReuseBlockRef {
    pub reuse_block_id: String,
    pub item_reference: String,
}

impl ReuseBlockRef {
    pub fn is_empty(&self) -> bool {
        self.reuse_block_id.is_empty() && self.item_reference.is_empty()
    }

    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.reuse_block_id = attr(node, 0)?;
        self.item_reference = attr(node, 1)?;
        check_no_child_nodes(node, &mut ctx.log);
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub fixed: bool,
    pub transfer: bool,
    pub group_id: String,
    pub reuse_block_ref: ReuseBlockRef,
}

impl Group {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.id = attr(node, 0)?;
        self.name = attr(node, 1)?;
        for c in &node.children {
            match c.name.as_str() {
                "FIX" => self.fixed = true,
                "TRANSFER" => self.transfer = true,
                "GROUPREF" => self.group_id = attr(c, 0)?,
                "REUSEBLOCKREF" => self.reuse_block_ref.parse(c, ctx)?,
                _ => ctx.log.warn_unknown_node(&c.name, "GROUP"),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Figure {
    pub id: String,
    pub line_code_id: String,
    pub layer_id: String,
    pub shape: Shape,
    pub group_id: String,
    pub reuse_block_ref: ReuseBlockRef,
    pub swap_rule: SwapRule,
    pub fixed: bool,
    pub attribute_values: BTreeMap<String, AttributeValue>,
}

impl Figure {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.id = attr(node, 0)?;
        self.line_code_id = attr(node, 1)?;
        self.layer_id = attr(node, 2)?;
        let location = format!("Figure {}", self.id);
        if node.children.is_empty() {
            return Err(missing_node("Shape", &location));
        }
        let mut shape_is_initialised = false;
        for c in &node.children {
            if !shape_is_initialised && Shape::is_shape(c) {
                self.shape.parse(c, ctx)?;
                shape_is_initialised = true;
                continue;
            }
            match c.name.as_str() {
                "SWAPRULE" => self.swap_rule = parse_swap_rule(c, ctx)?,
                "FIX" => self.fixed = true,
                "GROUPREF" => self.group_id = attr(c, 0)?,
                "REUSEBLOCKREF" => self.reuse_block_ref.parse(c, ctx)?,
                "ATTR" => {
                    let value = AttributeValue::parse_new(c, ctx)?;
                    insert_first(&mut self.attribute_values, value.attribute_id.clone(), value);
                }
                _ => ctx.log.warn_unknown_node(&c.name, &location),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Text {
    pub id: String,
    pub text: String,
    pub text_code_id: String,
    pub layer_id: String,
    pub position: Point,
    pub orient_angle: i64,
    pub mirror: bool,
    pub fixed: bool,
    pub swap_rule: SwapRule,
    pub justification: Justification,
    pub alignment: Alignment,
    pub group_id: String,
    pub reuse_block_ref: ReuseBlockRef,
}

impl Text {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext, parse_fields: bool) -> Result<()> {
        self.id = attr(node, 0)?;
        self.text = attr(node, 1)?;
        if parse_fields {
            self.text = parse_text_fields(&self.text, ctx);
        }
        self.text_code_id = attr(node, 2)?;
        self.layer_id = attr(node, 3)?;
        if node.children.is_empty() {
            return Err(missing_node("PT", "TEXT"));
        }
        for c in &node.children {
            match c.name.as_str() {
                "PT" => self.position.parse(c)?,
                "ORIENT" => self.orient_angle = attr_long(c, 0)?,
                "MIRROR" => self.mirror = true,
                "FIX" => self.fixed = true,
                "SWAPRULE" => self.swap_rule = parse_swap_rule(c, ctx)?,
                "ALIGN" => self.alignment = parse_alignment(c, ctx)?,
                "JUSTIFICATION" => self.justification = parse_justification(c, ctx)?,
                "GROUPREF" => self.group_id = attr(c, 0)?,
                "REUSEBLOCKREF" => self.reuse_block_ref.parse(c, ctx)?,
                _ => ctx.log.warn_unknown_node(&c.name, "TEXT"),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct Symdef {
    pub id: String,
    pub reference_name: String,
    pub alternate: String,
    pub origin: Point,
    pub stub: bool,
    pub version: i64,
    pub figures: BTreeMap<String, Figure>,
    pub texts: BTreeMap<String, Text>,
    pub text_locations: BTreeMap<String, TextLocation>,
    pub attribute_values: BTreeMap<String, AttributeValue>,
}

impl Default for Symdef {
    fn default() -> Symdef {
        Symdef {
            id: String::new(),
            reference_name: String::new(),
            alternate: String::new(),
            origin: Point::default(),
            stub: false,
            version: UNDEFINED_VALUE,
            figures: BTreeMap::new(),
            texts: BTreeMap::new(),
            text_locations: BTreeMap::new(),
            attribute_values: BTreeMap::new(),
        }
    }
}

impl Symdef {
    pub fn build_lib_name(&self) -> String {
        generate_lib_name(&self.reference_name, &self.alternate)
    }

    pub fn parse_identifiers(&mut self, node: &XNode) -> Result<()> {
        self.id = attr(node, 0)?;
        self.reference_name = attr(node, 1)?;
        self.alternate = attr(node, 2)?;
        Ok(())
    }

    pub fn parse_sub_node(&mut self, c: &XNode, ctx: &mut ParserContext) -> Result<bool> {
        match c.name.as_str() {
            "PT" => self.origin.parse(c)?,
            "STUB" => self.stub = true,
            "VERSION" => self.version = attr_long(c, 0)?,
            "FIGURE" => {
                let mut figure = Figure::default();
                figure.parse(c, ctx)?;
                insert_first(&mut self.figures, figure.id.clone(), figure);
            }
            "TEXT" => {
                let mut text = Text::default();
                text.parse(c, ctx, true)?;
                insert_first(&mut self.texts, text.id.clone(), text);
            }
            "TEXTLOC" => {
                let mut location = TextLocation::default();
                location.parse(c, ctx)?;
                insert_first(&mut self.text_locations, location.attribute_id.clone(), location);
            }
            "ATTR" => {
                let value = AttributeValue::parse_new(c, ctx)?;
                insert_first(&mut self.attribute_values, value.attribute_id.clone(), value);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CadstarPinType {
    #[default]
    Uncommitted,
    PinInput,
    OutputOr,
    OutputNotOr,
    OutputNotNormOr,
    Power,
    Ground,
    TristateBidir,
    TristateInput,
    TristateDriver,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CadstarPinPosition {
    #[default]
    TopRight,
    TopLeft,
    BottomLeft,
    BottomRight,
}

impl CadstarPinPosition {
    pub fn from_long(value: i64) -> CadstarPinPosition {
        match value {
            1 => CadstarPinPosition::TopLeft,
            2 => CadstarPinPosition::BottomLeft,
            3 => CadstarPinPosition::BottomRight,
            _ => CadstarPinPosition::TopRight,
        }
    }
}

pub fn get_pin_type(node: &XNode, ctx: &mut ParserContext) -> Result<CadstarPinType> {
    let value = attr(node, 0)?;
    use CadstarPinType::*;
    Ok(match value.as_str() {
        "INPUT" => PinInput,
        "OUTPUT_OR" => OutputOr,
        "OUTPUT_NOT_OR" => OutputNotOr,
        "OUTPUT_NOT_NORM_OR" => OutputNotNormOr,
        "POWER" => Power,
        "GROUND" => Ground,
        "TRISTATE_BIDIR" => TristateBidir,
        "TRISTATE_INPUT" => TristateInput,
        "TRISTATE_DRIVER" => TristateDriver,
        _ => {
            ctx.log.warn_unknown_parameter(&value, &node.name);
            Uncommitted
        }
    })
}

#[derive(Debug, Clone, Default)]
pub struct Gate {
    pub id: String,
    pub name: String,
    pub alternate: String,
    pub pin_count: i64,
}

#[derive(Debug, Clone)]
pub struct DefinitionPin {
    pub id: i64,
    pub identifier: String,
    pub name: String,
    pub label: String,
    pub signal: String,
    pub terminal_gate: String,
    pub terminal_pin: i64,
    pub type_: CadstarPinType,
    pub load: i64,
    pub position: CadstarPinPosition,
}

impl Default for DefinitionPin {
    fn default() -> DefinitionPin {
        DefinitionPin {
            id: UNDEFINED_VALUE,
            identifier: String::new(),
            name: String::new(),
            label: String::new(),
            signal: String::new(),
            terminal_gate: String::new(),
            terminal_pin: 0,
            type_: CadstarPinType::Uncommitted,
            load: UNDEFINED_VALUE,
            position: CadstarPinPosition::TopRight,
        }
    }
}

impl DefinitionPin {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.id = attr_long(node, 0)?;
        for c in &node.children {
            match c.name.as_str() {
                "PINNAME" => self.name = attr(c, 0)?,
                "PINLABEL" => self.label = attr(c, 0)?,
                "PINSIGNAL" => self.signal = attr(c, 0)?,
                "PINTERM" => {
                    self.terminal_gate = attr(c, 0)?;
                    self.terminal_pin = attr_long(c, 1)?;
                }
                "PINTYPE" => self.type_ = get_pin_type(c, ctx)?,
                "PINLOAD" => self.load = attr_long(c, 0)?,
                "PINPOSITION" => self.position = CadstarPinPosition::from_long(attr_long(c, 0)?),
                "PINIDENTIFIER" => self.identifier = attr(c, 0)?,
                _ => ctx.log.warn_unknown_node(&c.name, &node.name),
            }
        }
        Ok(())
    }
}

fn parse_pin_id_list(node: &XNode, ctx: &mut ParserContext) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    for value in &node.attrs {
        ids.push(to_long(value).ok_or_else(|| unknown_parameter(value, &node.name))?);
    }
    check_no_child_nodes(node, &mut ctx.log);
    Ok(ids)
}

#[derive(Debug, Clone, Default)]
pub struct SwapGroup {
    pub gate_name: String,
    pub external: bool,
    pub swap_gates: Vec<Vec<i64>>,
}

#[derive(Debug, Clone)]
pub struct PartDefinition {
    pub name: String,
    pub hide_pin_names: bool,
    pub max_pin_count: i64,
    pub gate_symbols: BTreeMap<String, Gate>,
    pub pins: BTreeMap<i64, DefinitionPin>,
    pub attribute_values: BTreeMap<String, AttributeValue>,
    pub pin_equivalences: Vec<Vec<i64>>,
    pub swap_groups: Vec<SwapGroup>,
}

impl Default for PartDefinition {
    fn default() -> PartDefinition {
        PartDefinition {
            name: String::new(),
            hide_pin_names: false,
            max_pin_count: UNDEFINED_VALUE,
            gate_symbols: BTreeMap::new(),
            pins: BTreeMap::new(),
            attribute_values: BTreeMap::new(),
            pin_equivalences: Vec::new(),
            swap_groups: Vec::new(),
        }
    }
}

impl PartDefinition {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.name = attr(node, 0)?;
        for c in &node.children {
            match c.name.as_str() {
                "HIDEPINNAMES" => self.hide_pin_names = true,
                "MAXPIN" => self.max_pin_count = attr_long(c, 0)?,
                "GATEDEFINITION" => {
                    let gate = Gate { id: attr(c, 0)?, name: attr(c, 1)?, alternate: attr(c, 2)?, pin_count: attr_long(c, 3)? };
                    check_no_child_nodes(c, &mut ctx.log);
                    insert_first(&mut self.gate_symbols, gate.id.clone(), gate);
                }
                "PARTDEFINITIONPIN" => {
                    let mut pin = DefinitionPin::default();
                    pin.parse(c, ctx)?;
                    insert_first(&mut self.pins, pin.id, pin);
                }
                "ATTR" => {
                    let value = AttributeValue::parse_new(c, ctx)?;
                    insert_first(&mut self.attribute_values, value.attribute_id.clone(), value);
                }
                "PINEQUIVALENCE" => self.pin_equivalences.push(parse_pin_id_list(c, ctx)?),
                "SWAPGROUP" => {
                    let mut group = SwapGroup { gate_name: attr(c, 0)?, ..Default::default() };
                    for g in &c.children {
                        match g.name.as_str() {
                            "EXTERNAL" => group.external = true,
                            "SWAPGATE" => group.swap_gates.push(parse_pin_id_list(g, ctx)?),
                            _ => ctx.log.warn_unknown_node(&g.name, &c.name),
                        }
                    }
                    self.swap_groups.push(group);
                }
                _ => ctx.log.warn_unknown_node(&c.name, &node.name),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct PartPin {
    pub id: i64,
    pub name: String,
    pub type_: CadstarPinType,
    pub identifier: String,
}

#[derive(Debug, Clone, Default)]
pub struct Part {
    pub id: String,
    pub name: String,
    pub version: i64,
    pub definition: PartDefinition,
    pub part_pins: BTreeMap<i64, PartPin>,
    pub hide_pin_names: bool,
    pub attribute_values: BTreeMap<String, AttributeValue>,
}

impl Part {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.id = attr(node, 0)?;
        self.name = attr(node, 1)?;
        for c in &node.children {
            match c.name.as_str() {
                "VERSION" => self.version = attr_long(c, 0)?,
                "HIDEPINNAMES" => self.hide_pin_names = true,
                "PARTDEFINITION" => self.definition.parse(c, ctx)?,
                "PARTPIN" => {
                    let mut pin = PartPin { id: attr_long(c, 0)?, ..Default::default() };
                    for p in &c.children {
                        match p.name.as_str() {
                            "PINNAME" => pin.name = attr(p, 0)?,
                            "PINTYPE" => pin.type_ = get_pin_type(p, ctx)?,
                            "PINIDENTIFIER" => pin.identifier = attr(p, 0)?,
                            _ => ctx.log.warn_unknown_node(&p.name, &c.name),
                        }
                    }
                    insert_first(&mut self.part_pins, pin.id, pin);
                }
                "ATTR" => {
                    let value = AttributeValue::parse_new(c, ctx)?;
                    insert_first(&mut self.attribute_values, value.attribute_id.clone(), value);
                }
                _ => ctx.log.warn_unknown_node(&c.name, &node.name),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Parts {
    pub part_definitions: BTreeMap<String, Part>,
}

impl Parts {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        for c in &node.children {
            if c.name == "PART" {
                let mut part = Part::default();
                part.parse(c, ctx)?;
                insert_first(&mut self.part_definitions, part.id.clone(), part);
            } else {
                ctx.log.warn_unknown_node(&c.name, &node.name);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Junction {
    pub id: String,
    pub layer_id: String,
    pub location: Point,
    pub group_id: String,
    pub reuse_block_ref: ReuseBlockRef,
    pub fixed: bool,
}

impl Junction {
    pub fn parse_identifiers(&mut self, node: &XNode) -> Result<()> {
        self.id = attr(node, 0)?;
        self.layer_id = attr(node, 1)?;
        Ok(())
    }

    pub fn parse_sub_node(&mut self, c: &XNode, ctx: &mut ParserContext) -> Result<bool> {
        match c.name.as_str() {
            "PT" => self.location.parse(c)?,
            "FIX" => self.fixed = true,
            "GROUPREF" => self.group_id = attr(c, 0)?,
            "REUSEBLOCKREF" => self.reuse_block_ref.parse(c, ctx)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.parse_identifiers(node)?;
        for c in &node.children {
            if !self.parse_sub_node(c, ctx)? {
                ctx.log.warn_unknown_node(&c.name, &node.name);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Connection {
    pub start_node: String,
    pub end_node: String,
    pub route_code_id: String,
    pub fixed: bool,
    pub hidden: bool,
    pub group_id: String,
    pub reuse_block_ref: ReuseBlockRef,
    pub attribute_values: BTreeMap<String, AttributeValue>,
}

impl Connection {
    pub fn parse_identifiers(&mut self, node: &XNode) -> Result<()> {
        self.start_node = attr(node, 0)?;
        self.end_node = attr(node, 1)?;
        self.route_code_id = attr(node, 2)?;
        Ok(())
    }

    pub fn parse_sub_node(&mut self, c: &XNode, ctx: &mut ParserContext) -> Result<bool> {
        match c.name.as_str() {
            "FIX" => self.fixed = true,
            "HIDDEN" => self.hidden = true,
            "GROUPREF" => self.group_id = attr(c, 0)?,
            "REUSEBLOCKREF" => self.reuse_block_ref.parse(c, ctx)?,
            "ATTR" => {
                let value = AttributeValue::parse_new(c, ctx)?;
                insert_first(&mut self.attribute_values, value.attribute_id.clone(), value);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[derive(Debug, Clone)]
pub struct Net {
    pub id: String,
    pub route_code_id: String,
    pub signal_num: i64,
    pub name: String,
    pub highlight: bool,
    pub junctions: BTreeMap<String, Junction>,
    pub attribute_values: BTreeMap<String, AttributeValue>,
    pub net_class_id: String,
    pub spacing_class_id: String,
}

impl Default for Net {
    fn default() -> Net {
        Net {
            id: String::new(),
            route_code_id: String::new(),
            signal_num: UNDEFINED_VALUE,
            name: String::new(),
            highlight: false,
            junctions: BTreeMap::new(),
            attribute_values: BTreeMap::new(),
            net_class_id: String::new(),
            spacing_class_id: String::new(),
        }
    }
}

impl Net {
    pub fn parse_identifiers(&mut self, node: &XNode) -> Result<()> {
        self.id = attr(node, 0)?;
        Ok(())
    }

    pub fn parse_sub_node(&mut self, c: &XNode, ctx: &mut ParserContext) -> Result<bool> {
        match c.name.as_str() {
            "NETCODE" => self.route_code_id = attr(c, 0)?,
            "SIGNAME" => self.name = attr(c, 0)?,
            "SIGNUM" => self.signal_num = attr_long(c, 0)?,
            "HIGHLIT" => self.highlight = true,
            "JPT" => {
                let mut junction = Junction::default();
                junction.parse(c, ctx)?;
                insert_first(&mut self.junctions, junction.id.clone(), junction);
            }
            "NETCLASSREF" => self.net_class_id = attr(c, 0)?,
            "SPACINGCLASS" => self.spacing_class_id = attr(c, 0)?,
            "ATTR" => {
                let value = AttributeValue::parse_new(c, ctx)?;
                insert_first(&mut self.attribute_values, value.attribute_id.clone(), value);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

#[derive(Debug, Clone)]
pub struct DocumentationSymbol {
    pub id: String,
    pub symdef_id: String,
    pub layer_id: String,
    pub origin: Point,
    pub group_id: String,
    pub reuse_block_ref: ReuseBlockRef,
    pub orient_angle: i64,
    pub mirror: bool,
    pub fixed: bool,
    pub readability: Readability,
    pub scale_ratio_numerator: i64,
    pub scale_ratio_denominator: i64,
    pub attribute_values: BTreeMap<String, AttributeValue>,
}

impl DocumentationSymbol {
    pub fn parse(node: &XNode, ctx: &mut ParserContext) -> Result<DocumentationSymbol> {
        let mut symbol = DocumentationSymbol {
            id: attr(node, 0)?,
            symdef_id: attr(node, 1)?,
            layer_id: attr(node, 2)?,
            origin: Point::default(),
            group_id: String::new(),
            reuse_block_ref: ReuseBlockRef::default(),
            orient_angle: 0,
            mirror: false,
            fixed: false,
            readability: Readability::BottomToTop,
            scale_ratio_numerator: 1,
            scale_ratio_denominator: 1,
            attribute_values: BTreeMap::new(),
        };
        let mut origin_parsed = false;
        for c in &node.children {
            match c.name.as_str() {
                "PT" if !origin_parsed => {
                    symbol.origin.parse(c)?;
                    origin_parsed = true;
                }
                "GROUPREF" => symbol.group_id = attr(c, 0)?,
                "REUSEBLOCKREF" => symbol.reuse_block_ref.parse(c, ctx)?,
                "FIX" => symbol.fixed = true,
                "MIRROR" => symbol.mirror = true,
                "READABILITY" => symbol.readability = parse_readability(c, ctx)?,
                "ORIENT" => symbol.orient_angle = attr_long(c, 0)?,
                "ATTR" => {
                    let value = AttributeValue::parse_new(c, ctx)?;
                    insert_first(&mut symbol.attribute_values, value.attribute_id.clone(), value);
                }
                "SCALE" => {
                    symbol.scale_ratio_numerator = attr_long(c, 0)?;
                    symbol.scale_ratio_denominator = attr_long(c, 1)?;
                }
                _ => ctx.log.warn_unknown_node(&c.name, &node.name),
            }
        }
        if !origin_parsed {
            return Err(missing_parameter("PT", &node.name));
        }
        Ok(symbol)
    }
}

#[derive(Debug, Clone)]
pub struct DfltSettings {
    pub color: String,
    pub is_visible: bool,
}

impl Default for DfltSettings {
    fn default() -> DfltSettings {
        DfltSettings { color: String::new(), is_visible: true }
    }
}

#[derive(Debug, Clone)]
pub struct AttrCol {
    pub attribute_id: String,
    pub color: String,
    pub is_visible: bool,
    pub is_pickable: bool,
}

#[derive(Debug, Clone)]
pub struct AttrColors {
    pub default_settings: DfltSettings,
    pub attribute_colors: BTreeMap<String, AttrCol>,
    pub is_visible: bool,
}

impl Default for AttrColors {
    fn default() -> AttrColors {
        AttrColors { default_settings: DfltSettings::default(), attribute_colors: BTreeMap::new(), is_visible: true }
    }
}

impl AttrColors {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        for c in &node.children {
            match c.name.as_str() {
                "DFLTSETTINGS" => {
                    self.default_settings.color = attr(c, 0)?;
                    for s in &c.children {
                        if s.name == "INVISIBLE" {
                            self.default_settings.is_visible = false;
                        } else {
                            ctx.log.warn_unknown_node(&s.name, &c.name);
                        }
                    }
                }
                "ATTRCOL" => {
                    let mut col = AttrCol { attribute_id: attr(c, 0)?, color: attr(c, 1)?, is_visible: true, is_pickable: true };
                    for s in &c.children {
                        match s.name.as_str() {
                            "INVISIBLE" => col.is_visible = false,
                            "NOTPICKABLE" => col.is_pickable = false,
                            _ => ctx.log.warn_unknown_node(&s.name, &c.name),
                        }
                    }
                    insert_first(&mut self.attribute_colors, col.attribute_id.clone(), col);
                }
                "INVISIBLE" => self.is_visible = false,
                _ => ctx.log.warn_unknown_node(&c.name, &node.name),
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct PartNameCol {
    pub color: String,
    pub is_visible: bool,
    pub is_pickable: bool,
}

impl Default for PartNameCol {
    fn default() -> PartNameCol {
        PartNameCol { color: String::new(), is_visible: true, is_pickable: true }
    }
}

impl PartNameCol {
    pub fn parse(&mut self, node: &XNode, ctx: &mut ParserContext) -> Result<()> {
        self.color = attr(node, 0)?;
        for c in &node.children {
            match c.name.as_str() {
                "INVISIBLE" => self.is_visible = false,
                "NOTPICKABLE" => self.is_pickable = false,
                _ => ctx.log.warn_unknown_node(&c.name, &node.name),
            }
        }
        Ok(())
    }
}
