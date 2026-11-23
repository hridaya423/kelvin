// Port of KiCad 10.0.8 qa/tools/pns/pns_log_file.cpp.

use std::collections::BTreeSet;
use std::fs;
use std::iter::Peekable;
use std::path::Path;

use kelvin_engine::geom::box2::Box2I;
use kelvin_engine::geom::seg::Seg;
use kelvin_engine::geom::shape_segment::ShapeSegment;
use kelvin_engine::geom::V2;
use kelvin_engine::kiid::Kiid;
use kelvin_engine::pcb::board::Board;
use kelvin_engine::pcb::item::Drawing;
use kelvin_engine::pcb::pad::PadAttrib;
use kelvin_engine::pcb::track::BoardTrack;
use kelvin_engine::project::project_file::ProjectFile;
use kelvin_engine::router::pns_item::{BoardItemKind, BoardItemRef, Item, ItemRef, NetHandle, SEGMENT_T, VIA_T};
use kelvin_engine::router::pns_kicad_iface::{net_code, net_handle};
use kelvin_engine::router::pns_layerset::PnsLayerRange;
use kelvin_engine::router::pns_logger::{EventEntry, Logger};
use kelvin_engine::router::pns_router::RouterMode;
use kelvin_engine::router::pns_routing_settings::{new_routing_settings, RoutingSettings};
use kelvin_engine::router::pns_segment::Segment;
use kelvin_engine::router::pns_via::{Via, ALL_LAYERS};
use kelvin_engine::settings::layer_ids::UNDEFINED_LAYER;

const SH_SEGMENT: i32 = 1;
const SH_CIRCLE: i32 = 3;

pub struct CommitState<'a> {
    pub removed_ids: BTreeSet<Kiid>,
    pub added_items: Vec<ItemRef<'a>>,
}

pub struct PnsLogFile {
    pub board: Board,
    pub project: ProjectFile,
    pub routing_settings: RoutingSettings,
    pub mode: RouterMode,
    event_lines: Vec<String>,
    parsed_items: Vec<Item>,
    removed_ids: BTreeSet<Kiid>,
    pub view_area: Option<Box2I>,
}

fn wx_atoi(token: Option<&str>) -> i32 {
    let s = token.unwrap_or("").trim_start();
    let (negative, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let value = digits.bytes().take_while(u8::is_ascii_digit).fold(0i64, |v, d| v * 10 + i64::from(d - b'0'));
    (if negative { -value } else { value }) as i32
}

fn router_mode(mode: i32) -> RouterMode {
    match mode {
        2 => RouterMode::RouteDiffPair,
        3 => RouterMode::TuneSingle,
        4 => RouterMode::TuneDiffPair,
        5 => RouterMode::TuneDiffPairSkew,
        _ => RouterMode::RouteSingle,
    }
}

fn all_connected_items(board: &Board) -> Vec<BoardItemRef> {
    let item = |uuid: Kiid, kind: BoardItemKind, net: i32| BoardItemRef {
        uuid,
        kind,
        layer: UNDEFINED_LAYER,
        net: Some(net_handle(net)),
        has_solder_mask: false,
        local_solder_mask_margin: None,
    };
    let drawing = |d: &Drawing| match d {
        Drawing::Shape(s) => Some(item(s.uuid, BoardItemKind::Other, s.net)),
        Drawing::TextBox(_) => Some(item(d.uuid(), BoardItemKind::Other, 0)),
        _ => None,
    };
    let mut items = Vec::new();

    for track in &board.tracks {
        items.push(match track {
            BoardTrack::Track(t) => item(t.uuid, BoardItemKind::Other, t.net),
            BoardTrack::Via(v) => item(v.uuid, BoardItemKind::Other, v.net),
        });
    }

    for footprint in &board.footprints {
        for pad in &footprint.pads {
            items.push(item(pad.uuid, BoardItemKind::Pad { npth: pad.attribute == PadAttrib::Npth }, pad.net));
        }
        for zone in &footprint.zones {
            items.push(item(zone.uuid, BoardItemKind::Zone { keepout: zone.is_rule_area }, zone.net));
        }
        items.extend(footprint.drawings.iter().filter_map(drawing));
    }

    for zone in &board.zones {
        items.push(item(zone.uuid, BoardItemKind::Zone { keepout: zone.is_rule_area }, zone.net));
    }

    items.extend(board.drawings.iter().filter_map(drawing));
    items
}

fn compare_pns_items(a: ItemRef<'_>, b: ItemRef<'_>) -> bool {
    if a.kind() != b.kind() || a.net() != b.net() || a.layers() != b.layers() {
        return false;
    }

    if a.kind() == VIA_T {
        let (va, vb) = (a.as_via().expect("a via"), b.as_via().expect("a via"));
        if va.diameter(ALL_LAYERS) != vb.diameter(ALL_LAYERS) || va.drill != vb.drill || va.pos != vb.pos {
            return false;
        }
    } else if a.kind() == SEGMENT_T {
        let (sa, sb) = (a.as_segment().expect("a segment"), b.as_segment().expect("a segment"));
        if sa.seg() != sb.seg() || sa.width() != sb.width() {
            return false;
        }
    }

    true
}

fn deduplicate<'a>(items: &[ItemRef<'a>]) -> Vec<ItemRef<'a>> {
    let mut rv: Vec<ItemRef<'a>> = Vec::new();

    for item in items {
        for i in 0..rv.len() {
            if compare_pns_items(rv[i], *item) {
                break;
            }

            rv.push(*item);
        }
    }

    rv
}

