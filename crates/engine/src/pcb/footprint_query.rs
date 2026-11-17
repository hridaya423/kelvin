// Port of KiCad 10.0.8 pcbnew/footprint.cpp: the field, attribute and variant getters that exporters read.

use super::footprint::{Footprint, FP_DNP, FP_EXCLUDE_FROM_BOM, FP_EXCLUDE_FROM_POS_FILES};
use super::footprint_variant::FootprintVariant;
use super::layer::B_CU;
use super::text::FieldId;

const DEFAULT_VARIANT_NAME: &str = "< Default >";

fn is_default_variant(name: &str) -> bool {
    name.is_empty() || name.to_lowercase() == DEFAULT_VARIANT_NAME.to_lowercase()
}

impl Footprint {
    fn mandatory_field_text(&self, id: FieldId) -> &str {
        self.fields.iter().find(|f| f.id == id).map_or("", |f| f.text.base.text.as_str())
    }

    /// `GetReference`.
    pub fn reference(&self) -> &str {
        self.mandatory_field_text(FieldId::Reference)
    }

    /// `GetValue`.
    pub fn value(&self) -> &str {
        self.mandatory_field_text(FieldId::Value)
    }

    /// `GetField( name )->GetText()`, with the canonical names of the mandatory fields.
    pub fn field_text(&self, name: &str) -> Option<&str> {
        self.fields.iter().find(|f| f.name() == name).map(|f| f.text.base.text.as_str())
    }

    pub fn is_flipped(&self) -> bool {
        self.layer == B_CU
    }

    pub fn is_dnp(&self) -> bool {
        self.attributes & FP_DNP != 0
    }

    pub fn is_excluded_from_bom(&self) -> bool {
        self.attributes & FP_EXCLUDE_FROM_BOM != 0
    }

    pub fn is_excluded_from_pos_files(&self) -> bool {
        self.attributes & FP_EXCLUDE_FROM_POS_FILES != 0
    }

    /// `GetVariant`: the map compares names without case.
    pub fn variant(&self, name: &str) -> Option<&FootprintVariant> {
        let lower = name.to_lowercase();
        self.variants.iter().find(|v| v.name.to_lowercase() == lower)
    }

    pub fn dnp_for_variant(&self, variant: &str) -> bool {
        if is_default_variant(variant) {
            return self.is_dnp();
        }
        self.variant(variant).map_or(self.is_dnp(), |v| v.dnp)
    }

    pub fn excluded_from_bom_for_variant(&self, variant: &str) -> bool {
        if is_default_variant(variant) {
            return self.is_excluded_from_bom();
        }
        self.variant(variant).map_or(self.is_excluded_from_bom(), |v| v.excluded_from_bom)
    }

    pub fn excluded_from_pos_files_for_variant(&self, variant: &str) -> bool {
        if is_default_variant(variant) {
            return self.is_excluded_from_pos_files();
        }
        self.variant(variant).map_or(self.is_excluded_from_pos_files(), |v| v.excluded_from_pos_files)
    }

    /// `GetFieldValueForVariant`.
    pub fn field_value_for_variant(&self, variant: &str, field: &str) -> String {
        if !is_default_variant(variant) {
            if let Some(value) = self.variant(variant).and_then(|v| v.fields.get(field)) {
                return value.clone();
            }
        }
        self.field_text(field).unwrap_or("").to_string()
    }
}
