use super::*;

impl Engine {
    pub fn apply_batch(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        crate::frame_guard::touch("edit", || describe(calls));
        self.apply(Transaction { label: describe(calls), author: Author::Human, calls: calls.to_vec() })
    }

    pub fn apply_without_undo(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        let depth = self.undo.len();
        let applied = self.apply_batch(calls)?;
        self.undo.truncate(depth);
        Ok(applied)
    }

    pub fn apply(&mut self, tx: Transaction) -> Result<Applied, BatchError> {
        self.apply_typed(tx, typed_items::Typed::default())
    }

    pub fn apply_appending(&mut self, calls: &[Call]) -> Result<Applied, BatchError> {
        self.apply_with(Transaction { label: describe(calls), author: Author::Human, calls: calls.to_vec() }, typed_items::Typed::default(), true)
    }

    pub fn apply_typed(&mut self, tx: Transaction, typed: typed_items::Typed) -> Result<Applied, BatchError> {
        self.apply_with(tx, typed, false)
    }

    pub fn dirty_zones(&self) -> &BTreeSet<Kiid> {
        &self.dirty_zones
    }

    pub(super) fn apply_with(&mut self, mut tx: Transaction, typed: typed_items::Typed, append_undo: bool) -> Result<Applied, BatchError> {
        if self.drafting.is_some() {
            let command = tx.calls.first().map_or(String::new(), |call| call.command.clone());
            return Err(BatchError { index: 0, command, error: CommandError::Refused(draft::BUSY.to_string()) });
        }
        let lend = self.lends_route_tool(&tx.calls);
        if !lend {
            self.end_route();
        }
        let fills_dirty = tx.calls.iter().any(|call| call.command == "zone.fill_dirty");
        if fills_dirty && !self.dirty_zones.is_empty() {
            let dirty: Vec<String> = self.dirty_zones.iter().map(Kiid::to_string).collect();
            for call in tx.calls.iter_mut().filter(|call| call.command == "zone.fill_dirty") {
                if call.args.get("zones").is_none() {
                    call.args = serde_json::json!({ "zones": dirty });
                }
            }
        }
        let (pickers, output, files) = self.run_with(&tx.calls, typed, lend)?;
        if fills_dirty {
            self.dirty_zones.clear();
        }
        let refuse = |error: String| {
            let command = tx.calls.last().map_or(String::new(), |call| call.command.clone());
            BatchError { index: tx.calls.len().saturating_sub(1), command, error: CommandError::Refused(error) }
        };
        let parts = files.iter().any(|op| matches!(op, crate::design_block::FileOp::Parts(_)));
        if parts && self.parts_library_has_unsaved_edits() {
            self.put_back(pickers);
            return Err(refuse(format!("the library {} has unsaved edits; save or revert it first", crate::parts::LIBRARY_NICKNAME)));
        }
        if let Err(error) = crate::design_block::apply(&files) {
            self.put_back(pickers);
            return Err(refuse(error.0));
        }
        if let Some(project_file) = self.created_project(&files) {
            self.adopt_created_project(&project_file).map_err(|error| refuse(error.to_string()))?;
        }
        let table_written = |op: &crate::design_block::FileOp| {
            matches!(op, crate::design_block::FileOp::Write { path, .. } | crate::design_block::FileOp::WriteText { path, .. } if path.file_name().is_some_and(|name| name == "sym-lib-table" || name == "fp-lib-table"))
        };
        if files.iter().any(table_written) {
            self.design.library_manager.reload_tables();
        }
        if parts {
            self.reread_parts_library();
        }
        if pickers.is_empty() {
            return Ok(Applied { revision: self.revision, description: tx.label, diff: Diff::default(), output });
        }
        let diff = self.diff(&pickers);
        self.record(&pickers, &diff);
        if !tx.calls.iter().all(|call| pcb_zone_damage::FILL_COMMANDS.contains(&call.command.as_str())) {
            pcb_zone_damage::mark_dirty(&self.design, &pickers, &mut self.dirty_zones);
        }
        match self.undo.last_mut() {
            Some(previous) if append_undo => {
                previous.pickers.extend(pickers);
                previous.named.join(Named::of(&tx.calls));
            }
            _ => self.undo.push(Entry { label: tx.label.clone(), author: tx.author, pickers, named: Named::of(&tx.calls) }),
        }
        self.redo.clear();
        Ok(Applied { revision: self.revision, description: tx.label, diff, output })
    }

    pub fn preview_batch(&mut self, calls: &[Call]) -> Result<Diff, BatchError> {
        self.preview_batch_with(calls, |_, _| ()).map(|(diff, ())| diff)
    }

    pub fn preview_batch_output(&mut self, calls: &[Call]) -> Result<(Diff, Vec<Value>), BatchError> {
        let (pickers, output, _) = self.run(calls, typed_items::Typed::default())?;
        let diff = self.diff(&pickers);
        self.put_back(pickers);
        Ok((diff, output))
    }

