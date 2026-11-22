// Port of KiCad 10.0.8 pcbnew/dialogs/dialog_migrate_3d_models.cpp (collectMissingModels, rankCandidatesFor, OnReplaceClick) as a query and a command.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use crate::kiid::Kiid;
use crate::pcb::model3d::migrate::{build_catalog, missing_models, rank_candidates};
use crate::pcb::model3d::resolver::FilenameResolver;
use crate::project::env_vars::Environment;

use super::args::{ArgDef, ArgKind, Args};
use super::commands::CommandDef;
use super::commit::Commit;
use super::design::{DocId, Item};
use super::pcb_item::BoardItem;
use super::queries::QueryDef;
use super::{CommandError, Engine};

pub(super) const MIGRATE_3D_MODELS: QueryDef = QueryDef {
    name: "board.migrate_3d_models",
    title: "Missing 3D models",
    description: "Lists the WRL and WRZ 3D model references of the footprints that no search path resolves, each once and sorted \
                  by name, and for each the STEP, STP, STPZ and IGES files of the search paths, of the project folder 3dshapes, \
                  of the extra search folders of the settings and of the folders in search_directories that may replace it: \
                  at most 15, best first (1000 for the same stem in a folder of the same name, 800 for the same stem, 500 \
                  minus 10 for each edit of the stem within a quarter of its length).",
    args: &[ArgDef::new("search_directories", ArgKind::Texts, "Folders to search in addition.")],
    run: migrate_candidates,
};

pub(super) const MIGRATE_3D_MODELS_APPLY: CommandDef = CommandDef {
    name: "board.migrate_3d_models_apply",
    title: "Migrate 3D models",
    description: "Replaces the 3D model references that a migration chose. replacements is a list of {from, to}, where from is the                   reference of the footprints and to the absolute path of the new model; automatic also replaces each other                   missing reference by its best candidate, as the dialog preselects it (a reference without a candidate stays).                   A new reference is stored in its shortest form with the alias of the search path that holds it. All footprints                   that hold a reference change in one step. The output has the count of the changed references.",
    args: &[
        ArgDef::new("replacements", ArgKind::Json, "A list of objects with from and to."),
        ArgDef::new("automatic", ArgKind::Bool, "Replace every missing reference that has a candidate.").default("false"),
        ArgDef::new("search_directories", ArgKind::Texts, "Folders to search in addition, for automatic."),
    ],
    kicad_actions: &["pcbnew.GlobalEdit.migrate3DModels"],
    run: migrate_apply,
};

fn resolver_of(engine: &Engine) -> (FilenameResolver, String) {
    let board_path = engine.design().file(DocId::Board).to_path_buf();
    let environment = engine.project.as_ref().map_or_else(Environment::from_process, |project| project.environment.clone());
    let project_path = board_path.parent().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
    (FilenameResolver::new(environment, board_path.parent()), project_path)
}

fn migrate_candidates(engine: &Engine, args: &Args) -> Result<Json, CommandError> {
    let (resolver, project_path) = resolver_of(engine);
    let missing = missing_models(engine.design().pcb(), &resolver, &project_path);
    let catalog = if missing.is_empty() { Vec::new() } else { build_catalog(&resolver, &project_path, args.texts("search_directories")) };
    let rows: Vec<Json> = missing
        .iter()
        .map(|filename| {
            let candidates: Vec<Json> = rank_candidates(&catalog, filename).into_iter().map(|candidate| json!({ "path": candidate.path, "display": candidate.display, "score": candidate.score })).collect();
            json!({ "filename": filename, "candidates": candidates })
        })
        .collect();
    Ok(json!({ "missing": rows }))
}

fn migrate_apply(commit: &mut Commit, args: &Args) -> Result<(), CommandError> {
    let board_path = commit.design().file(DocId::Board).to_path_buf();
    let environment = commit.project().map_or_else(Environment::from_process, |project| project.environment.clone());
    let resolver = FilenameResolver::new(environment, board_path.parent());
    let project_path = board_path.parent().map(|dir| dir.to_string_lossy().into_owned()).unwrap_or_default();
    let mut chosen: BTreeMap<String, String> = BTreeMap::new();
    if args.bool("automatic") {
        let missing = missing_models(commit.design().pcb(), &resolver, &project_path);
        let catalog = if missing.is_empty() { Vec::new() } else { build_catalog(&resolver, &project_path, args.texts("search_directories")) };
        for filename in missing {
            if let Some(best) = rank_candidates(&catalog, &filename).into_iter().next() {
                chosen.insert(filename, best.path);
            }
        }
    }
    if let Some(rows) = args.opt_json("replacements").filter(|value| !value.is_null()) {
        for row in rows.as_array().ok_or_else(|| CommandError::argument("replacements", "expected a list".to_string()))? {
            let (Some(from), Some(to)) = (row["from"].as_str(), row["to"].as_str()) else {
                return Err(CommandError::argument("replacements", "each replacement needs from and to".to_string()));
            };
            chosen.insert(from.to_owned(), to.to_owned());
        }
    }
    let replacements: BTreeMap<String, String> = chosen.into_iter().map(|(from, to)| (from, resolver.shorten_path(&to))).collect();
    let mut changes: Vec<(Kiid, Vec<(usize, String)>)> = Vec::new();
    for footprint in &commit.design().pcb().footprints {
        let renamed: Vec<(usize, String)> = footprint.models.iter().enumerate().filter_map(|(index, model)| replacements.get(&model.filename).map(|to| (index, to.clone()))).collect();
        if !renamed.is_empty() {
            changes.push((footprint.uuid, renamed));
        }
    }
    let count: usize = changes.iter().map(|(_, renamed)| renamed.len()).sum();
    for (id, renamed) in changes {
        commit.modify(DocId::Board, id, |slot| {
            let Item::Board(BoardItem::Footprint(footprint)) = slot else { return };
            for (index, link) in renamed {
                footprint.models[index].filename = link;
            }
        })?;
    }
    commit.output(json!({ "replaced": count }));
    Ok(())
}
