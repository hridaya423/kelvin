// Port of KiCad 10.0.8 eeschema/files-io.cpp (SCH_EDIT_FRAME::importFile) for the sub-schematics of a gEDA import: the
// pages go to the project folder as .kicad_sch files, and every page gets its sheet path.

use std::collections::BTreeSet;
use std::path::Path;

use crate::sch::common::KiidPath;
use crate::sch::field::FieldId;
use crate::sch::hierarchy::Schematic;
use crate::sch::screen::SchItem;
use crate::sch::sheet::SheetInstance;

pub(super) fn relocate_pages(schematic: &mut Schematic, dir: &Path, project_name: &str) {
    let root_screen = schematic.top_levels[0].screen;
    let root_path = KiidPath(vec![schematic.top_levels[0].uuid]);
    let mut used = BTreeSet::from([format!("{project_name}.kicad_sch")]);
    let mut page = 1;
    visit(schematic, root_screen, root_path, dir, &mut used, &mut page);
    schematic.refresh_hierarchy();
}

fn visit(schematic: &mut Schematic, screen: usize, path: KiidPath, dir: &Path, used: &mut BTreeSet<String>, page: &mut usize) {
    let children = schematic.sheet_screens[screen].clone();
    let sheet_items: Vec<usize> = schematic.screens[screen]
        .screen
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| matches!(item, SchItem::Sheet(_)).then_some(index))
        .collect();
    for (&item_index, &child) in sheet_items.iter().zip(&children) {
        *page += 1;
        let SchItem::Sheet(sheet) = &mut schematic.screens[screen].screen.items[item_index] else { continue };
        let stem = Path::new(sheet.file_name()).file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        let mut name = format!("{stem}.kicad_sch");
        let mut count = 1;
        while !used.insert(name.clone()) {
            count += 1;
            name = format!("{stem}_{count}.kicad_sch");
        }
        if let Some(field) = sheet.fields.iter_mut().find(|field| field.id == FieldId::SheetFilename) {
            field.set_text(&name);
        }
        sheet.instances.push(SheetInstance { path: path.clone(), page_number: page.to_string(), project_name: String::new(), variants: Default::default() });
        let mut child_path = path.0.clone();
        child_path.push(sheet.uuid);
        let child_path = KiidPath(child_path);
        schematic.screens[child].file = dir.join(&name);
        for item in &mut schematic.screens[child].screen.items {
            if let SchItem::Symbol(symbol) = item {
                for instance in &mut symbol.instances {
                    instance.path = child_path.clone();
                }
            }
        }
        visit(schematic, child, child_path, dir, used, page);
    }
}