    pub fn preview_batch_with<R>(&mut self, calls: &[Call], look: impl FnOnce(&Design, &Diff) -> R) -> Result<(Diff, R), BatchError> {
        self.preview_batch_staged(calls, look).map(|(diff, seen, _)| (diff, seen))
    }

    pub fn undo(&mut self) -> Option<Applied> {
        if self.drafting.is_some() {
            return None;
        }
        self.end_route();
        let entry = self.undo.pop()?;
        let applied = self.restore(entry, "Undo", false);
        Some(applied)
    }

    pub fn redo(&mut self) -> Option<Applied> {
        if self.drafting.is_some() {
            return None;
        }
        self.end_route();
        let entry = self.redo.pop()?;
        let applied = self.restore(entry, "Redo", true);
        Some(applied)
    }

    pub fn project_modified(&self) -> bool {
        self.project_modified
    }

    pub fn drc_rules_modified(&self) -> bool {
        self.drc_rules_modified
    }

    pub fn settings_modified(&self) -> bool {
        self.project_modified || self.drc_rules_modified
    }

    pub fn query(&self, name: &str, args: &Value) -> Result<Value, CommandError> {
        crate::frame_guard::touch("query", || name.to_owned());
        let def = find_query(name).ok_or_else(|| CommandError::UnknownCommand(name.to_string()))?;
        (def.run)(self, &Args::parse(def.args, args)?)
    }

    pub(super) fn run(&mut self, calls: &[Call], typed: typed_items::Typed) -> Result<(Vec<Picker>, Vec<Value>, Vec<crate::design_block::FileOp>), BatchError> {
        self.run_with(calls, typed, false)
    }

    pub(super) fn lends_route_tool(&mut self, calls: &[Call]) -> bool {
        if calls.is_empty() || !calls.iter().all(|call| pcb_route::REUSING_COMMANDS.contains(&call.command.as_str())) {
            return false;
        }
        if self.design.board.is_some() {
            self.route.expire(self.design.pcb());
        } else {
            self.route.reclaim();
        }
        let inputs = self.router_inputs();
        let known = self.route.inputs.as_ref().is_some_and(|known| known.same_rules(&inputs));
        known && self.route.tool.as_mut().is_some_and(|tool| tool.idle())
    }

