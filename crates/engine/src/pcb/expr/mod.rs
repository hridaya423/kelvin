// Port of KiCad 10.0.8 pcbnew/pcbexpr_evaluator.h and pcbnew/pcbexpr_evaluator.cpp (PCBEXPR_CONTEXT, the board
// side of rule expressions) and pcbnew/drc/drc_rule_condition.cpp (EvaluateFor).

pub mod functions;
pub mod item;
pub mod memo;
pub mod resolver;
#[cfg(test)]
mod tests;

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::libeval::drc_rule::{DrcRuleCondition, ExprHost};
use crate::libeval::units::wild_compare_string;
use crate::geom::rtree::RTree;
use crate::geom::shape_poly_set::ShapePolySet;
use crate::kiid::Kiid;
use crate::libeval::vm::{Context, EnvFamily, Resolver};

use super::board::Board;
use super::component_class::ComponentClass;
use super::connectivity::from_to_cache::FromToCache;
use super::connectivity::ConnectivityData;
use super::design_settings::BoardDesignSettings;
use super::drc::geometry::Courtyard;
use super::drc::item_props::NetTieCache;
use super::drc::provider::cn_item;
use super::item::{PCB_TRACE_T, PCB_ZONE_T};
use super::layer::{Lset, PcbLayerId, F_CU, PCB_LAYER_ID_COUNT};
use super::net_settings::NetSettings;
use super::netclass::NetClass;
use super::pad_geom::PadShapes;
use super::zone::TeardropType;

use item::ItemId;

/// `ENUM_MAP<PCB_LAYER_ID>` as `LoadBoard` fills it: the canonical name and the board name of every layer.
pub struct LayerChoices(Vec<(String, PcbLayerId)>);

impl LayerChoices {
    pub fn new(board: &Board) -> LayerChoices {
        let mut choices = Vec::new();
        for id in 0..PCB_LAYER_ID_COUNT {
            let layer = PcbLayerId(id);
            choices.push((layer.name(), layer));
            choices.push((board.layer_name(layer), layer));
        }
        LayerChoices(choices)
    }

    /// The layers whose name matches the wildcard `pattern`, as `m_LayerExpressionCache` holds them.
    pub fn matching(&self, pattern: &str) -> Lset {
        let mut mask = Lset::EMPTY;
        for (name, layer) in &self.0 {
            if wild_compare_string(pattern, name, true) {
                mask.set(*layer);
            }
        }
        mask
    }

    /// Whether any layer name matches `pattern`.
    pub fn any_match(&self, pattern: &str) -> bool {
        self.0.iter().any(|(name, _)| wild_compare_string(pattern, name, true))
    }

    /// `BOARD::GetLayerID`.
    pub fn layer_id(&self, name: &str) -> Option<PcbLayerId> {
        self.0.iter().find(|(n, _)| n == name).map(|(_, layer)| *layer)
    }
}

/// What rule expressions and checks read besides the board items: the state that `LoadBoard`,
/// `BOARD::BuildConnectivity` and `DRC_ENGINE::InitEngine` leave on the board, and the geometry caches of its items.
pub struct ExprBoard<'a> {
    pub board: &'a Board,
    pub design: &'a BoardDesignSettings,
    pub net_settings: &'a NetSettings,
    pub connectivity: &'a ConnectivityData,
    /// `NETINFO_ITEM::GetNetClass`, by net code.
    pub net_classes: Vec<Arc<NetClass>>,
    /// `FOOTPRINT::GetComponentClass`, by footprint index.
    pub component_classes: Vec<Arc<ComponentClass>>,
    pub layer_choices: Arc<LayerChoices>,
    /// `FOOTPRINT::GetCourtyard`, by footprint index.
    pub courtyards: Vec<Courtyard>,
    pub(crate) pad_shapes: Vec<Vec<OnceCell<PadShapes>>>,
    pub(crate) zone_outlines: RefCell<HashMap<ItemId, Arc<ShapePolySet>>>,
    pub(crate) deflated_outlines: RefCell<HashMap<ItemId, Arc<ShapePolySet>>>,
    pub(crate) zone_fills: RefCell<HashMap<(ItemId, PcbLayerId), Arc<ShapePolySet>>>,
    pub(crate) net_ties: Vec<OnceCell<NetTieCache>>,
    pub(crate) memo: RefCell<memo::FunctionMemo>,
    pub(crate) courtyard_index: OnceCell<RTree<u32, i32>>,
    items_by_uuid: OnceCell<HashMap<Kiid, ItemId>>,
    /// `CONNECTIVITY_DATA::GetFromToCache`; `None` until a check rebuilds it, as KiCad's cache has no board before.
    from_to: RefCell<Option<FromToCache>>,
    /// The first index in `board.tracks` of the items that carry `ROUTER_TRANSIENT`: the router's rule dummies.
    transient_tracks_from: usize,
}

