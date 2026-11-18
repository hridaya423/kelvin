// Port of KiCad 10.0.8 eeschema/sch_symbol.cpp (Get/SetDNP, Get/SetExcludedFromBOM, …Sim, …Board, …PosFiles,
// GetFieldText, SetFieldText, SetValueFieldText, GetVariant, AddVariant, DeleteVariant, RenameVariant, CopyVariant)
// and eeschema/sch_sheet_path.cpp (SCH_SYMBOL_VARIANT::InitializeAttributes, HasDifferentials).

use super::Attribute;
use crate::sch::common::KiidPath;
use crate::sch::field::FieldId;
use crate::sch::symbol::{Symbol, SymbolInstance, Variant};

impl Symbol {
    fn base_attribute(&self, attribute: Attribute) -> bool {
        match attribute {
            Attribute::Dnp => self.dnp,
            Attribute::ExcludedFromBom => self.excluded_from_bom,
            Attribute::ExcludedFromSim => self.excluded_from_sim,
            Attribute::ExcludedFromBoard => self.excluded_from_board,
            Attribute::ExcludedFromPosFiles => self.excluded_from_pos_files,
        }
    }

    fn set_base_attribute(&mut self, attribute: Attribute, enable: bool) {
        match attribute {
            Attribute::Dnp => self.dnp = enable,
            Attribute::ExcludedFromBom => self.excluded_from_bom = enable,
            Attribute::ExcludedFromSim => self.excluded_from_sim = enable,
            Attribute::ExcludedFromBoard => self.excluded_from_board = enable,
            Attribute::ExcludedFromPosFiles => self.excluded_from_pos_files = enable,
        }
    }

    fn instance_mut(&mut self, path: &KiidPath) -> Option<&mut SymbolInstance> {
        self.instances.iter_mut().find(|instance| &instance.path == path)
    }

    /// `SCH_SYMBOL_VARIANT( aName )` followed by `InitializeAttributes( *this )`.
    pub fn new_variant(&self, name: &str) -> Variant {
        let mut variant = Variant { name: name.to_string(), ..Variant::default() };
        Attribute::ALL.into_iter().for_each(|attribute| variant.set(attribute, self.base_attribute(attribute)));
        variant
    }

    /// `SCH_SYMBOL_VARIANT::HasDifferentials`.
    pub fn has_differentials(&self, variant: &Variant) -> bool {
        Attribute::ALL.into_iter().any(|attribute| variant.get(attribute) != self.base_attribute(attribute)) || !variant.fields.is_empty()
    }

    /// `GetDNP( aInstance, aVariantName )` and the four `GetExcludedFrom…`: the variant of the instance, else the
    /// symbol's own flag.
    pub fn get_attribute(&self, attribute: Attribute, path: Option<&KiidPath>, variant: &str) -> bool {
        let Some(path) = path.filter(|_| !variant.is_empty()) else { return self.base_attribute(attribute) };
        match self.instance(path).and_then(|instance| instance.variants.get(variant)) {
            Some(found) => found.get(attribute),
            None => self.base_attribute(attribute),
        }
    }

    /// `SetDNP( aEnable, aInstance, aVariantName )` and the four `SetExcludedFrom…`. A variant that the instance lacks
    /// is created only when the value differs from the symbol's flag. False for a path without an instance, where
    /// KiCad's `wxCHECK_MSG` returns.
    pub fn set_attribute(&mut self, attribute: Attribute, enable: bool, path: Option<&KiidPath>, variant: &str) -> bool {
        let Some(path) = path.filter(|_| !variant.is_empty()) else {
            self.set_base_attribute(attribute, enable);
            return true;
        };
        let base = self.base_attribute(attribute);
        let mut created = self.new_variant(variant);
        created.set(attribute, enable);
        let Some(instance) = self.instance_mut(path) else { return false };
        if let Some(existing) = instance.variants.get_mut(variant) {
            existing.set(attribute, enable);
        } else if enable != base {
            instance.variants.insert(variant.to_string(), created);
        }
        true
    }

