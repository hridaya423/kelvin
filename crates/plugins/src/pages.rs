use kelvin_engine::core::Engine;
use kelvin_engine::project::book::{self, BookError};
use kelvin_engine::project::book_edit::{self, Edit};
use serde_json::{Value, json};

use crate::error::Failure;
use crate::outputs::{self, Outputs, Reach};

fn failed(call: &str, error: BookError) -> Failure {
    Failure::new("the page is as it was", call, error.to_string(), "kelvin.pages.list() gives the pages; correct the call and run it again")
}

pub(crate) fn list(engine: &Engine, call: &str) -> Result<Value, Failure> {
    let dir = outputs::project_dir(engine, call)?;
    let book = book::read(&dir).map_err(|error| failed(call, error))?;
    let listed = book.chapters().map(|chapter| json!({ "page": chapter.page, "title": chapter.title, "number": chapter.number, "depth": chapter.depth }));
    let loose = book.unlisted.iter().map(|page| json!({ "page": page, "in_index": false }));
    Ok(listed.chain(loose).collect())
}

pub(crate) fn edit(engine: &Engine, reach: &Reach, out: &mut Outputs, op: &str, call: &str, given: Value) -> Result<Value, Failure> {
    let dir = outputs::project_dir(engine, call)?;
    let edit = Edit::asked(op, given).unwrap_or_else(|| Err("no such page operation".into())).map_err(|cause| Failure::new("bad argument", call, cause, "kelvin.help(\"kelvin.pages\") shows the arguments"))?;
    let project = engine.project.as_ref().map(|project| project.name.clone()).unwrap_or_default();
    let done = if reach.dry { book_edit::preview(&dir, &project, &edit) } else { book_edit::apply(&dir, &project, &edit) }.map_err(|error| failed(call, error))?;
    if !reach.dry && !matches!(edit, Edit::Delete(_)) {
        out.record(&book::page_path(&dir, &done.page));
    }
    let mut reply = json!({ "page": done.page, "links_changed_in": done.relinked() });
    if matches!(edit, Edit::Delete(_)) {
        reply = json!({ "deleted": done.from });
    }
    if reach.dry {
        reply["written"] = json!(false);
    }
    Ok(reply)
}
