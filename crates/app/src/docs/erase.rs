use kelvin_engine::project::book_edit::{self, Delete, Edit};

use super::agent::counted;
use super::docs;
use crate::shell::State;
use crate::shell::confirm::{self, Dialog, Reply};

impl State {
    pub fn docs_ask_delete(&mut self, page: &str) {
        if !self.docs_keep_draft() {
            return;
        }
        let d = docs(self);
        let left = book_edit::linking(&d.dir, page).unwrap_or_default();
        let title = format!("Delete {}?", d.title_of(page));
        let links = if left.is_empty() { String::new() } else { format!(" {} to it and would lead nowhere: {}.", counted(left.len(), "page links", "pages link"), left.join(", ")) };
        let words = format!("{page} goes, with its line in the index.{links} You can bring it back until you close the project.");
        let page = page.to_owned();
        let dialog = Dialog::new(&title, &words, move |s: &mut State, answer| {
            if answer.reply == Reply::Yes {
                s.docs_delete(page);
            }
        });
        confirm::show(self, dialog.buttons(&[(Reply::Yes, "Delete"), (Reply::Cancel, "Cancel")], Some(Reply::Cancel)).destructive(Reply::Yes));
    }

    fn docs_delete(&mut self, page: String) {
        let Some(d) = self.docs.as_mut() else { return };
        let edit = Edit::Delete(Delete { page });
        match book_edit::apply(&d.dir, &d.project, &edit) {
            Ok(done) => {
                d.landing = Some(done.clone());
                let review = d.review_of_edit("", &edit, done);
                d.keep_for_undo(review);
                d.resume();
            }
            Err(error) => d.error = Some(error.to_string()),
        }
    }
}