    /// `GetFieldText` for every field but the reference, which comes from the instance (`GetRef`): the variant's
    /// value of the field, else the field's own text. None for a field the symbol lacks.
    pub fn get_field_text(&self, name: &str, path: Option<&KiidPath>, variant: &str) -> Option<String> {
        let field = &self.fields[self.field_by_name(name)?];
        if !variant.is_empty()
            && let Some(value) = path.and_then(|path| self.instance(path)).and_then(|instance| instance.variants.get(variant)?.fields.get(name))
        {
            return Some(value.clone());
        }
        Some(field.text.text.clone())
    }

    /// `SetFieldText` for every field but the reference: without a variant the field takes the text when it differs;
    /// with one, the variant holds the text only while it differs from the field's own text. False for a field the
    /// symbol lacks or a path without an instance.
    pub fn set_field_text(&mut self, name: &str, text: &str, path: Option<&KiidPath>, variant: &str) -> bool {
        let Some(at) = self.field_by_name(name) else { return false };
        if self.fields[at].id == FieldId::Reference {
            return false;
        }
        let default_text = self.fields[at].text.text.clone();
        if variant.is_empty() {
            if text != default_text {
                self.fields[at].set_text(text);
            }
            return true;
        }
        let mut created = self.new_variant(variant);
        created.fields.insert(name.to_string(), text.to_string());
        let Some(instance) = path.and_then(|path| self.instance_mut(path)) else { return false };
        if let Some(existing) = instance.variants.get_mut(variant) {
            if text != default_text {
                existing.fields.insert(name.to_string(), text.to_string());
            } else {
                existing.fields.remove(name);
            }
        } else if text != default_text {
            instance.variants.insert(variant.to_string(), created);
        }
        true
    }

    /// `SetValueFieldText`: with a variant, the variant always holds the value, even when it equals the field's.
    pub fn set_value_field_text(&mut self, value: &str, path: Option<&KiidPath>, variant: &str) -> bool {
        let Some(path) = path.filter(|_| !variant.is_empty()) else {
            self.field_mut(FieldId::Value).set_text(value);
            return true;
        };
        let name = FieldId::Value.canonical_name();
        let mut created = self.new_variant(variant);
        created.fields.insert(name.clone(), value.to_string());
        let Some(instance) = self.instance_mut(path) else { return false };
        match instance.variants.get_mut(variant) {
            Some(existing) => {
                existing.fields.insert(name, value.to_string());
            }
            None => {
                instance.variants.insert(variant.to_string(), created);
            }
        }
        true
    }

    /// `GetVariant`.
    pub fn get_variant(&self, path: &KiidPath, name: &str) -> Option<&Variant> {
        self.instance(path)?.variants.get(name)
    }

    /// `AddVariant`: an existing variant of that name stays, as `std::map::insert` keeps it.
    pub fn add_variant(&mut self, path: &KiidPath, variant: Variant) {
        if let Some(instance) = self.instance_mut(path) {
            instance.variants.entry(variant.name.clone()).or_insert(variant);
        }
    }

    /// `DeleteVariant`.
    pub fn delete_variant(&mut self, path: &KiidPath, name: &str) {
        if let Some(instance) = self.instance_mut(path) {
            instance.variants.remove(name);
        }
    }

    /// `RenameVariant`: the old entry goes; an entry already named `new` stays.
    pub fn rename_variant(&mut self, path: &KiidPath, old: &str, new: &str) {
        let Some(instance) = self.instance_mut(path) else { return };
        let Some(mut variant) = instance.variants.remove(old) else { return };
        variant.name = new.to_string();
        instance.variants.entry(new.to_string()).or_insert(variant);
    }

    /// `CopyVariant`.
    pub fn copy_variant(&mut self, path: &KiidPath, source: &str, new: &str) {
        let Some(instance) = self.instance_mut(path) else { return };
        let Some(mut variant) = instance.variants.get(source).cloned() else { return };
        variant.name = new.to_string();
        instance.variants.entry(new.to_string()).or_insert(variant);
    }
}