impl CommitState<'_> {
    pub fn compare(&self, other: &CommitState<'_>) -> Result<(), String> {
        let mut check_removed = other.removed_ids.clone();

        for uuid in &self.removed_ids {
            if !check_removed.remove(uuid) {
                return Err(format!("the router removed {uuid}, which the log does not remove"));
            }
        }

        let added_items = deduplicate(&self.added_items);
        let mut chk_added_items = deduplicate(&other.added_items);

        for item in &added_items {
            if let Some(i) = chk_added_items.iter().position(|chk| compare_pns_items(*item, *chk)) {
                chk_added_items.remove(i);
            }
        }

        match (chk_added_items.first(), check_removed.first()) {
            (None, None) => Ok(()),
            (_, Some(uuid)) => Err(format!("the log removes {uuid}, which the router does not remove")),
            (Some(_), None) => Err(format!("{} items that the log adds are missing", chk_added_items.len())),
        }
    }

    pub fn strict_compare(&self, expected: &CommitState<'_>) -> Result<(), String> {
        if let Some(uuid) = expected.removed_ids.difference(&self.removed_ids).next() {
            return Err(format!("the log removes {uuid}, which the router does not remove"));
        }
        if let Some(uuid) = self.removed_ids.difference(&expected.removed_ids).next() {
            return Err(format!("the router removes {uuid}, which the log does not remove"));
        }

        let mut unmatched = self.added_items.clone();
        let mut missing = Vec::new();
        for item in &expected.added_items {
            match unmatched.iter().position(|router_item| compare_pns_items(*router_item, *item)) {
                Some(i) => {
                    unmatched.remove(i);
                }
                None => missing.push(*item),
            }
        }

        let matched = expected.added_items.len() - missing.len();
        match (missing.first(), unmatched.first()) {
            (None, None) => Ok(()),
            (Some(item), _) => Err(format!(
                "{matched} of {} added items match; first logged item that the router does not add: {}",
                expected.added_items.len(),
                format_item(*item)
            )),
            (None, Some(item)) => Err(format!(
                "all {matched} logged added items match; first router item that the log does not add: {}",
                format_item(*item)
            )),
        }
    }
}

pub fn format_item(item: ItemRef<'_>) -> String {
    let head = format!("net {} layers {} {}", net_code(item.net()), item.layers().start(), item.layers().end());
    if let Some(seg) = item.as_segment() {
        let s = seg.seg();
        format!("segment {head} shape 1 {} {} {} {} {}", s.a.x, s.a.y, s.b.x, s.b.y, seg.width())
    } else if let Some(via) = item.as_via() {
        format!("via {head} drill {} shape 3 {} {} {}", via.drill, via.pos.x, via.pos.y, via.diameter(ALL_LAYERS) / 2)
    } else {
        format!("{} {head}", item.kind_str())
    }
}

impl PnsLogFile {
    fn find_net(&self, code: i32) -> NetHandle {
        if usize::try_from(code).is_ok_and(|c| c < self.board.nets.len()) { net_handle(code) } else { NetHandle::NULL }
    }

    fn net_of_token(&self, text: &str) -> NetHandle {
        match self.board.nets.iter().position(|name| name == text) {
            Some(code) => net_handle(code as i32),
            None => self.find_net(wx_atoi(Some(text))),
        }
    }

