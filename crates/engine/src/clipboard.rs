// Port of KiCad 10.0.8 common/clipboard.cpp (SaveClipboard with MIME data, GetClipboardUTF8, SaveTabularDataToClipboard
// and GetTabularDataFromClipboard): what a copy puts on the clipboard and what a paste reads from it, without the
// operating system clipboard of wxWidgets.

use crate::csv::{auto_decode_csv, write_lines};

pub const KICAD_MIME_TYPE: &str = "application/kicad";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipboardMimeData {
    pub mime_type: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clipboard {
    pub text: Option<String>,
    pub custom: Vec<ClipboardMimeData>,
}

impl Clipboard {
    pub fn save(&mut self, text: &str, mime_data: &[ClipboardMimeData]) {
        self.text = Some(text.to_string());
        self.custom = mime_data.iter().filter(|entry| !entry.data.is_empty()).cloned().collect();
    }

    pub fn get_utf8(&self) -> Vec<u8> {
        if let Some(entry) = self.custom.iter().find(|entry| entry.mime_type == KICAD_MIME_TYPE) {
            return entry.data.clone();
        }
        self.text.clone().unwrap_or_default().into_bytes()
    }

    pub fn save_tabular_data(&mut self, data: &[Vec<String>]) {
        self.text = Some(write_lines(data));
        self.custom.clear();
    }

    pub fn get_tabular_data(&self) -> Option<Vec<Vec<String>>> {
        self.text.as_deref().and_then(auto_decode_csv)
    }
}
