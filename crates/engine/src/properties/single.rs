// The context of one item of a document, owned, for the callers that hold an item and not a whole document walk.

use std::collections::HashSet;

use crate::kiid::Kiid;
use crate::pcb::board::Board;
use crate::pcb::layer::Lset;
use crate::pcb::legacy_settings::LegacySettings;
use crate::sch::common::KiidPath;
use crate::sch::lib_symbol::LibSymbol;

use super::item::{Cx, GeneratorView, NetStyle};
use super::symbol_view::{Owner, SymbolView};
use super::walk::{generator_view, locked_by_group, member_tracks};

#[derive(Debug, Default)]
pub struct Surroundings {
    nets: Vec<String>,
    legacy: Option<LegacySettings>,
    net_classes: Vec<String>,
    has_board: bool,
    legacy_teardrops: bool,
    copper_layer_count: i32,
    enabled_layers: Lset,
    in_locked_group: bool,
    locked: HashSet<Kiid>,
    generator: GeneratorView,
    parent: String,
    sheet_path: Option<KiidPath>,
    part: Option<LibSymbol>,
    view: Option<SymbolView>,
    net_style: Option<NetStyle>,
    component_class: Option<String>,
}

impl Surroundings {
    /// What `walk_board_with` gives the top-level item `id` of the board.
    pub fn of_board(board: &Board, net_classes: Vec<String>, id: Kiid) -> Surroundings {
        let mut locked = locked_by_group(&board.groups, &[]);
        for footprint in &board.footprints {
            locked.extend(locked_by_group(&footprint.groups, &board.groups));
        }
        let generator = board
            .generators
            .iter()
            .find(|generator| generator.uuid == id)
            .map(|generator| generator_view(generator, &member_tracks(board)))
            .unwrap_or_default();
        Surroundings {
            nets: board.nets.clone(),
            legacy: Some(board.legacy.clone()),
            net_classes,
            has_board: true,
            legacy_teardrops: board.legacy_teardrops,
            copper_layer_count: board.copper_layer_count,
            enabled_layers: board.enabled_layers,
            in_locked_group: locked.contains(&id),
            locked,
            generator,
            parent: Kiid::default().to_string(),
            ..Surroundings::default()
        }
    }

    /// What `walk_screen` gives an item of the screen at `sheet_path`; `part` is the cached library symbol of a symbol.
    pub fn of_screen(part: Option<&LibSymbol>, sheet_path: KiidPath) -> Surroundings {
        Surroundings { sheet_path: Some(sheet_path), part: part.cloned(), view: part.map(SymbolView::of), ..Surroundings::default() }
    }

    /// The net class values of the item, for a caller that has run the connection graph.
    pub fn with_net_style(mut self, style: Option<NetStyle>) -> Surroundings {
        self.net_style = style;
        self
    }

    /// The footprint's component class, for a caller that has the project's assignment rules.
    pub fn with_component_class(mut self, name: Option<String>) -> Surroundings {
        self.component_class = name;
        self
    }

    /// The cached library symbol of a symbol.
    pub fn part(&self) -> Option<&LibSymbol> {
        self.part.as_ref()
    }

    /// The items whose parent group is locked.
    pub fn locked(&self) -> &HashSet<Kiid> {
        &self.locked
    }

    pub fn cx(&self, owner: Owner) -> Cx<'_> {
        Cx {
            nets: &self.nets,
            legacy: self.legacy.as_ref(),
            has_board: self.has_board,
            legacy_teardrops: self.legacy_teardrops,
            parent: &self.parent,
            net_classes: &self.net_classes,
            copper_layer_count: self.copper_layer_count,
            enabled_layers: self.enabled_layers,
            in_locked_group: self.in_locked_group,
            generator: self.generator,
            symbol: self.view.as_ref(),
            part: self.part.as_ref(),
            sheet_path: self.sheet_path.as_ref(),
            owner,
            net_style: self.net_style,
            component_class: self.component_class.as_deref(),
            has_lib_part: self.part.is_some(),
            parent_multi_unit: self.part.as_ref().is_some_and(|part| part.unit_count > 1),
            parent_multi_body_style: self.part.as_ref().is_some_and(|part| part.is_multi_body_style()),
            ..Cx::default()
        }
    }
}