pub struct ExprState {
    net_classes: Vec<Arc<NetClass>>,
    component_classes: Vec<Arc<ComponentClass>>,
    layer_choices: Arc<LayerChoices>,
    courtyards: Vec<Courtyard>,
    pad_shapes: Vec<Vec<OnceCell<PadShapes>>>,
    zone_outlines: RefCell<HashMap<ItemId, Arc<ShapePolySet>>>,
    deflated_outlines: RefCell<HashMap<ItemId, Arc<ShapePolySet>>>,
    zone_fills: RefCell<HashMap<(ItemId, PcbLayerId), Arc<ShapePolySet>>>,
    net_ties: Vec<OnceCell<NetTieCache>>,
    memo: RefCell<memo::FunctionMemo>,
    courtyard_index: OnceCell<RTree<u32, i32>>,
    items_by_uuid: OnceCell<HashMap<Kiid, ItemId>>,
    transient_tracks_from: usize,
    from_to: RefCell<Option<FromToCache>>,
}

impl<'a> ExprBoard<'a> {
    pub fn new(
        board: &'a Board,
        design: &'a BoardDesignSettings,
        net_settings: &'a NetSettings,
        connectivity: &'a ConnectivityData,
    ) -> ExprBoard<'a> {
        let net_classes = net_settings.synchronize(&board.nets).into_iter().map(Arc::new).collect();
        ExprBoard {
            board,
            design,
            net_settings,
            connectivity,
            net_classes,
            component_classes: board
                .footprints
                .iter()
                .map(|fp| Arc::new(ComponentClass::of(fp.component_classes.iter().map(String::as_str))))
                .collect(),
            layer_choices: Arc::new(LayerChoices::new(board)),
            courtyards: board.footprints.iter().map(|fp| Courtyard::build(fp, design.max_error)).collect(),
            pad_shapes: board.footprints.iter().map(|fp| fp.pads.iter().map(|_| OnceCell::new()).collect()).collect(),
            zone_outlines: RefCell::default(),
            deflated_outlines: RefCell::default(),
            zone_fills: RefCell::default(),
            net_ties: board.footprints.iter().map(|_| OnceCell::new()).collect(),
            memo: RefCell::default(),
            courtyard_index: OnceCell::new(),
            items_by_uuid: OnceCell::new(),
            transient_tracks_from: usize::MAX,
            from_to: RefCell::default(),
        }
    }

    /// Marks the tracks from `index` on as `ROUTER_TRANSIENT`: the rule functions do not cache their results.
    pub fn set_transient_tracks_from(&mut self, index: usize) {
        self.transient_tracks_from = index;
    }

    /// `GetFlags() & ROUTER_TRANSIENT`.
    pub fn is_transient(&self, item: ItemId) -> bool {
        matches!(item, ItemId::Track(index) if index as usize >= self.transient_tracks_from)
    }

    /// The owned part of the board state, without its borrows, so that a caller can change items in place (the
    /// router's dummy items) or append items (teardrop zones) and put the same caches back over the board with
    /// `with_state`. The board must hold the items it held then, at the same indices.
    pub fn into_state(self) -> ExprState {
        ExprState {
            net_classes: self.net_classes,
            component_classes: self.component_classes,
            layer_choices: self.layer_choices,
            courtyards: self.courtyards,
            pad_shapes: self.pad_shapes,
            zone_outlines: self.zone_outlines,
            deflated_outlines: self.deflated_outlines,
            zone_fills: self.zone_fills,
            net_ties: self.net_ties,
            memo: self.memo,
            courtyard_index: self.courtyard_index,
            items_by_uuid: self.items_by_uuid,
            transient_tracks_from: self.transient_tracks_from,
            from_to: self.from_to,
        }
    }

    pub fn with_state(
        board: &'a Board,
        design: &'a BoardDesignSettings,
        net_settings: &'a NetSettings,
        connectivity: &'a ConnectivityData,
        state: ExprState,
    ) -> ExprBoard<'a> {
        ExprBoard {
            board,
            design,
            net_settings,
            connectivity,
            net_classes: state.net_classes,
            component_classes: state.component_classes,
            layer_choices: state.layer_choices,
            courtyards: state.courtyards,
            pad_shapes: state.pad_shapes,
            zone_outlines: state.zone_outlines,
            deflated_outlines: state.deflated_outlines,
            zone_fills: state.zone_fills,
            net_ties: state.net_ties,
            memo: state.memo,
            courtyard_index: state.courtyard_index,
            items_by_uuid: state.items_by_uuid,
            transient_tracks_from: state.transient_tracks_from,
            from_to: state.from_to,
        }
    }

    /// `FROM_TO_CACHE::Rebuild`.
    pub fn rebuild_from_to_cache(&self) {
        let mut cache = FromToCache::default();
        cache.rebuild(self.board);
        *self.from_to.borrow_mut() = Some(cache);
    }

    /// `FROM_TO_CACHE::IsOnFromToPath`, the `fromTo()` of rule expressions.
    pub fn is_on_from_to_path(&self, item: ItemId, from: &str, to: &str) -> bool {
        let Some(item) = cn_item(item) else { return false };
        match self.from_to.borrow_mut().as_mut() {
            Some(cache) => cache.is_on_from_to_path(self.board, self.connectivity, item, from, to),
            None => false,
        }
    }

    /// `BOARD::GetItemByIdCache` lookup: the first item with `uuid` in board order.
    pub fn item_by_uuid(&self, uuid: &Kiid) -> Option<ItemId> {
        let map = self.items_by_uuid.get_or_init(|| {
            let mut map = HashMap::new();
            for item in item::all_items(self.board) {
                map.entry(item.uuid(self.board)).or_insert(item);
            }
            map
        });
        map.get(uuid).copied()
    }

    /// `BOARD_CONNECTED_ITEM::GetEffectiveNetClass`: the class of the item's net, the default class for an item
    /// without one.
    pub fn effective_net_class(&self, item: ItemId) -> Arc<NetClass> {
        match item.net(self.board) {
            Some(code) if code >= 0 && (code as usize) < self.net_classes.len() => self.net_classes[code as usize].clone(),
            _ => Arc::new(self.net_settings.default_net_class.clone()),
        }
    }

    /// Replaces the static classes with the combined classes of `component_class::combined_component_classes`.
    pub fn set_component_classes(&mut self, classes: Vec<ComponentClass>) {
        self.component_classes = classes.into_iter().map(Arc::new).collect();
    }

    pub fn component_class(&self, footprint: usize) -> Arc<ComponentClass> {
        self.component_classes[footprint].clone()
    }

    /// `BOARD_DESIGN_SETTINGS::GetDRCEpsilon`: `ADVANCED_CFG::m_DRCEpsilon` of 0.0005 mm.
    pub fn drc_epsilon(&self) -> i32 {
        500
    }
}

