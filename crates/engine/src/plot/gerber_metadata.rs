// Port of KiCad 10.0.8 include/gbr_metadata.h and include/gbr_netlist_metadata.h (the data types).

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum GbrApertureAttrib {
    #[default]
    None,
    EtchedCmp,
    Conductor,
    EdgeCut,
    NonConductor,
    ViaPad,
    ComponentPad,
    SmdPadSmDef,
    SmdPadCuDef,
    BgaPadSmDef,
    BgaPadCuDef,
    ConnectorPad,
    WasherPad,
    TestPoint,
    FiducialGlbl,
    FiducialLocal,
    HeatsinkPad,
    CastellatedPad,
    CastellatedDrill,
    PressfitDrill,
    ViaDrill,
    Backdrill,
    CmpDrill,
    CmpOblongDrill,
    CmpPosition,
    Pad1Pos,
    PadOtherPos,
    CmpBody,
    CmpLead2Lead,
    CmpFootprint,
    CmpCourtyard,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GbrApertureMetadata {
    pub apert_attribute: GbrApertureAttrib,
    pub custom_attribute: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GbrDataField {
    pub field: String,
    pub use_utf8: bool,
    pub escape_string: bool,
}

impl GbrDataField {
    pub fn set_field(&mut self, field: &str, use_utf8: bool, escape_string: bool) {
        self.field = field.to_string();
        self.use_utf8 = use_utf8;
        self.escape_string = escape_string;
    }

    pub fn clear(&mut self) {
        *self = GbrDataField::default();
    }

    pub fn is_empty(&self) -> bool {
        self.field.is_empty()
    }
}

pub const GBR_NETINFO_UNSPECIFIED: i32 = 0;
pub const GBR_NETINFO_PAD: i32 = 1;
pub const GBR_NETINFO_NET: i32 = 2;
pub const GBR_NETINFO_CMP: i32 = 4;
pub const GBR_NETINFO_ALL: i32 = GBR_NETINFO_PAD | GBR_NETINFO_NET | GBR_NETINFO_CMP;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GbrNetlistMetadata {
    pub net_attrib_type: i32,
    pub not_in_net: bool,
    pub padname: GbrDataField,
    pub pad_pin_function: GbrDataField,
    pub cmpref: String,
    pub netname: String,
    pub extra_data: String,
    pub try_keep_previous_attributes: bool,
}

impl GbrNetlistMetadata {
    pub fn clear_attribute(&mut self, name: Option<&str>) {
        let clear_all = |m: &mut GbrNetlistMetadata| {
            m.padname.clear();
            m.pad_pin_function.clear();
            m.cmpref.clear();
            m.netname.clear();
        };
        if self.net_attrib_type == GBR_NETINFO_UNSPECIFIED {
            clear_all(self);
            return;
        }
        match name {
            None | Some("") | Some(".CN") => {
                self.net_attrib_type = GBR_NETINFO_UNSPECIFIED;
                clear_all(self);
            }
            Some(".C") => {
                self.net_attrib_type &= !GBR_NETINFO_CMP;
                self.cmpref.clear();
            }
            Some(".N") => {
                self.net_attrib_type &= !GBR_NETINFO_NET;
                self.netname.clear();
            }
            Some(".P") => {
                self.net_attrib_type &= !GBR_NETINFO_PAD;
                self.padname.clear();
                self.pad_pin_function.clear();
            }
            Some(_) => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GbrMetadata {
    pub aperture_metadata: GbrApertureMetadata,
    pub netlist_metadata: GbrNetlistMetadata,
    pub is_copper: bool,
}

impl GbrMetadata {
    pub fn set_aperture_attrib(&mut self, attrib: GbrApertureAttrib) {
        self.aperture_metadata.apert_attribute = attrib;
    }

    pub fn set_custom_aperture_attrib(&mut self, custom: &str) {
        self.aperture_metadata.apert_attribute = GbrApertureAttrib::Other;
        self.aperture_metadata.custom_attribute = custom.to_string();
    }

    pub fn set_net_attrib_type(&mut self, kind: i32) {
        self.netlist_metadata.net_attrib_type = kind;
    }

    pub fn set_net_name(&mut self, name: &str) {
        self.netlist_metadata.netname = name.to_string();
    }

    pub fn set_pad_name(&mut self, name: &str, use_utf8: bool, escape_string: bool) {
        self.netlist_metadata.padname.set_field(name, use_utf8, escape_string);
    }

    pub fn set_pad_pin_function(&mut self, function: &str, use_utf8: bool, escape_string: bool) {
        self.netlist_metadata.pad_pin_function.set_field(function, use_utf8, escape_string);
    }

    pub fn set_cmp_reference(&mut self, reference: &str) {
        self.netlist_metadata.cmpref = reference.to_string();
    }
}
