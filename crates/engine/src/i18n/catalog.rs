// Forced by GNU gettext: the .mo catalogue format that wxTranslations loads for kicad.mo.

use std::collections::HashMap;

use super::plural::PluralForms;

const MAGIC: u32 = 0x9504_12de;
const CONTEXT_SEPARATOR: char = '\u{4}';

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    TooShort,
    BadMagic,
    OutOfRange { entry: u32 },
    NotUtf8 { entry: u32 },
}

impl std::fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CatalogError::TooShort => write!(formatter, "the catalogue is shorter than its header"),
            CatalogError::BadMagic => write!(formatter, "the catalogue has no .mo magic number"),
            CatalogError::OutOfRange { entry } => write!(formatter, "the entry {entry} of the catalogue lies outside the file"),
            CatalogError::NotUtf8 { entry } => write!(formatter, "the entry {entry} of the catalogue is not UTF-8"),
        }
    }
}

impl std::error::Error for CatalogError {}

#[derive(Debug, Clone, Default)]
pub struct MsgCatalog {
    messages: HashMap<String, Vec<String>>,
    plural: Option<PluralForms>,
}

struct Reader<'a> {
    data: &'a [u8],
    swapped: bool,
}

impl Reader<'_> {
    fn word(&self, offset: usize) -> Option<u32> {
        let bytes: [u8; 4] = self.data.get(offset..offset.checked_add(4)?)?.try_into().ok()?;
        Some(if self.swapped { u32::from_be_bytes(bytes) } else { u32::from_le_bytes(bytes) })
    }

    fn string(&self, table: usize, index: u32) -> Option<&[u8]> {
        let entry = table.checked_add(usize::try_from(index).ok()?.checked_mul(8)?)?;
        let length = self.word(entry)? as usize;
        let offset = self.word(entry + 4)? as usize;
        self.data.get(offset..offset.checked_add(length)?)
    }
}

impl MsgCatalog {
    pub fn from_bytes(data: &[u8]) -> Result<MsgCatalog, CatalogError> {
        if data.len() < 28 {
            return Err(CatalogError::TooShort);
        }
        let magic = u32::from_le_bytes(data[..4].try_into().unwrap_or_default());
        let swapped = match magic {
            MAGIC => false,
            value if value == MAGIC.swap_bytes() => true,
            _ => return Err(CatalogError::BadMagic),
        };
        let reader = Reader { data, swapped };
        let count = reader.word(8).ok_or(CatalogError::TooShort)?;
        let original_table = reader.word(12).ok_or(CatalogError::TooShort)? as usize;
        let translation_table = reader.word(16).ok_or(CatalogError::TooShort)? as usize;
        let mut catalog = MsgCatalog::default();
        for entry in 0..count {
            let original = reader.string(original_table, entry).ok_or(CatalogError::OutOfRange { entry })?;
            let translation = reader.string(translation_table, entry).ok_or(CatalogError::OutOfRange { entry })?;
            let translation = std::str::from_utf8(translation).map_err(|_| CatalogError::NotUtf8 { entry })?;
            if original.is_empty() {
                catalog.plural = translation
                    .lines()
                    .find_map(|line| line.strip_prefix("Plural-Forms:"))
                    .and_then(PluralForms::parse);
                continue;
            }
            let singular = original.split(|byte| *byte == 0).next().unwrap_or_default();
            let singular = std::str::from_utf8(singular).map_err(|_| CatalogError::NotUtf8 { entry })?;
            let forms: Vec<String> = translation.split('\0').map(str::to_string).collect();
            if !forms[0].is_empty() {
                catalog.messages.insert(singular.to_string(), forms);
            }
        }
        Ok(catalog)
    }

    pub fn len(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    pub fn get(&self, message: &str, context: Option<&str>) -> Option<&str> {
        self.form(message, context, 0)
    }

    pub fn get_plural(&self, message: &str, n: u64, context: Option<&str>) -> Option<&str> {
        let index = self.plural.as_ref().map_or(0, |plural| plural.index(n));
        self.form(message, context, index as usize)
    }

    fn form(&self, message: &str, context: Option<&str>, index: usize) -> Option<&str> {
        let found = match context.filter(|context| !context.is_empty()) {
            Some(context) => self.messages.get(&format!("{context}{CONTEXT_SEPARATOR}{message}")).or_else(|| self.messages.get(message)),
            None => self.messages.get(message),
        };
        found?.get(index).map(String::as_str).filter(|form| !form.is_empty())
    }
}