pub struct PcbExpr;

impl EnvFamily for PcbExpr {
    type Env<'a> = PcbExprEnv<'a>;
}

/// `PCBEXPR_CONTEXT`.
pub struct PcbExprEnv<'a> {
    pub board: Option<&'a ExprBoard<'a>>,
    pub items: [Option<ItemId>; 2],
    pub layer: PcbLayerId,
    pub constraint: i32,
    pub type_overrides: [Option<(ItemId, i32)>; 2],
    /// The item that carries the `HOLE_PROXY` flag.
    pub hole_proxy: Option<ItemId>,
}

impl<'a> PcbExprEnv<'a> {
    pub fn new(board: Option<&'a ExprBoard<'a>>, constraint: i32, layer: PcbLayerId) -> PcbExprEnv<'a> {
        PcbExprEnv { board, items: [None, None], layer, constraint, type_overrides: [None, None], hole_proxy: None }
    }

    pub fn item(&self, index: usize) -> Option<ItemId> {
        self.items[index]
    }

    /// `PCBEXPR_CONTEXT::GetEffectiveType`.
    pub fn effective_type(&self, item: ItemId, board: &Board) -> i32 {
        self.type_overrides
            .iter()
            .flatten()
            .find(|(overridden, _)| *overridden == item)
            .map_or_else(|| item.kicad_type(board), |(_, ty)| *ty)
    }
}

