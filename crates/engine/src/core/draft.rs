use std::collections::BTreeSet;

use crate::kiid::Kiid;

use super::commit::Picker;
use super::design::{Design, DocId, Held, Item};
use super::{Applied, Author, BatchError, Call, CommandError, Diff, Engine, Entry, Named, pcb_zone_damage, typed_items};

#[derive(Debug)]
pub struct Draft {
    pickers: Vec<Picker>,
    dirty_zones: BTreeSet<Kiid>,
    modified: BTreeSet<DocId>,
    project_modified: bool,
    drc_rules_modified: bool,
    revision: u64,
    named: Named,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftMark(usize, usize, bool);

#[derive(Debug)]
pub struct Parked {
    draft: Draft,
    revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stale;

impl std::fmt::Display for Stale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the design changed after these changes were prepared; run them again")
    }
}

impl std::error::Error for Stale {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Busy;

impl std::fmt::Display for Busy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(BUSY)
    }
}

impl std::error::Error for Busy {}

pub(super) const BUSY: &str = "a plugin run is in progress; wait for it or cancel it";

impl Draft {
    pub fn mark(&self) -> DraftMark {
        DraftMark(self.pickers.len(), self.named.ids.len(), self.named.renets_connected)
    }
}

impl Engine {
    pub fn drafting(&self) -> bool {
        self.drafting.is_some()
    }

    pub fn is_current(&self, parked: &Parked) -> bool {
        parked.revision == self.revision
    }

    pub fn begin_draft(&mut self) -> Result<Draft, Busy> {
        if self.drafting.is_some() {
            return Err(Busy);
        }
        self.end_route();
        self.drafting = Some(BTreeSet::new());
        Ok(Draft {
            pickers: Vec::new(),
            dirty_zones: self.dirty_zones.clone(),
            modified: self.modified.clone(),
            project_modified: self.project_modified,
            drc_rules_modified: self.drc_rules_modified,
            revision: self.revision,
            named: Named::default(),
        })
    }

    pub fn extend_draft(&mut self, draft: &mut Draft, calls: &[Call]) -> Result<Applied, BatchError> {
        let mut calls = calls.to_vec();
        let fills_dirty = calls.iter().any(|call| call.command == "zone.fill_dirty");
        if fills_dirty && !draft.dirty_zones.is_empty() {
            let dirty: Vec<String> = draft.dirty_zones.iter().map(Kiid::to_string).collect();
            for call in calls.iter_mut().filter(|call| call.command == "zone.fill_dirty") {
                if call.args.get("zones").is_none() {
                    call.args = serde_json::json!({ "zones": dirty });
                }
            }
        }
        let (pickers, output, files) = self.run(&calls, typed_items::Typed::default())?;
        if !files.is_empty() {
            self.put_back(pickers);
            let index = calls.len().saturating_sub(1);
            let command = calls.get(index).map_or_else(String::new, |call| call.command.clone());
            return Err(BatchError { index, command, error: CommandError::Refused("the command writes files outside the design".to_string()) });
        }
        let description = super::describe(&calls);
        draft.named.join(Named::of(&calls));
        if pickers.is_empty() {
            return Ok(Applied { revision: self.revision, description, diff: Diff::default(), output });
        }
        let diff = self.diff(&pickers);
        self.record(&pickers);
        if fills_dirty {
            draft.dirty_zones.clear();
        }
        if !calls.iter().all(|call| pcb_zone_damage::FILL_COMMANDS.contains(&call.command.as_str())) {
            pcb_zone_damage::mark_dirty(&self.design, &pickers, &mut draft.dirty_zones);
        }
        draft.pickers.extend(pickers);
        Ok(Applied { revision: self.revision, description, diff, output })
    }

    pub fn draft_diff(&self, draft: &Draft) -> Diff {
        let mut diff = self.diff(&draft.pickers);
        let mut first: Vec<(DocId, &Held)> = Vec::new();
        for picker in &draft.pickers {
            if let Picker::Changed { doc, item, .. } = picker
                && !first.iter().any(|(seen, held)| *seen == *doc && held.uuid() == item.uuid())
            {
                first.push((*doc, item));
            }
        }
        let unchanged = |change: &super::ItemChange| {
            first.iter().any(|(doc, held)| {
                held.uuid().to_string() == change.id
                    && self.design.name(*doc) == change.document
                    && self.design.locate(*doc, held.uuid()).is_some_and(|slot| same(held, &self.design.get(*doc, slot)))
            })
        };
        diff.modified.retain(|change| !unchanged(change));
        diff
    }

    pub fn rewind_draft(&mut self, draft: &mut Draft, mark: DraftMark) {
        draft.named.ids.truncate(mark.1);
        draft.named.renets_connected = mark.2;
        if mark.0 >= draft.pickers.len() {
            return;
        }
        let tail = draft.pickers.split_off(mark.0);
        self.put_back(tail);
        self.next_revision();
    }

    pub fn commit_draft(&mut self, draft: Draft, label: &str, author: Author) -> Applied {
        self.drafting = None;
        let Draft { pickers, dirty_zones, named, .. } = draft;
        if pickers.is_empty() {
            return Applied { revision: self.revision, description: label.to_string(), diff: Diff::default(), output: Vec::new() };
        }
        let diff = self.diff(&pickers);
        self.dirty_zones = dirty_zones;
        self.undo.push(Entry { label: label.to_string(), author, pickers, named });
        self.redo.clear();
        Applied { revision: self.revision, description: label.to_string(), diff, output: Vec::new() }
    }

    pub fn abort_draft(&mut self, draft: Draft) {
        self.take_back(draft);
    }

    pub fn park_draft(&mut self, draft: Draft) -> Parked {
        let draft = self.take_back(draft);
        Parked { draft, revision: self.revision }
    }

    fn take_back(&mut self, mut draft: Draft) -> Draft {
        let marked = self.drafting.take().unwrap_or_default();
        if draft.pickers.is_empty() {
            return draft;
        }
        draft.pickers = self.put_back(std::mem::take(&mut draft.pickers));
        self.modified = draft.modified.iter().chain(&marked).copied().collect();
        self.project_modified = draft.project_modified;
        self.drc_rules_modified = draft.drc_rules_modified;
        self.pending_fill = None;
        self.revision = draft.revision;
        draft
    }

    pub fn inspect_parked<R>(&mut self, parked: &mut Parked, look: impl FnOnce(&Design, &Diff) -> R) -> Result<R, Stale> {
        if parked.revision != self.revision {
            return Err(Stale);
        }
        if parked.draft.pickers.is_empty() {
            return Ok(look(&self.design, &Diff::default()));
        }
        let pickers = self.put_back(std::mem::take(&mut parked.draft.pickers));
        let diff = self.diff(&pickers);
        let seen = look(&self.design, &diff);
        parked.draft.pickers = self.put_back(pickers);
        Ok(seen)
    }

    pub fn commit_parked(&mut self, parked: Parked, label: &str, author: Author) -> Result<Applied, Stale> {
        if parked.revision != self.revision {
            return Err(Stale);
        }
        let mut draft = parked.draft;
        if !draft.pickers.is_empty() {
            draft.pickers = self.put_back(std::mem::take(&mut draft.pickers));
            self.record(&draft.pickers);
        }
        Ok(self.commit_draft(draft, label, author))
    }
}

fn same(held: &Held, now: &Item) -> bool {
    match (held, now) {
        (Held::Item(before), now) => before == now,
        (Held::Footprint(before), Item::Board(crate::core::pcb_item::BoardItem::Footprint(now))) => **before == *now,
        (Held::Footprint(_), _) => false,
    }
}
