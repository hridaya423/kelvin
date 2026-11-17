// Port of KiCad 10.0.8 pcbnew/board.cpp (the fields the board file holds), parseBOARD_unchecked and the board-level parsers of pcbnew/pcb_io/kicad_sexpr/pcb_io_kicad_sexpr_parser.cpp, and format( const BOARD* ) of pcb_io_kicad_sexpr.cpp.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::kiid::Kiid;

use super::embedded::{EmbeddedFile, EmbeddedFileType, EmbeddedFiles};
use super::footprint::Footprint;
use super::generator::Generator;
use super::group::{resolve_groups, Group};
use super::item::Drawing;
use super::layer::{LayerType, Lset, PcbLayerId, *};
use super::lexer::{Lexer, PcbError, Result, Tok};
use super::out::{iu, quote, Out};
use super::page::{PageInfo, TitleBlock};
use super::parser::Parser;
use super::plot::PlotParams;
use super::point::{cmp_points, Point};
use super::zone::{ptr_cmp_zones, Zone};
use super::setup::DesignSettings;
use super::sort::{ordered_set_by_less, stable_sort_by_less};
use super::track::{cmp_tracks, BoardTrack, DEFAULT_UVIA_DRILL, DEFAULT_VIA_DRILL};

pub const SEXPR_BOARD_FILE_VERSION: i32 = 20260206;
pub const MAJOR_MINOR_VERSION: &str = "10.0";
const BOARD_FILE_HOST_VERSION: i32 = 20200825;
const DEFAULT_VARIANT_NAME: &str = "< Default >";
const DEFAULT_COPPER_LAYER_COUNT: i32 = 2;
const DEFAULT_USER_DEFINED_LAYER_COUNT: i32 = 4;

#[derive(Debug, Clone)]
pub struct Board {
    pub file_format_version_at_load: i32,
    pub generator: String,
    pub legacy_teardrops: bool,
    pub page: PageInfo,
    pub title_block: TitleBlock,
    pub layers: Vec<LayerDescr>,
    pub enabled_layers: Lset,
    pub copper_layer_count: i32,
    pub design: DesignSettings,
    pub plot_params: PlotParams,
    pub properties: BTreeMap<String, String>,
    pub variants: Vec<BoardVariant>,
    pub nets: Vec<String>,
    pub footprints: Vec<Footprint>,
    pub drawings: Vec<Drawing>,
    pub tracks: Vec<BoardTrack>,
    pub embedded_fonts: bool,
    pub embedded_files: EmbeddedFiles,
    pub points: Vec<Point>,
    pub zones: Vec<Zone>,
    pub groups: Vec<Group>,
    pub generators: Vec<Generator>,
    pub net_classes: NetClassDrills,
}

/// The via drills of the net classes that a board file of KiCad 5 or older holds (`NET_SETTINGS`). The project file
/// is not read, so a board without such classes uses KiCad's default drills.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetClassDrills {
    pub default: ClassDrills,
    pub classes: BTreeMap<String, ClassDrills>,
    pub assignments: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClassDrills {
    pub via: Option<i32>,
    pub uvia: Option<i32>,
}

impl NetClassDrills {
    /// `PCB_VIA::GetDrillValue` for a via without its own drill: the net's class, then the default class.
    pub fn via_drill(&self, net_name: &str, micro: bool) -> i32 {
        let pick = |drills: &ClassDrills| if micro { drills.uvia } else { drills.via };
        let class = self.assignments.get(net_name).and_then(|name| self.classes.get(name));
        class
            .and_then(pick)
            .or_else(|| pick(&self.default))
            .unwrap_or(if micro { DEFAULT_UVIA_DRILL } else { DEFAULT_VIA_DRILL })
    }
}