pub type PcbContext<'a> = Context<'a, PcbExpr>;

/// Compiles conditions with `PCBEXPR_UCODE` and a preflight context without a board.
pub struct PcbExprHost;

impl ExprHost<PcbExpr> for PcbExprHost {
    fn resolver(&self) -> Box<dyn Resolver<PcbExpr>> {
        Box::new(resolver::PcbUcode::default())
    }

    fn preflight_env(&self) -> PcbExprEnv<'_> {
        PcbExprEnv::new(None, 0, F_CU)
    }
}

fn is_teardrop_area(board: &Board, item: ItemId) -> bool {
    match item.view(board) {
        crate::properties::ItemRef::Zone(zone) => zone.teardrop_type != TeardropType::None,
        _ => false,
    }
}

/// `DRC_RULE_CONDITION::EvaluateFor`: conditions are commutative, so a false result for (a, b) runs again for
/// (b, a).
pub fn evaluate_for(
    condition: &DrcRuleCondition<PcbExpr>,
    board: &ExprBoard,
    a: Option<ItemId>,
    b: Option<ItemId>,
    constraint: i32,
    layer: PcbLayerId,
    hole_proxy: Option<ItemId>,
) -> bool {
    evaluate_condition(condition, board, a, b, constraint, layer, hole_proxy, None)
}

/// `DRC_RULE_CONDITION::EvaluateFor` with a reporter: the errors of the expression go to `report`.
pub fn evaluate_for_report(
    condition: &DrcRuleCondition<PcbExpr>,
    board: &ExprBoard,
    a: Option<ItemId>,
    b: Option<ItemId>,
    constraint: i32,
    layer: PcbLayerId,
    hole_proxy: Option<ItemId>,
    report: &mut Vec<String>,
) -> bool {
    if condition.expression().is_empty() {
        return true;
    }
    if condition.ucode().is_none() {
        report.push("ERROR in expression.".to_string());
        return false;
    }
    let errors = Arc::new(Mutex::new(Vec::new()));
    let matched = evaluate_condition(condition, board, a, b, constraint, layer, hole_proxy, Some(errors.clone()));
    report.append(&mut errors.lock().expect("the lock is not poisoned"));
    matched
}

fn evaluate_condition(
    condition: &DrcRuleCondition<PcbExpr>,
    board: &ExprBoard,
    a: Option<ItemId>,
    b: Option<ItemId>,
    constraint: i32,
    layer: PcbLayerId,
    hole_proxy: Option<ItemId>,
    errors: Option<Arc<Mutex<Vec<String>>>>,
) -> bool {
    if condition.expression().is_empty() {
        return true;
    }
    let Some(ucode) = condition.ucode() else { return false };
    let mut env = PcbExprEnv::new(Some(board), constraint, layer);
    for (slot, item) in [a, b].into_iter().enumerate() {
        if let Some(item) = item.filter(|&item| item.kicad_type(board.board) == PCB_ZONE_T && is_teardrop_area(board.board, item)) {
            env.type_overrides[slot] = Some((item, PCB_TRACE_T));
        }
    }
    env.items = [a, b];
    env.hole_proxy = hole_proxy;
    let mut ctx = Context::new(env);
    if let Some(errors) = errors {
        ctx.set_error_callback(Box::new(move |message, _| errors.lock().expect("the lock is not poisoned").push(format!("ERROR: {message}"))));
    }
    if ucode.run(&mut ctx).as_double() != 0.0 {
        return true;
    }
    if b.is_some() {
        ctx.env.items = [b, a];
        ctx.reset();
        if ucode.run(&mut ctx).as_double() != 0.0 {
            return true;
        }
    }
    false
}