    fn parse_common_pns_props<'t>(&self, item: &mut Item, cmd: &str, tokens: &mut Peekable<impl Iterator<Item = &'t str>>) -> bool {
        match cmd {
            "net" => {
                let mut name = Vec::new();
                while let Some(token) = tokens.next_if(|t| *t != "layers") {
                    name.push(token);
                }
                item.base_mut().net = self.net_of_token(&name.join(" "));
                true
            }
            "layers" => {
                let start = wx_atoi(tokens.next());
                let end = wx_atoi(tokens.next());
                item.base_mut().layers = PnsLayerRange::new(start, end);
                true
            }
            _ => false,
        }
    }

    fn parse_item_from_string<'t>(&self, tokens: &mut Peekable<impl Iterator<Item = &'t str>>) -> Option<Item> {
        let mut item = match tokens.next() {
            Some("segment") => Item::Segment(Segment::default()),
            Some("via") => Item::Via(Via::default()),
            _ => return None,
        };

        while let Some(cmd) = tokens.next() {
            if self.parse_common_pns_props(&mut item, cmd, tokens) {
                continue;
            }

            match (&mut item, cmd) {
                (Item::Segment(seg), "shape") => {
                    if wx_atoi(tokens.next()) != SH_SEGMENT {
                        return None;
                    }
                    let a = V2::new(wx_atoi(tokens.next()), wx_atoi(tokens.next()));
                    let b = V2::new(wx_atoi(tokens.next()), wx_atoi(tokens.next()));
                    let width = wx_atoi(tokens.next());
                    seg.set_shape(ShapeSegment::from_seg(Seg::new(a, b), width));
                }
                (Item::Via(via), "shape") => {
                    if wx_atoi(tokens.next()) != SH_CIRCLE {
                        return None;
                    }
                    let center = V2::new(wx_atoi(tokens.next()), wx_atoi(tokens.next()));
                    let radius = wx_atoi(tokens.next());
                    via.set_pos(center);
                    via.set_diameter(ALL_LAYERS, 2 * radius);
                }
                (Item::Via(via), "drill") => via.set_drill(wx_atoi(tokens.next())),
                _ => {}
            }
        }

        Some(item)
    }

    pub fn load(path: &Path) -> Result<PnsLogFile, String> {
        let with_ext = |ext: &str| path.with_extension(ext);
        let read = |p: &Path| fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));

        let mut settings = new_routing_settings("");
        if let Err(e) = settings.settings.load_from_raw_file(&with_ext("settings")) {
            eprintln!("Failed to load routing settings. Using defaults. ({e})");
        }

        let project = ProjectFile::parse(&read(&with_ext("kicad_pro"))?).map_err(|e| format!("project: {e}"))?;
        let board = kelvin_engine::pcb::parse_board(&read(&with_ext("dump"))?).map_err(|e| format!("board snapshot: {e}"))?;

        let mut log = PnsLogFile {
            board,
            project,
            routing_settings: settings.settings.values,
            mode: RouterMode::RouteSingle,
            event_lines: Vec::new(),
            parsed_items: Vec::new(),
            removed_ids: BTreeSet::new(),
            view_area: fs::read_to_string(with_ext("view")).ok().and_then(|text| {
                let v: Vec<i32> = text.split_whitespace().filter_map(|t| t.parse().ok()).collect();
                match v.as_slice() {
                    [x0, y0, x1, y1] => Some(Box2I::from_size(V2::new(*x0, *y0), V2::new(x1 - x0, y1 - y0))),
                    _ => None,
                }
            }),
        };

        for line in read(&with_ext("log"))?.lines() {
            let mut tokens = line.split_whitespace().peekable();

            match tokens.next() {
                Some("mode") => log.mode = router_mode(wx_atoi(tokens.next())),
                Some("event") => log.event_lines.push(line.to_string()),
                Some("added") => {
                    if let Some(item) = log.parse_item_from_string(&mut tokens) {
                        log.parsed_items.push(item);
                    }
                }
                Some("removed") => {
                    log.removed_ids.insert(Kiid::parse(tokens.next().unwrap_or("")).unwrap_or_else(Kiid::random));
                }
                _ => {}
            }
        }

        Ok(log)
    }

    pub fn reinterpret_legacy_events(&mut self) -> bool {
        let mut changed = false;

        for line in &mut self.event_lines {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if let [cmd, x, y, ty, uuid, ..] = tokens.as_slice() {
                if uuid.len() == 36 && Kiid::parse(uuid).is_some() {
                    *line = format!("{cmd} {x} {y} {ty} 0 1 {uuid}");
                    changed = true;
                }
            }
        }

        changed
    }

    pub fn event_count(&self) -> usize {
        self.event_lines.len()
    }

    pub fn events(&self) -> impl Iterator<Item = EventEntry> + '_ {
        self.event_lines.iter().map(|line| Logger::parse_event(line))
    }

    pub fn items_by_id(&self, evt: &EventEntry) -> Vec<Option<BoardItemRef>> {
        let mut parents = vec![None; evt.uuids.len()];

        for item in all_connected_items(&self.board) {
            if let Some(i) = evt.uuids.iter().position(|uuid| *uuid == item.uuid) {
                parents[i] = Some(item);
            }
        }

        parents
    }

    pub fn expected_result(&self) -> CommitState<'_> {
        CommitState { removed_ids: self.removed_ids.clone(), added_items: self.parsed_items.iter().map(Item::as_ref).collect() }
    }
}