impl Default for Board {
    fn default() -> Board {
        let layers = (0..PCB_LAYER_ID_COUNT)
            .map(|id| {
                let layer = PcbLayerId(id);
                let layer_type = if layer.is_copper() {
                    LayerType::Signal
                } else if id >= USER_1.0 && id & 1 == 1 {
                    LayerType::Aux
                } else {
                    LayerType::Undefined
                };
                LayerDescr { name: layer.name(), user_name: String::new(), layer_type, visible: true }
            })
            .collect();
        Board {
            file_format_version_at_load: SEXPR_BOARD_FILE_VERSION,
            generator: String::new(),
            legacy_teardrops: false,
            page: PageInfo::default(),
            title_block: TitleBlock::default(),
            layers,
            enabled_layers: Lset::all_cu_mask(DEFAULT_COPPER_LAYER_COUNT).or(Lset::of(
                &(0..USER_1.0 + 2 * DEFAULT_USER_DEFINED_LAYER_COUNT)
                    .map(PcbLayerId)
                    .filter(|layer| !layer.is_copper())
                    .collect::<Vec<_>>(),
            )),
            copper_layer_count: DEFAULT_COPPER_LAYER_COUNT,
            design: DesignSettings::default(),
            plot_params: PlotParams::default(),
            properties: BTreeMap::new(),
            variants: Vec::new(),
            nets: vec![String::new()],
            footprints: Vec::new(),
            drawings: Vec::new(),
            tracks: Vec::new(),
            embedded_fonts: false,
            embedded_files: EmbeddedFiles::new(),
            points: Vec::new(),
            zones: Vec::new(),
            groups: Vec::new(),
            generators: Vec::new(),
            net_classes: NetClassDrills::default(),
        }
    }
}

impl Board {
    pub fn is_layer_enabled(&self, layer: PcbLayerId) -> bool {
        self.enabled_layers.contains(layer)
    }

    /// `BOARD_DESIGN_SETTINGS::SetEnabledLayers`.
    pub fn set_enabled_layers(&mut self, mask: Lset) {
        let mut enabled = mask;
        for layer in [B_CU, F_CU, B_CRTYD, F_CRTYD, EDGE_CUTS, MARGIN] {
            enabled.set(layer);
        }
        self.enabled_layers = enabled;
        self.copper_layer_count = mask.copper_only().count() as i32;
    }

    pub fn layer_name(&self, layer: PcbLayerId) -> String {
        if self.is_layer_enabled(layer) {
            let descr = &self.layers[layer.0 as usize];
            if !descr.user_name.is_empty() {
                return descr.user_name.clone();
            }
        }
        layer.standard_name()
    }

    pub fn layer_type(&self, layer: PcbLayerId) -> LayerType {
        if self.is_layer_enabled(layer) {
            return self.layers[layer.0 as usize].layer_type;
        }
        if layer.0 >= USER_1.0 && !layer.is_copper() {
            LayerType::Aux
        } else if layer.is_copper() {
            LayerType::Signal
        } else {
            LayerType::Undefined
        }
    }

    pub fn net_name(&self, code: i32) -> &str {
        usize::try_from(code).ok().and_then(|c| self.nets.get(c)).map(String::as_str).unwrap_or("")
    }

