use super::{State, open};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Bom,
    Docs,
}

impl State {
    pub fn page(&self) -> Option<Page> {
        if self.manager.shown || !matches!(self.opening, open::Opening::Ready) {
            return None;
        }
        if self.fields_table.is_some() {
            Some(Page::Bom)
        } else if self.docs.is_some() {
            Some(Page::Docs)
        } else {
            None
        }
    }

    pub fn leave_page(&mut self) -> bool {
        self.docs = None;
        self.leave_fields_table()
    }
}
