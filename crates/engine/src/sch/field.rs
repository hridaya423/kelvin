// Port of KiCad 10.0.8 eeschema/sch_field.cpp, common/template_fieldnames.cpp and the drawing.field_names parameter
// of eeschema/schematic_settings.cpp.

use serde_json::Value;

use super::common::EdaText;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FieldId {
    User,
    Reference,
    Value,
    Footprint,
    Datasheet,
    Description,
    IntersheetRefs,
    SheetName,
    SheetFilename,
    SheetUser,
}

pub const MANDATORY_FIELDS: [FieldId; 5] =
    [FieldId::Reference, FieldId::Value, FieldId::Footprint, FieldId::Datasheet, FieldId::Description];
pub const SHEET_MANDATORY_FIELDS: [FieldId; 2] = [FieldId::SheetName, FieldId::SheetFilename];

impl FieldId {
    pub fn canonical_name(self) -> String {
        match self {
            FieldId::Reference => "Reference".to_string(),
            FieldId::Value => "Value".to_string(),
            FieldId::Footprint => "Footprint".to_string(),
            FieldId::Datasheet => "Datasheet".to_string(),
            FieldId::Description => "Description".to_string(),
            FieldId::SheetName => "Sheetname".to_string(),
            FieldId::SheetFilename => "Sheetfile".to_string(),
            FieldId::IntersheetRefs => "Intersheetrefs".to_string(),
            FieldId::User | FieldId::SheetUser => "Field42".to_string(),
        }
    }

    pub fn is_mandatory(self) -> bool {
        !matches!(self, FieldId::User | FieldId::SheetUser)
    }
}

/// What owns a field. KiCad decides field naming and identity by the parent's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldParent {
    LibSymbol,
    Symbol,
    Sheet,
    Label,
    GlobalLabel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub id: FieldId,
    pub ordinal: i32,
    pub name: String,
    pub text: EdaText,
    pub show_name: bool,
    pub can_autoplace: bool,
    pub private: bool,
    /// The name is a text variable such as `${DNP}`; the value is the name and cannot be set.
    pub generated: bool,
}

impl Field {
    pub fn new(id: FieldId, name: &str, ordinal: i32) -> Field {
        let mut field = Field {
            id,
            ordinal,
            name: String::new(),
            text: EdaText::new(""),
            show_name: false,
            can_autoplace: true,
            private: false,
            generated: false,
        };
        field.set_name(&if name.is_empty() { id.canonical_name() } else { name.to_string() });
        field
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_string();
        self.generated = is_generated_field(name);
        if self.generated {
            self.text.text = name.to_string();
        }
    }

    pub fn set_text(&mut self, text: &str) {
        if self.generated {
            return;
        }
        self.text.text = if self.id.is_mandatory() { strip_whitespace(text).to_string() } else { text.to_string() };
    }

    pub fn ordinal(&self) -> i32 {
        if self.id.is_mandatory() { self.id as i32 } else { self.ordinal }
    }

    /// `SCH_FIELD::GetCanonicalName`, the name a schematic file stores.
    pub fn canonical_name(&self, parent: FieldParent) -> String {
        if matches!(parent, FieldParent::Label | FieldParent::GlobalLabel) && is_netclass_label_field_name(&self.name) {
            return "Netclass".to_string();
        }
        if self.id.is_mandatory() { self.id.canonical_name() } else { self.name.clone() }
    }

    /// `SCH_FIELD::GetName` for a field outside a label.
    pub fn display_name(&self) -> String {
        if self.id.is_mandatory() {
            self.id.canonical_name()
        } else if self.name.is_empty() {
            format!("Field{}", self.ordinal)
        } else {
            self.name.clone()
        }
    }
}

pub fn is_generated_field(name: &str) -> bool {
    name.strip_prefix("${")
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|inner| inner.chars().all(|c| c.is_alphanumeric() || c == '_'))
}

/// `wxString::Strip( both )`.
pub fn strip_whitespace(text: &str) -> &str {
    text.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'))
}

pub fn is_netclass_label_field_name(name: &str) -> bool {
    const TRANSLATIONS: [&str; 39] = [
        "Net Class",
        "صنف الشبكة",
        "Верига Клас",
        "Classe de xarxa",
        "Třídy spojů",
        "Netklasse",
        "Netzklasse",
        "Κλάση Δικτύου",
        "Clase de red",
        "Ühendusniidiklass",
        "Verkkoluokka",
        "Classe d'Equipot",
        "מחלקת רשת",
        "नेट क्लास",
        "Hálózatosztály",
        "Kelas Net",
        "Netclass",
        "ネットクラス",
        "ქსელის კლასი",
        "네트 클래스",
        "Grandinių klasė",
        "Tīklu klase",
        "Nettklasse",
        "Klasy sieci",
        "Classes da rede",
        "Classe de Rede",
        "Класс цепей",
        "Triedy spojov",
        "Razred vozlišča",
        "Класа везе",
        "Nätklass",
        "நிகர வகுப்பு",
        "నెట్ క్లాస్",
        "เน็ตคลาส",
        "Ağ Sınıfı",
        "Клас зв'язків",
        "Lớp mạng",
        "网络类",
        "網路類",
    ];
    name == "Netclass" || TRANSLATIONS.contains(&name)
}

pub fn next_field_ordinal(fields: &[Field]) -> i32 {
    fields.iter().map(|field| field.ordinal() + 1).fold(42, i32::max)
}

/// The `drawing.field_names` parameter: the templates of a JSON list, each with a name, `url`, and `visible`, as
/// `TEMPLATES::AddTemplateFieldName` keeps them.
pub fn template_field_names(json: Option<&Value>) -> Vec<(String, bool)> {
    let mut templates: Vec<(String, bool)> = Vec::new();
    for entry in json.and_then(Value::as_array).into_iter().flatten() {
        let (Some(name), Some(_), Some(visible)) =
            (entry.get("name").and_then(Value::as_str), entry.get("url").and_then(Value::as_bool), entry.get("visible").and_then(Value::as_bool))
        else {
            continue;
        };
        if MANDATORY_FIELDS.iter().any(|id| id.canonical_name().to_lowercase() == name.to_lowercase()) {
            continue;
        }
        match templates.iter_mut().find(|(existing, _)| existing == name) {
            Some(template) => template.1 = visible,
            None => templates.push((name.to_string(), visible)),
        }
    }
    templates
}