    /// The uuid and layer set of each board-level item that a board group can hold, groups aside.
    fn child_items(&self) -> impl Iterator<Item = (Kiid, Lset)> + '_ {
        let (count, front, back) = (self.copper_layer_count, self.design.tent_vias_front, self.design.tent_vias_back);
        let footprints = self.footprints.iter().map(|f| (f.uuid, Lset::of(&[f.layer])));
        let drawings = self.drawings.iter().map(|d| (d.uuid(), d.layer_set()));
        let tracks = self.tracks.iter().map(move |t| (t.uuid(), t.layer_set(count, front, back)));
        let zones = self.zones.iter().map(|z| (z.uuid, z.layers));
        let points = self.points.iter().map(|p| (p.uuid, Lset::of(&[p.layer])));
        footprints.chain(drawings).chain(tracks).chain(zones).chain(points)
    }

    /// `BOARD::FixupEmbeddedData`: a footprint's file takes the data of the board's file of the same name.
    fn fixup_embedded_data(&mut self) {
        for footprint in &mut self.footprints {
            for (name, file) in &mut footprint.embedded_files {
                if let Some(source) = self.embedded_files.get(name) {
                    file.compressed_encoded_data = source.compressed_encoded_data.clone();
                    file.data_hash = source.data_hash.clone();
                }
            }
        }
    }

    /// `BOARD::AddVariant` and `SetVariantDescription`: names compare without case.
    fn add_variant(&mut self, name: String, description: String) {
        if name.is_empty() || name.to_lowercase() == DEFAULT_VARIANT_NAME.to_lowercase() {
            return;
        }
        match self.variants.iter_mut().find(|v| v.name.to_lowercase() == name.to_lowercase()) {
            Some(existing) => {
                if !description.is_empty() {
                    existing.description = description;
                }
            }
            None => self.variants.push(BoardVariant { name, description }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayerDescr {
    pub name: String,
    pub user_name: String,
    pub layer_type: LayerType,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoardVariant {
    pub name: String,
    pub description: String,
}

/// `createOldLayerMapping`: names that Italian, Polish and French builds of KiCad 3 wrote.
const V3_LAYER_NAMES: [(&str, &str); 36] = [
    ("Adesivo.Retro", "B.Adhes"),
    ("Adesivo.Fronte", "F.Adhes"),
    ("Pasta.Retro", "B.Paste"),
    ("Pasta.Fronte", "F.Paste"),
    ("Serigrafia.Retro", "B.SilkS"),
    ("Serigrafia.Fronte", "F.SilkS"),
    ("Maschera.Retro", "B.Mask"),
    ("Maschera.Fronte", "F.Mask"),
    ("Grafica", "Dwgs.User"),
    ("Commenti", "Cmts.User"),
    ("Eco1", "Eco1.User"),
    ("Eco2", "Eco2.User"),
    ("Contorno.scheda", "Edge.Cuts"),
    ("Kleju_Dolna", "B.Adhes"),
    ("Kleju_Gorna", "F.Adhes"),
    ("Pasty_Dolna", "B.Paste"),
    ("Pasty_Gorna", "F.Paste"),
    ("Opisowa_Dolna", "B.SilkS"),
    ("Opisowa_Gorna", "F.SilkS"),
    ("Maski_Dolna", "B.Mask"),
    ("Maski_Gorna", "F.Mask"),
    ("Rysunkowa", "Dwgs.User"),
    ("Komentarzy", "Cmts.User"),
    ("ECO1", "Eco1.User"),
    ("ECO2", "Eco2.User"),
    ("Krawedziowa", "Edge.Cuts"),
    ("Dessous.Adhes", "B.Adhes"),
    ("Dessus.Adhes", "F.Adhes"),
    ("Dessous.Pate", "B.Paste"),
    ("Dessus.Pate", "F.Paste"),
    ("Dessous.SilkS", "B.SilkS"),
    ("Dessus.SilkS", "F.SilkS"),
    ("Dessous.Masque", "B.Mask"),
    ("Dessus.Masque", "F.Mask"),
    ("Dessin.User", "Dwgs.User"),
    ("Contours.Ci", "Edge.Cuts"),
];

struct ParsedLayer {
    number: i32,
    descr: LayerDescr,
}

impl Parser<'_> {
    /// `PCB_IO_KICAD_SEXPR_PARSER::Parse` for a board, after `(kicad_pcb`. The file's sections fill `board`, which is
    /// `Board::default()` for a whole file.
    pub fn parse_board_file(&mut self, board: Board) -> Result<Board> {
        self.net_index = board.nets.iter().enumerate().map(|(code, name)| (name.clone(), code as i32)).collect();
        self.board = Some(board);
        let result = self.parse_board_unchecked();
        if self.too_recent {
            if let Err(error) = result {
                return Err(PcbError {
                    message: format!("this file was written by a newer KiCad (format {}): {}", self.required_version, error.message),
                    ..error
                });
            }
        }
        result
    }

    fn check_version(&self) -> Result<()> {
        if self.required_version > SEXPR_BOARD_FILE_VERSION {
            return Err(self.lx.error(format!("this file was written by a newer KiCad (format {})", self.required_version)));
        }
        Ok(())
    }

    fn parse_board_unchecked(&mut self) -> Result<Board> {
        self.parse_board_header()?;
        let mut properties = BTreeMap::new();
        let mut net_classes = BTreeSet::new();
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            let key = if self.is("page") && self.required_version <= 20200119 { "paper".to_string() } else { self.text() };
            if self.lx.cur_tok() != Tok::Symbol {
                return Err(self.lx.error(format!("Unknown token '{key}'")));
            }
            match key.as_str() {
                "host" => {
                    self.lx.need_symbol()?;
                    self.board_mut().generator = self.text();
                    if self.required_version < BOARD_FILE_HOST_VERSION {
                        self.lx.need_symbol()?;
                    }
                    self.need_right()?;
                }
                "generator" => {
                    self.lx.need_symbol()?;
                    self.board_mut().generator = self.text();
                    self.need_right()?;
                }
                "generator_version" => {
                    self.lx.need_symbol()?;
                    self.need_right()?;
                    self.check_version()?;
                }
                "general" => {
                    self.check_version()?;
                    self.parse_general_section()?;
                }
                "paper" => {
                    let page = self.parse_page_info()?;
                    self.board_mut().page = page;
                }
                "title_block" => {
                    let block = self.parse_title_block()?;
                    self.board_mut().title_block = block;
                }
                "layers" => self.parse_layers()?,
                "setup" => self.parse_setup()?,
                "property" => {
                    self.lx.need_symbol()?;
                    let name = self.text();
                    self.lx.need_symbol()?;
                    let value = self.text();
                    self.need_right()?;
                    properties.entry(name).or_insert(value);
                }
                "variants" => self.parse_variants()?,
                "net" => self.parse_netinfo_item()?,
                "net_class" => self.parse_net_class(&mut net_classes)?,
                "gr_arc" | "gr_curve" | "gr_line" | "gr_poly" | "gr_circle" | "gr_rect" => {
                    let shape = self.parse_pcb_shape(None)?;
                    self.board_mut().drawings.push(Drawing::Shape(shape));
                }
                "gr_text" => {
                    let text = self.parse_board_text()?;
                    self.board_mut().drawings.push(Drawing::Text(text));
                }
                "dimension" => {
                    let dimension = self.parse_dimension(None)?;
                    self.board_mut().drawings.push(Drawing::Dimension(dimension));
                }
                "target" => {
                    let target = self.parse_target()?;
                    self.board_mut().drawings.push(Drawing::Target(target));
                }
                "gr_text_box" => {
                    let textbox = self.parse_text_box(None)?;
                    self.board_mut().drawings.push(Drawing::TextBox(textbox));
                }
                "image" => {
                    let image = self.parse_reference_image()?;
                    self.board_mut().drawings.push(Drawing::ReferenceImage(image));
                }
                "table" => {
                    let table = self.parse_table(None)?;
                    self.board_mut().drawings.push(Drawing::Table(table));
                }
                "barcode" => {
                    let barcode = self.parse_barcode()?;
                    self.board_mut().drawings.push(Drawing::Barcode(barcode));
                }
                "module" | "footprint" => {
                    let footprint = self.parse_footprint_body(Vec::new())?;
                    self.board_mut().footprints.push(footprint);
                }
                "segment" | "arc" => {
                    if let Some(track) = self.parse_track(key == "arc")? {
                        self.board_mut().tracks.push(BoardTrack::Track(track));
                    }
                }
                "via" => {
                    let via = self.parse_via()?;
                    self.board_mut().tracks.push(BoardTrack::Via(via));
                }
                "embedded_fonts" => {
                    let embedded = self.parse_bool()?;
                    self.board_mut().embedded_fonts = embedded;
                    self.need_right()?;
                }
                "embedded_files" => {
                    let mut files = std::mem::take(&mut self.board_mut().embedded_files);
                    self.parse_embedded_files(&mut files)?;
                    self.board_mut().embedded_files = files;
                }
                "point" => {
                    let point = self.parse_point()?;
                    self.board_mut().points.push(point);
                }
                "zone" => {
                    let zone = self.parse_zone()?;
                    if zone.total_vertices() > 0 {
                        self.board_mut().zones.push(zone);
                    }
                }
                "group" => {
                    let group = self.parse_group()?;
                    self.board_mut().groups.push(group);
                }
                "generated" => {
                    if let Some(generator) = self.parse_generator()? {
                        self.board_mut().generators.push(generator);
                    }
                }
                _ => return Err(self.lx.error(format!("Unknown token '{key}'"))),
            }
        }
        self.board_mut().properties = properties;
        if !self.undefined_layers.is_empty() {
            let names: Vec<&str> = self.undefined_layers.iter().map(String::as_str).collect();
            return Err(self.lx.error(format!(
                "One or more items were found on undefined layers ({}). Open the board in the PCB Editor to resolve.",
                names.join(", ")
            )));
        }
        let mut board = self.board.take().expect("a board is being parsed");
        for zone in &mut board.zones {
            let layers = zone.layers.and(board.enabled_layers);
            if layers.any() {
                zone.layers = layers;
            }
        }
        let scope: HashSet<Kiid> = board.child_items().map(|(uuid, _)| uuid).collect();
        resolve_groups(&mut board.groups, &mut board.generators, &scope);
        let track_layers: HashMap<Kiid, PcbLayerId> = board.tracks.iter().map(|t| (t.uuid(), t.layer())).collect();
        for generator in &mut board.generators {
            if let Some(layer) = generator.members.iter().find_map(|member| track_layers.get(member)) {
                generator.layer = *layer;
            }
        }
        board.fixup_embedded_data();
        Ok(board)
    }

    /// `parseHeader`: the current token is `kicad_pcb`.
    fn parse_board_header(&mut self) -> Result<()> {
        self.need_left()?;
        self.next()?;
        if self.is("version") {
            self.required_version = self.parse_int("version")?;
            self.need_right()?;
        } else {
            self.required_version = 20201115;
        }
        self.too_recent = self.required_version > SEXPR_BOARD_FILE_VERSION;
        self.lx.set_knows_bar(self.required_version >= 20240706);
        let version = self.required_version;
        self.board_mut().file_format_version_at_load = version;
        Ok(())
    }

    fn parse_general_section(&mut self) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            if self.is("thickness") {
                let thickness = self.parse_board_units("thickness")?;
                self.board_mut().design.board_thickness = thickness;
                self.need_right()?;
            } else if self.is("legacy_teardrops") {
                let legacy = self.parse_maybe_absent_bool(true)?;
                self.board_mut().legacy_teardrops = legacy;
            } else {
                loop {
                    let tok = self.next()?;
                    if tok == Tok::Right {
                        break;
                    }
                    if !Lexer::is_symbol(tok) && tok != Tok::Number {
                        return Err(self.lx.expecting("symbol or number"));
                    }
                }
            }
        }
        Ok(())
    }

    /// `parseLayer`: the current token is the `(` of one layer entry.
    fn parse_layer(&mut self) -> Result<ParsedLayer> {
        if self.lx.cur_tok() != Tok::Left {
            return Err(self.lx.expecting("("));
        }
        let number = self.parse_int("layer index")?;
        self.lx.need_symbol_or_number()?;
        let name = self.text();
        self.lx.need_symbol()?;
        let layer_type = LayerType::parse(self.lx.text());
        let (mut visible, mut user_name) = (true, String::new());
        let tok = self.next()?;
        if self.is("hide") {
            visible = false;
            self.need_right()?;
        } else if tok == Tok::String {
            user_name = self.text();
            self.need_right()?;
        } else if tok != Tok::Right {
            return Err(self.lx.expecting("hide, user defined name, or )"));
        }
        if self.required_version < 20200922 {
            user_name = name.clone();
        }
        Ok(ParsedLayer { number, descr: LayerDescr { name, user_name, layer_type, visible } })
    }

    fn parse_layers(&mut self) -> Result<()> {
        let mut copper = Vec::new();
        let mut pending = None;
        while self.next()? != Tok::Right {
            let layer = self.parse_layer()?;
            if layer.descr.layer_type == LayerType::Undefined {
                pending = Some(layer);
                break;
            }
            copper.push(layer);
        }
        let mut enabled = Lset::EMPTY;
        let count = copper.len();
        for (index, layer) in copper.iter_mut().enumerate() {
            layer.number = if index == 0 {
                F_CU.0
            } else if index == count - 1 {
                B_CU.0
            } else {
                PcbLayerId::name_to_layer(&layer.descr.name).map_or((index as i32 + 1) * 2, |l| l.0)
            };
        }
        for layer in copper {
            let id = PcbLayerId(layer.number);
            enabled.set(id);
            self.layer_indices.insert(layer.descr.name.clone(), id);
            self.layer_masks.insert(layer.descr.name.clone(), Lset::of(&[id]));
            self.board_mut().layers[id.0 as usize] = layer.descr;
        }
        let translations: HashMap<&str, &str> = V3_LAYER_NAMES.into_iter().collect();
        while let Some(mut layer) = pending.take() {
            let id = match self.layer_indices.get(&layer.descr.name) {
                Some(id) => *id,
                None => {
                    let standard = translations.get(layer.descr.name.as_str()).copied().unwrap_or("");
                    let Some(&id) = self.layer_indices.get(standard) else {
                        return Err(self.lx.error(format!("Layer '{}' is not in fixed layer hash.", layer.descr.name)));
                    };
                    self.layer_indices.insert(layer.descr.name.clone(), id);
                    self.layer_masks.insert(layer.descr.name.clone(), Lset::of(&[id]));
                    layer.descr.name = standard.to_string();
                    id
                }
            };
            enabled.set(id);
            self.board_mut().layers[id.0 as usize] = layer.descr;
            if self.next()? == Tok::Left {
                pending = Some(self.parse_layer()?);
            }
        }
        if count < 2 || count % 2 != 0 {
            return Err(self.lx.error(format!("{count} is not a valid layer count")));
        }
        self.board_mut().set_enabled_layers(enabled);
        Ok(())
    }

    fn parse_variants(&mut self) -> Result<()> {
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() == Tok::Left {
                self.next()?;
            }
            if !self.is("variant") {
                return Err(self.lx.expecting("variant"));
            }
            let (mut name, mut description) = (String::new(), String::new());
            while self.next()? != Tok::Right {
                if self.lx.cur_tok() == Tok::Left {
                    self.next()?;
                }
                let slot = if self.is("name") {
                    &mut name
                } else if self.is("description") {
                    &mut description
                } else {
                    return Err(self.lx.expecting("name or description"));
                };
                self.lx.need_symbol()?;
                *slot = self.lx.text().to_string();
                self.need_right()?;
            }
            self.board_mut().add_variant(name, description);
        }
        Ok(())
    }

    /// `parseNETINFO_ITEM`: a `(net N "name")` entry of a file older than 20240107.
    fn parse_netinfo_item(&mut self) -> Result<()> {
        let code = self.parse_int("net number")?;
        self.lx.need_symbol_or_number()?;
        let mut name = self.text();
        if self.required_version < 20210606 {
            name = super::overbar::convert_to_new_overbar_notation(&name);
        }
        self.need_right()?;
        if code > 0 {
            let new_code = self.find_or_add_net(&name);
            self.push_value_into_map(code, new_code);
        }
        Ok(())
    }

    /// `parseNETCLASS`: legacy net classes move to the project, so the board file keeps nothing of them.
    fn parse_net_class(&mut self, seen: &mut BTreeSet<String>) -> Result<()> {
        self.lx.need_symbol_or_number()?;
        let name = self.text();
        self.lx.need_symbol()?;
        let mut drills = ClassDrills::default();
        let mut assigned = Vec::new();
        while self.next()? != Tok::Right {
            if self.lx.cur_tok() != Tok::Left {
                return Err(self.lx.expecting("("));
            }
            self.next()?;
            let key = self.text();
            match key.as_str() {
                "clearance" | "trace_width" | "via_dia" | "via_drill" | "uvia_dia" | "uvia_drill" | "diff_pair_width"
                | "diff_pair_gap" => {
                    let value = self.parse_board_units(&key)?;
                    match key.as_str() {
                        "via_drill" => drills.via = Some(value),
                        "uvia_drill" => drills.uvia = Some(value),
                        _ => {}
                    }
                }
                "add_net" => {
                    self.lx.need_symbol_or_number()?;
                    let mut net = self.text();
                    if self.required_version < 20210606 {
                        net = super::overbar::convert_to_new_overbar_notation(&net);
                    }
                    assigned.push(net);
                }
                _ => {
                    return Err(self.lx.expecting(
                        "clearance, trace_width, via_dia, via_drill, uvia_dia, uvia_drill, diff_pair_width, diff_pair_gap or add_net",
                    ))
                }
            }
            self.need_right()?;
        }
        if name != "Default" && !seen.insert(name.clone()) {
            return Err(self.lx.error(format!("Duplicate NETCLASS name '{name}'")));
        }
        let settings = &mut self.board_mut().net_classes;
        for net in assigned {
            settings.assignments.insert(net, name.clone());
        }
        if name == "Default" {
            settings.default = drills;
        } else {
            settings.classes.insert(name, drills);
        }
        Ok(())
    }
}