    pub(super) fn run_with(&mut self, calls: &[Call], typed: typed_items::Typed, lend: bool) -> Result<(Vec<Picker>, Vec<Value>, Vec<crate::design_block::FileOp>), BatchError> {
        let current_track_width = self.route_sizes().chosen_track_width();
        let reuses = calls.iter().all(|call| pcb_route::REUSING_COMMANDS.contains(&call.command.as_str())) && !calls.is_empty();
        if !lend {
            self.route.drop_tool();
        }
        let mut lent = if lend { self.route.tool.take() } else { None };
        let saved = lent.as_mut().map(|tool| (tool.size_choice(), tool.layer_pairs(), tool.settings()));
        let shape = (reuses && self.design.board.is_some()).then(|| route_steps::BoardShape::of(self.design.pcb()));
        let mut commit = Commit::new(&mut self.design, self.project.as_ref()).with_typed(typed).with_autoplace_hooks(self.autoplace_hooks.clone()).with_current_track_width(current_track_width).with_free_pads(self.free_pads).with_pending_fill(self.pending_fill.take()).with_pending_autoroute(self.pending_autoroute.take()).with_route_tool(lent.take());
        match catch_unwind(AssertUnwindSafe(|| run_calls(&mut commit, calls))) {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                commit.revert();
                self.route.generation += u64::from(saved.is_some());
                self.route.restore(saved);
                return Err(error);
            }
            Err(panic) => {
                commit.revert();
                self.route.restore(saved);
                resume_unwind(panic)
            }
        }
        let kept = commit.take_route_tool();
        let Finished { mut pickers, edited, outputs, files } = commit.finish();
        if saved.is_some() && kept.is_none() {
            self.route.generation += 1;
            self.route.restore(saved.clone());
        }
        if let (Some(mut tool), Some(shape)) = (kept, shape) {
            if shape == route_steps::BoardShape::of(self.design.pcb()) {
                let project = self.project.as_ref();
                let (sizes, pairs, settings) = saved.unwrap_or_else(|| {
                    let sizes = self.route.size_choice.clone().unwrap_or_else(|| pcb_route::default_sizes(project));
                    let pairs = self.route.layer_pairs.clone().unwrap_or_else(|| crate::project::layer_pairs::LayerPairSettings::from_project(project.map(|p| &p.file)));
                    (sizes, pairs, self.route.settings.take().unwrap_or_else(crate::router::router_tool::RouterTool::command_settings))
                });
                tool.reset_session(sizes, pairs, settings);
                self.route.inputs = Some(self.router_inputs());
                self.route.keep(tool, self.design.pcb());
            } else {
                self.route.retire(tool);
            }
        }
        let embedded_changed = pickers.iter().any(|picker| matches!(picker, Picker::BoardEmbeddedFiles { .. } | Picker::SchEmbeddedFiles { .. }));
        if let (Some(file), Some(project)) = (edited, self.project.as_mut()) {
            pickers.push(Picker::Project { other: std::mem::replace(&mut project.file, file) });
            read_project_settings(&mut self.design, &project.file);
            sch_project::reload_bus_aliases(&mut self.design, &project.file);
            embedded_sheets::sync_embedded_sheets(&self.design, project);
            reload_drawing_sheet(&mut self.design, project);
        } else if let (true, Some(project)) = (embedded_changed, self.project.as_mut()) {
            embedded_sheets::sync_embedded_sheets(&self.design, project);
            reload_drawing_sheet(&mut self.design, project);
        }
        Ok((pickers, outputs, files))
    }

    pub(super) fn put_back(&mut self, pickers: Vec<Picker>) -> Vec<Picker> {
        self.drop_route_tool();
        let pickers = put_data_in_previous_state(&mut self.design, self.project.as_mut().map(|p| &mut p.file), pickers);
        if let Some(project) = self.project.as_mut() {
            if pickers.iter().any(|picker| matches!(picker, Picker::Project { .. })) {
                read_project_settings(&mut self.design, &project.file);
                sch_project::reload_bus_aliases(&mut self.design, &project.file);
            }
            if pickers.iter().any(|picker| matches!(picker, Picker::Project { .. } | Picker::BoardEmbeddedFiles { .. } | Picker::SchEmbeddedFiles { .. })) {
                embedded_sheets::sync_embedded_sheets(&self.design, project);
                reload_drawing_sheet(&mut self.design, project);
            }
        }
        pickers
    }

    pub(super) fn restore(&mut self, entry: Entry, verb: &str, redo: bool) -> Applied {
        let pickers = self.put_back(entry.pickers);
        let diff = self.diff(&pickers);
        self.record(&pickers, &diff);
        let description = format!("{verb} {}", entry.label);
        let entry = Entry { label: entry.label, author: entry.author, pickers, named: entry.named };
        if redo { self.undo.push(entry) } else { self.redo.push(entry) }
        Applied { revision: self.revision, description, diff, output: Vec::new() }
    }

    pub(super) fn next_revision(&mut self) {
        self.newest_revision += 1;
        self.revision = self.newest_revision;
    }

    pub(super) fn record(&mut self, pickers: &[Picker], diff: &Diff) {
        let from = self.revision;
        self.next_revision();
        let board = self.design.board.is_some().then(|| self.design.name(DocId::Board));
        let project = self.project.as_ref().and_then(|p| p.path.file_name().and_then(|n| n.to_str()));
        let touch = lookup_carry::touch_of(diff, board.as_deref(), project);
        self.board_lineage.note(from, self.revision, touch);
        let loaded = |picker: &&Picker| {
            matches!(picker, Picker::New { doc: DocId::Footprint(index), .. } if self.design.library_footprints[*index].on_disk.is_some())
        };
        self.modified.extend(pickers.iter().filter(|picker| !loaded(picker)).filter_map(Picker::doc));
        self.drc_rules_modified |= pickers.iter().any(Picker::is_drc_rules);
        self.project_modified |= pickers.iter().any(Picker::changes_project);
    }

    pub(super) fn diff(&self, pickers: &[Picker]) -> Diff {
        let project = self.project.as_ref().map(|p| (p.path.file_name().and_then(|n| n.to_str()).unwrap_or_default(), &p.file));
        diff(&self.design, project, pickers)
    }
}

pub(super) fn run_calls(commit: &mut Commit, calls: &[Call]) -> Result<(), BatchError> {
    for (index, call) in calls.iter().enumerate() {
        let result = match typed_items::run(commit, &call.command, &call.args) {
            Some(result) => result,
            None => match find_command(&call.command) {
                Some(def) => {
                    let staged = commit.staged_files();
                    let ran = Args::parse(def.args, &call.args).and_then(|args| (def.run)(commit, &args));
                    debug_assert!(commit.staged_files() == staged || def.effects.contains(&Effect::StagesFiles), "{} stages files and does not declare Effect::StagesFiles", def.name);
                    ran
                }
                None => Err(CommandError::UnknownCommand(call.command.clone())),
            },
        };
        result.map_err(|error| BatchError { index, command: call.command.clone(), error })?;
    }
    sch_wire::push_hook(commit).and_then(|()| pcb_teardrops::push_hook(commit)).map_err(|error| {
        let index = calls.len().saturating_sub(1);
        BatchError { index, command: calls.last().map_or(String::new(), |call| call.command.clone()), error }
    })
}
