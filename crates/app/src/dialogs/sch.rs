mod annotate;
pub mod find;
mod increment;

use serde_json::{Value, json};

use super::{Dialog, Values};
use crate::shell::palette::form::Form;

pub use annotate::ANNOTATE;
pub use find::FIND_REPLACE;
pub use increment::INCREMENT;

pub static DIALOGS: [&Dialog; 3] = [&ANNOTATE, &INCREMENT, &FIND_REPLACE];

fn text<'a>(values: &'a Values, name: &str) -> &'a str {
    values.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn on(values: &Values, name: &str) -> bool {
    values.get(name) == Some(&Value::Bool(true))
}

/// The editor's current sheet, as the engine names it: the document, and the page number for a document that several
/// sheets use.
fn current_sheet(args: &mut Values, form: &Form) {
    if let Some(document) = &form.document {
        args.insert("document".into(), json!(document));
    }
    if let Some(page) = &form.page {
        args.insert("page".into(), json!(page));
    }
}