/// `BOARD_ITEM::ptr_cmp` for single-layer items. Equal keys keep file order, where KiCad compares pointers.
fn ptr_cmp_footprints(a: &&Footprint, b: &&Footprint) -> bool {
    if a.layer != b.layer {
        return a.layer < b.layer;
    }
    a.uuid < b.uuid
}

/// `BOARD::cmp_drawings`.
fn cmp_drawings(a: &&Drawing, b: &&Drawing) -> bool {
    if a.kicad_type() != b.kicad_type() {
        return a.kicad_type() < b.kicad_type();
    }
    if a.layer() != b.layer() {
        return a.layer() < b.layer();
    }
    match (a, b) {
        (Drawing::Shape(sa), Drawing::Shape(sb)) => sa.base.compare(&sb.base) < 0,
        (Drawing::Text(ta), Drawing::Text(tb)) => ta.base.compare(&tb.base) < 0,
        (Drawing::TextBox(ta), Drawing::TextBox(tb)) => match ta.shape.compare(&tb.shape) {
            0 => ta.text.compare(&tb.text) < 0,
            shape_cmp => shape_cmp < 0,
        },
        (Drawing::Table(ta), Drawing::Table(tb)) => ta.compare(tb) < 0,
        (Drawing::Barcode(ba), Drawing::Barcode(bb)) => ba.compare(bb) < 0,
        _ => a.uuid() < b.uuid(),
    }
}

impl Out<'_> {
    /// `FormatBoardToFormatter` and `format( const BOARD* )`.
    pub fn format_board(&mut self, board: &Board) {
        let mut footprints: Vec<&Footprint> = board.footprints.iter().collect();
        stable_sort_by_less(&mut footprints, &ptr_cmp_footprints);
        let drawings = ordered_set_by_less(board.drawings.iter().collect(), cmp_drawings);
        let mut tracks: Vec<&BoardTrack> = board.tracks.iter().collect();
        stable_sort_by_less(&mut tracks, &cmp_tracks);
        let mut points: Vec<&Point> = board.points.iter().collect();
        stable_sort_by_less(&mut points, &cmp_points);
        self.format_board_header(board);
        for (name, value) in &board.properties {
            self.print(&format!("(property {} {})", quote(name), quote(value)));
        }
        self.format_variants(&board.variants);
        let cu_stack = board.enabled_layers.cu_stack();
        for footprint in &footprints {
            self.format_footprint(footprint, Some(&cu_stack));
        }
        for drawing in drawings {
            match drawing {
                Drawing::Shape(shape) => self.format_shape(shape, None),
                Drawing::Text(text) => self.format_text(text, None, false),
                Drawing::Dimension(dimension) => self.format_dimension(dimension),
                Drawing::Target(target) => self.format_target(target),
                Drawing::TextBox(textbox) => self.format_text_box(textbox, None),
                Drawing::ReferenceImage(image) => self.format_reference_image(image),
                Drawing::Table(table) => self.format_table(table, None),
                Drawing::Barcode(barcode) => self.format_barcode(barcode),
            }
        }
        for point in points {
            self.format_point(point);
        }
        for track in tracks {
            self.format_track(track, &cu_stack);
        }
        let mut zones: Vec<&Zone> = board.zones.iter().collect();
        stable_sort_by_less(&mut zones, &ptr_cmp_zones);
        for zone in zones {
            self.format_zone(zone);
        }
        let mut items: HashMap<Kiid, Lset> = board.child_items().collect();
        let generator_sets: Vec<(Kiid, Lset)> = board.generators.iter().map(|g| (g.uuid, g.layer_set(&items))).collect();
        items.extend(generator_sets);
        self.format_groups(&board.groups, &items);
        self.format_generators(&board.generators, &items);
        let mut files_to_write: BTreeMap<&str, &EmbeddedFile> = BTreeMap::new();
        let board_files = board.embedded_files.values().filter(|file| board.embedded_fonts || file.file_type != EmbeddedFileType::Font);
        for file in board_files.chain(footprints.iter().flat_map(|fp| fp.embedded_files.values())) {
            files_to_write.entry(&file.name).or_insert(file);
        }
        self.print(&format!("(embedded_fonts {})", super::out::yes_no(board.embedded_fonts)));
        if !files_to_write.is_empty() {
            self.format_embedded_files(files_to_write.into_values(), true);
        }
        self.print(")");
    }

    /// The start of `format_board` up to the board's properties: the sections that the reader needs before items.
    pub fn format_board_header(&mut self, board: &Board) {
        self.print(&format!(
            "(kicad_pcb (version {SEXPR_BOARD_FILE_VERSION}) (generator \"pcbnew\") (generator_version {})",
            quote(MAJOR_MINOR_VERSION)
        ));
        self.format_general(board);
        self.format_board_layers(board);
        self.format_setup(&board.design, &board.plot_params);
    }

    fn format_general(&mut self, board: &Board) {
        self.print("(general");
        self.print(&format!("(thickness {})", iu(board.design.board_thickness)));
        self.format_bool("legacy_teardrops", board.legacy_teardrops);
        self.print(")");
        self.format_page_info(&board.page);
        self.format_title_block(&board.title_block);
    }

    fn format_board_layers(&mut self, board: &Board) {
        self.print("(layers");
        let user_name = |layer: PcbLayerId| {
            let name = board.layer_name(layer);
            if name == layer.name() { String::new() } else { quote(&name) }
        };
        for layer in board.enabled_layers.cu_stack() {
            self.print(&format!("({} {} {} {})", layer.0, quote(&layer.name()), board.layer_type(layer).show(), user_name(layer)));
        }
        for layer in board.enabled_layers.tech_and_user_ui_order() {
            let layer_type = board.layer_type(layer);
            let print_type = layer.0 >= USER_1.0 && (layer.is_copper() || matches!(layer_type, LayerType::Front | LayerType::Back));
            let shown = if print_type { layer_type.show() } else { "user" };
            self.print(&format!("({} {} {shown} {})", layer.0, quote(&layer.name()), user_name(layer)));
        }
        self.print(")");
    }

    fn format_variants(&mut self, variants: &[BoardVariant]) {
        if variants.is_empty() {
            return;
        }
        self.print("(variants");
        for variant in variants {
            self.print(&format!("(variant (name {})", quote(&variant.name)));
            if !variant.description.is_empty() {
                self.print(&format!("(description {})", quote(&variant.description)));
            }
            self.print(")");
        }
        self.print(")");
    }
}
