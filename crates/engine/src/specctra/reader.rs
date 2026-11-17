// Port of KiCad 10.0.8 pcbnew/specctra_import_export/specctra.cpp: SPECCTRA_DB::LoadPCB, LoadSESSION, and the do* readers from PCB to PLACEMENT, PADSTACK, SHAPE, IMAGE, PIN, LIBRARY.

use super::lexer::{is_symbol, Lexer};
use super::library::{Image, Library, Padstack, Pin, Shape};
use super::model::*;
use super::placement::{Component, Place, Placement};
use super::tokens::T;
use super::{ParseError, Pcb};

pub type PResult<V> = Result<V, ParseError>;

pub struct Reader<'a> {
    pub lex: Lexer<'a>,
    pub quote_char: String,
}

impl<'a> Reader<'a> {
    pub fn new(src: &'a str) -> Reader<'a> {
        Reader { lex: Lexer::new(src), quote_char: "\"".to_string() }
    }

    pub fn next(&mut self) -> PResult<T> {
        self.lex.next_tok()
    }

    pub fn text(&self) -> String {
        self.lex.cur_text().to_string()
    }

    pub fn double(&self) -> PResult<f64> {
        self.lex.parse_double()
    }

    pub fn need_number(&mut self) -> PResult<f64> {
        if self.next()? != T::NUMBER {
            return Err(self.lex.expecting_tok(T::NUMBER));
        }
        self.double()
    }

    pub fn need_right(&mut self) -> PResult<()> {
        self.lex.need_right()
    }

    pub fn need_symbol(&mut self) -> PResult<String> {
        self.lex.need_symbol()?;
        Ok(self.text())
    }

    pub fn need_symbol_or_number(&mut self) -> PResult<String> {
        self.lex.need_symbol_or_number()?;
        Ok(self.text())
    }

    pub fn expecting_left(&self, tok: T) -> PResult<()> {
        if tok != T::LEFT {
            return Err(self.lex.expecting_tok(T::LEFT));
        }
        Ok(())
    }

    pub fn unexpected_cur(&self) -> ParseError {
        self.lex.unexpected(self.lex.cur_text())
    }

    pub fn on_off(&mut self) -> PResult<bool> {
        let tok = self.next()?;
        if tok != T::on && tok != T::off {
            return Err(self.lex.expecting("on|off"));
        }
        Ok(tok == T::on)
    }

    pub fn load_pcb(&mut self) -> PResult<Pcb> {
        if self.next()? != T::LEFT {
            return Err(self.lex.expecting_tok(T::LEFT));
        }
        if self.next()? != T::pcb {
            return Err(self.lex.expecting_tok(T::pcb));
        }
        let mut pcb = Pcb::new();
        self.do_pcb(&mut pcb)?;
        Ok(pcb)
    }

    fn do_pcb(&mut self, growth: &mut Pcb) -> PResult<()> {
        growth.pcbname = self.need_symbol()?;

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                break;
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::parser if growth.parser.is_none() => {
                    let mut parser = Parser::new();
                    self.do_parser(&mut parser)?;
                    growth.parser = Some(parser);
                }
                T::unit if growth.unit.is_none() => {
                    let mut unit = UnitRes::new(tok);
                    self.do_unit(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::resolution if growth.resolution.is_none() => {
                    let mut resolution = UnitRes::new(tok);
                    self.do_resolution(&mut resolution)?;
                    growth.resolution = Some(resolution);
                }
                T::structure if growth.structure.is_none() => {
                    let mut structure = Structure::default();
                    self.do_structure(&mut structure)?;
                    growth.structure = Some(structure);
                }
                T::placement if growth.placement.is_none() => {
                    let mut placement = Placement::default();
                    self.do_placement(&mut placement)?;
                    growth.placement = Some(placement);
                }
                T::library if growth.library.is_none() => {
                    let mut library = Library::new(T::library);
                    self.do_library(&mut library)?;
                    growth.library = Some(library);
                }
                T::network if growth.network.is_none() => {
                    let mut network = super::network::Network::default();
                    self.do_network(&mut network)?;
                    growth.network = Some(network);
                }
                T::wiring if growth.wiring.is_none() => {
                    let mut wiring = super::network::Wiring::default();
                    self.do_wiring(&mut wiring)?;
                    growth.wiring = Some(wiring);
                }
                T::parser | T::unit | T::resolution | T::structure | T::placement | T::library | T::network | T::wiring => {
                    return Err(self.lex.unexpected_tok(tok));
                }
                _ => return Err(self.unexpected_cur()),
            }
        }

        if self.next()? != T::EOF {
            return Err(self.lex.expecting_tok(T::EOF));
        }
        Ok(())
    }

    pub fn do_parser(&mut self, growth: &mut Parser) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::STRING_QUOTE => {
                    if self.next()? != T::QUOTE_DEF {
                        return Err(self.lex.expecting_tok(T::QUOTE_DEF));
                    }
                    let quote = self.text();
                    self.lex.set_string_delimiter(quote.as_bytes()[0]);
                    growth.string_quote = quote.chars().next().expect("a quote definition is one character");
                    self.quote_char = quote;
                    self.need_right()?;
                }
                T::space_in_quoted_tokens => {
                    let on = self.on_off()?;
                    self.lex.set_space_in_quoted_tokens(on);
                    growth.space_in_quoted_tokens = on;
                    self.need_right()?;
                }
                T::host_cad => {
                    growth.host_cad = self.need_symbol()?;
                    self.need_right()?;
                }
                T::host_version => {
                    growth.host_version = self.need_symbol_or_number()?;
                    self.need_right()?;
                }
                T::constant => {
                    let const1 = self.need_symbol_or_number()?;
                    let const2 = self.need_symbol_or_number()?;
                    self.need_right()?;
                    growth.constants.push(const1);
                    growth.constants.push(const2);
                }
                T::write_resolution => loop {
                    let tok = self.next()?;
                    if tok == T::RIGHT {
                        break;
                    }
                    if tok != T::SYMBOL {
                        return Err(self.lex.expecting_tok(T::SYMBOL));
                    }
                    if self.next()? != T::NUMBER {
                        return Err(self.lex.expecting_tok(T::NUMBER));
                    }
                },
                T::routes_include => loop {
                    let tok = self.next()?;
                    match tok {
                        T::RIGHT => break,
                        T::testpoint => growth.routes_include_testpoint = true,
                        T::guide => growth.routes_include_guides = true,
                        T::image_conductor => growth.routes_include_image_conductor = true,
                        _ => return Err(self.lex.expecting("testpoint|guides|image_conductor")),
                    }
                },
                T::wires_include => {
                    if self.next()? != T::testpoint {
                        return Err(self.lex.expecting_tok(T::testpoint));
                    }
                    growth.routes_include_testpoint = true;
                    self.need_right()?;
                }
                T::case_sensitive => {
                    growth.case_sensitive = self.on_off()?;
                    self.need_right()?;
                }
                T::via_rotate_first => {
                    growth.via_rotate_first = self.on_off()?;
                    self.need_right()?;
                }
                T::generated_by_freeroute => {
                    growth.generated_by_freeroute = true;
                    self.need_right()?;
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    pub fn do_resolution(&mut self, growth: &mut UnitRes) -> PResult<()> {
        self.next()?;
        growth.units = match self.lex.cur_text().to_lowercase().as_str() {
            "inch" => T::inch,
            "mil" => T::mil,
            "cm" => T::cm,
            "mm" => T::mm,
            "um" => T::um,
            _ => return Err(self.lex.expecting("inch|mil|cm|mm|um")),
        };

        if self.next()? != T::NUMBER {
            return Err(self.lex.expecting_tok(T::NUMBER));
        }
        growth.value = self.lex.atoi();
        self.need_right()
    }

    pub fn do_unit(&mut self, growth: &mut UnitRes) -> PResult<()> {
        let tok = self.next()?;
        match tok {
            T::inch | T::mil | T::cm | T::mm | T::um => growth.units = tok,
            _ => return Err(self.lex.expecting("inch|mil|cm|mm|um")),
        }
        self.need_right()
    }

    fn do_specctra_layer_pair(&mut self, growth: &mut SpecctraLayerPair) -> PResult<()> {
        growth.layer_id0 = self.need_symbol()?;
        growth.layer_id1 = self.need_symbol()?;
        growth.layer_weight = self.need_number()?;
        self.need_right()
    }

    fn do_layer_noise_weight(&mut self, growth: &mut LayerNoiseWeight) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            if self.next()? != T::layer_pair {
                return Err(self.lex.expecting_tok(T::layer_pair));
            }
            let mut layer_pair = SpecctraLayerPair::default();
            self.do_specctra_layer_pair(&mut layer_pair)?;
            growth.layer_pairs.push(layer_pair);
        }
    }

    pub fn do_structure(&mut self, growth: &mut Structure) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let mut tok = self.next()?;

            match tok {
                T::unit => {
                    if growth.unit.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut unit = UnitRes::new(tok);
                    self.do_unit(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::resolution => {
                    if growth.unit.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut unit = UnitRes::new(tok);
                    self.do_resolution(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::layer_noise_weight => {
                    if growth.layer_noise_weight.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut layer_noise_weight = LayerNoiseWeight::default();
                    self.do_layer_noise_weight(&mut layer_noise_weight)?;
                    growth.layer_noise_weight = Some(layer_noise_weight);
                }
                T::place_boundary | T::boundary => {
                    if tok == T::boundary && growth.boundary.is_none() {
                        let mut boundary = Boundary::new(T::boundary);
                        self.do_boundary(&mut boundary)?;
                        growth.boundary = Some(boundary);
                    } else {
                        if tok == T::boundary && growth.place_boundary.is_some() {
                            return Err(self.lex.unexpected_tok(tok));
                        }
                        tok = T::place_boundary;
                        if growth.place_boundary.is_some() {
                            return Err(self.lex.unexpected_tok(tok));
                        }
                        let mut boundary = Boundary::new(T::place_boundary);
                        self.do_boundary(&mut boundary)?;
                        growth.place_boundary = Some(boundary);
                    }
                }
                T::plane => {
                    let mut plane = Keepout::new(T::plane);
                    self.do_keepout(&mut plane)?;
                    growth.planes.push(plane);
                }
                T::region => {
                    let mut region = Region::default();
                    self.do_region(&mut region)?;
                    growth.regions.push(region);
                }
                T::snap_angle => {
                    let mut prop = StringProp { kind: T::snap_angle, value: String::new() };
                    self.do_stringprop(&mut prop)?;
                    growth.kids.push(prop);
                }
                T::via => {
                    if growth.via.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut via = Via::default();
                    self.do_via(&mut via)?;
                    growth.via = Some(via);
                }
                T::control => {
                    if growth.control.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut control = Control::default();
                    self.do_control(&mut control)?;
                    growth.control = Some(control);
                }
                T::layer => {
                    let mut layer = Layer::default();
                    self.do_layer(&mut layer)?;
                    growth.layers.push(layer);
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::place_rule => {
                    if growth.place_rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::place_rule);
                    self.do_rule(&mut rules)?;
                    growth.place_rules = Some(rules);
                }
                T::keepout | T::place_keepout | T::via_keepout | T::wire_keepout | T::bend_keepout | T::elongate_keepout => {
                    let mut keepout = Keepout::new(tok);
                    self.do_keepout(&mut keepout)?;
                    growth.keepouts.push(keepout);
                }
                T::grid => {
                    let mut grid = Grid::default();
                    self.do_grid(&mut grid)?;
                    growth.grids.push(grid);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    pub fn do_structure_out(&mut self, growth: &mut StructureOut) -> PResult<()> {
        let mut tok = self.next()?;
        while tok != T::RIGHT {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::layer => {
                    let mut layer = Layer::default();
                    self.do_layer(&mut layer)?;
                    growth.layers.push(layer);
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                _ => return Err(self.unexpected_cur()),
            }

            tok = self.next()?;
        }
        Ok(())
    }

    /// Reads the shape element named by `tok` into `slot`, as the keepout, window, and wire readers do.
    /// Returns false when `tok` does not start a shape.
    fn do_shape_descriptor(&mut self, tok: T, slot: &mut Option<ShapeDescriptor>) -> PResult<bool> {
        let tok = match tok {
            T::polyline_path => T::path,
            T::rect | T::circle | T::path | T::polygon | T::qarc => tok,
            _ => return Ok(false),
        };
        if slot.is_some() {
            return Err(self.lex.unexpected_tok(tok));
        }
        *slot = Some(self.read_shape_descriptor(tok)?);
        Ok(true)
    }

    fn read_shape_descriptor(&mut self, tok: T) -> PResult<ShapeDescriptor> {
        Ok(match tok {
            T::rect => {
                let mut rectangle = Rectangle::default();
                self.do_rectangle(&mut rectangle)?;
                ShapeDescriptor::Rect(rectangle)
            }
            T::circle => {
                let mut circle = Circle::default();
                self.do_circle(&mut circle)?;
                ShapeDescriptor::Circle(circle)
            }
            T::qarc => {
                let mut qarc = Qarc::default();
                self.do_qarc(&mut qarc)?;
                ShapeDescriptor::Qarc(qarc)
            }
            _ => {
                let mut path = Path::new(tok);
                self.do_path(&mut path)?;
                ShapeDescriptor::Path(path)
            }
        })
    }

    pub fn do_keepout(&mut self, growth: &mut Keepout) -> PResult<()> {
        let mut tok = self.next()?;

        if is_symbol(tok) {
            growth.name = self.text();
            tok = self.next()?;
        }

        self.expecting_left(tok)?;

        while tok != T::RIGHT {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::sequence_number => {
                    if self.next()? != T::NUMBER {
                        return Err(self.lex.expecting_tok(T::NUMBER));
                    }
                    growth.sequence_number = self.lex.atoi();
                    self.need_right()?;
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::place_rule => {
                    if growth.place_rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::place_rule);
                    self.do_rule(&mut rules)?;
                    growth.place_rules = Some(rules);
                }
                T::window => {
                    let mut window = Window::default();
                    self.do_window(&mut window)?;
                    growth.windows.push(window);
                }
                _ => {
                    if !self.do_shape_descriptor(tok, &mut growth.shape)? {
                        return Err(self.unexpected_cur());
                    }
                }
            }

            tok = self.next()?;
        }
        Ok(())
    }

    pub fn do_connect(&mut self) -> PResult<()> {
        let mut tok = self.next()?;

        while tok != T::RIGHT {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::terminal => loop {
                    tok = self.next()?;
                    if tok == T::RIGHT || tok == T::EOF {
                        break;
                    }
                },
                _ => return Err(self.unexpected_cur()),
            }

            tok = self.next()?;
        }
        Ok(())
    }

    pub fn do_window(&mut self, growth: &mut Window) -> PResult<()> {
        let mut tok = self.next()?;

        while tok != T::RIGHT {
            self.expecting_left(tok)?;
            tok = self.next()?;

            if !self.do_shape_descriptor(tok, &mut growth.shape)? {
                return Err(self.unexpected_cur());
            }

            tok = self.next()?;
        }
        Ok(())
    }

    fn do_boundary(&mut self, growth: &mut Boundary) -> PResult<()> {
        let tok = self.next()?;
        self.expecting_left(tok)?;
        let mut tok = self.next()?;

        if tok == T::rect {
            if !growth.paths.is_empty() {
                return Err(self.lex.unexpected("rect when path already encountered"));
            }
            let mut rectangle = Rectangle::default();
            self.do_rectangle(&mut rectangle)?;
            growth.rectangle = Some(rectangle);
            self.need_right()?;
        } else if tok == T::path {
            if growth.rectangle.is_some() {
                return Err(self.lex.unexpected("path when rect already encountered"));
            }

            loop {
                if tok != T::path {
                    return Err(self.lex.expecting_tok(T::path));
                }

                let mut path = Path::new(T::path);
                self.do_path(&mut path)?;
                growth.paths.push(path);

                tok = self.next()?;
                if tok == T::RIGHT {
                    break;
                }
                self.expecting_left(tok)?;
                tok = self.next()?;
            }
        } else {
            return Err(self.lex.expecting("rect|path"));
        }
        Ok(())
    }

    pub fn do_path(&mut self, growth: &mut Path) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) && tok != T::NUMBER {
            return Err(self.lex.expecting("layer_id"));
        }

        growth.layer_id = self.text();

        if self.next()? != T::NUMBER {
            return Err(self.lex.expecting("aperture_width"));
        }
        growth.aperture_width = self.double()?;

        let mut tok = self.next()?;

        loop {
            if tok != T::NUMBER {
                return Err(self.lex.expecting_tok(T::NUMBER));
            }
            let x = self.double()?;
            let y = self.need_number()?;
            growth.points.push(Point { x, y });

            tok = self.next()?;
            if tok == T::RIGHT || tok == T::LEFT {
                break;
            }
        }

        if tok == T::LEFT {
            if self.next()? != T::aperture_type {
                return Err(self.lex.expecting_tok(T::aperture_type));
            }
            let tok = self.next()?;
            if tok != T::round && tok != T::square {
                return Err(self.lex.expecting("round|square"));
            }
            growth.aperture_type = tok;
            self.need_right()?;
        }
        Ok(())
    }

    pub fn do_rectangle(&mut self, growth: &mut Rectangle) -> PResult<()> {
        growth.layer_id = self.need_symbol()?;
        growth.point0.x = self.need_number()?;
        growth.point0.y = self.need_number()?;
        growth.point1.x = self.need_number()?;
        growth.point1.y = self.need_number()?;
        self.need_right()
    }

    pub fn do_circle(&mut self, growth: &mut Circle) -> PResult<()> {
        growth.layer_id = self.need_symbol_or_number()?;
        growth.diameter = self.need_number()?;

        let mut tok = self.next()?;

        if tok == T::NUMBER {
            growth.vertex.x = self.double()?;
            growth.vertex.y = self.need_number()?;
            tok = self.next()?;
        }

        if tok != T::RIGHT {
            return Err(self.lex.expecting_tok(T::RIGHT));
        }
        Ok(())
    }

    pub fn do_qarc(&mut self, growth: &mut Qarc) -> PResult<()> {
        growth.layer_id = self.need_symbol()?;
        growth.aperture_width = self.need_number()?;

        for vertex in &mut growth.vertex {
            vertex.x = self.need_number()?;
            vertex.y = self.need_number()?;
        }

        self.need_right()
    }

    pub fn do_stringprop(&mut self, growth: &mut StringProp) -> PResult<()> {
        growth.value = self.need_symbol()?;
        self.need_right()
    }

    pub fn do_tokprop(&mut self, growth: &mut TokProp) -> PResult<()> {
        let tok = self.next()?;

        if !tok.is_keyword() {
            return Err(self.unexpected_cur());
        }

        growth.value = tok;
        self.need_right()
    }

    pub fn do_via(&mut self, growth: &mut Via) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }

            if tok == T::LEFT {
                if self.next()? != T::spare {
                    return Err(self.lex.expecting_tok(T::spare));
                }

                loop {
                    let tok = self.next()?;
                    if tok == T::RIGHT {
                        break;
                    }
                    if !is_symbol(tok) {
                        return Err(self.lex.expecting_tok(T::SYMBOL));
                    }
                    growth.spares.push(self.text());
                }
            } else if is_symbol(tok) {
                growth.padstacks.push(self.text());
            } else {
                return Err(self.unexpected_cur());
            }
        }
    }

    pub fn do_control(&mut self, growth: &mut Control) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::via_at_smd => {
                    growth.via_at_smd = self.on_off()?;
                    self.need_right()?;
                }
                T::off_grid
                | T::route_to_fanout_only
                | T::force_to_terminal_point
                | T::same_net_checking
                | T::checking_trim_by_pin
                | T::noise_calculation
                | T::noise_accumulation
                | T::include_pins_in_crosstalk
                | T::bbv_ctr2ctr
                | T::average_pair_length
                | T::crosstalk_model
                | T::roundoff_rotation
                | T::microvia
                | T::reroute_order_viols => {
                    let mut tokprop = TokProp { kind: tok, value: T::NONE };
                    self.do_tokprop(&mut tokprop)?;
                    growth.kids.push(tokprop);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    pub fn do_properties(&mut self, growth: &mut Vec<Property>) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;

            let name = self.need_symbol_or_number()?;
            let value = self.need_symbol_or_number()?;
            growth.push(Property { name, value });

            self.need_right()?;
        }
    }

    pub fn do_layer(&mut self, growth: &mut Layer) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) {
            return Err(self.lex.expecting_tok(T::SYMBOL));
        }

        growth.name = self.text();

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::type_ => {
                    let tok = self.next()?;
                    if tok != T::signal && tok != T::power && tok != T::mixed && tok != T::jumper {
                        return Err(self.lex.expecting("signal|power|mixed|jumper"));
                    }
                    growth.layer_type = tok;
                    self.need_right()?;
                }
                T::rule => {
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::property => self.do_properties(&mut growth.properties)?,
                T::direction => {
                    let tok = self.next()?;

                    match tok {
                        T::horizontal | T::vertical | T::orthogonal | T::positive_diagonal | T::negative_diagonal | T::diagonal | T::off => {
                            growth.direction = tok;
                        }
                        _ => match self.lex.cur_text() {
                            "hori" => growth.direction = T::horizontal,
                            "vert" => growth.direction = T::vertical,
                            _ => {
                                return Err(self.lex.expecting(
                                    "horizontal|vertical|orthogonal|positive_diagonal|negative_diagonal|diagonal|off",
                                ))
                            }
                        },
                    }

                    self.need_right()?;
                }
                T::cost => {
                    let tok = self.next()?;

                    match tok {
                        T::forbidden | T::high | T::medium | T::low | T::free => growth.cost = tok.dsn_code(),
                        T::NUMBER => growth.cost = -self.lex.atoi(),
                        _ => return Err(self.lex.expecting("forbidden|high|medium|low|free|<positive_integer>|-1")),
                    }

                    let mut tok = self.next()?;

                    if tok == T::LEFT {
                        if self.next()? != T::type_ {
                            return Err(self.unexpected_cur());
                        }

                        let kind = self.next()?;
                        if kind != T::length && kind != T::way {
                            return Err(self.lex.expecting("length|way"));
                        }
                        growth.cost_type = kind;
                        self.need_right()?;
                        tok = self.next()?;
                    }

                    if tok != T::RIGHT {
                        return Err(self.lex.expecting_tok(T::RIGHT));
                    }
                }
                T::use_net => loop {
                    let tok = self.next()?;
                    if tok == T::RIGHT {
                        break;
                    }
                    if !is_symbol(tok) {
                        return Err(self.lex.expecting_tok(T::SYMBOL));
                    }
                    growth.use_net.push(self.text());
                },
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    pub fn do_rule(&mut self, growth: &mut Rule) -> PResult<()> {
        let mut builder = String::new();
        let mut bracket_nesting = 1;
        let mut tok = T::NONE;

        while bracket_nesting != 0 && tok != T::EOF {
            tok = self.next()?;

            if tok == T::LEFT {
                bracket_nesting += 1;
            } else if tok == T::RIGHT {
                bracket_nesting -= 1;
            }

            if bracket_nesting >= 1 {
                if self.lex.prev_tok() != T::LEFT && tok != T::RIGHT && (tok != T::LEFT || bracket_nesting > 2) {
                    builder.push(' ');
                }

                if tok == T::STRING {
                    builder.push_str(&self.quote_char);
                }
                builder.push_str(self.lex.cur_text());
                if tok == T::STRING {
                    builder.push_str(&self.quote_char);
                }
            }

            if bracket_nesting == 1 {
                growth.rules.push(std::mem::take(&mut builder));
            }
        }

        if tok == T::EOF {
            return Err(self.lex.unexpected_tok(T::EOF));
        }
        Ok(())
    }

    pub fn do_region(&mut self, growth: &mut Region) -> PResult<()> {
        let mut tok = self.next()?;

        if is_symbol(tok) {
            growth.region_id = self.text();
            tok = self.next()?;
        }

        loop {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::rect => {
                    if growth.rectangle.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rectangle = Rectangle::default();
                    self.do_rectangle(&mut rectangle)?;
                    growth.rectangle = Some(rectangle);
                }
                T::polygon => {
                    if growth.polygon.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut polygon = Path::new(T::polygon);
                    self.do_path(&mut polygon)?;
                    growth.polygon = Some(polygon);
                }
                T::region_net | T::region_class => {
                    let mut prop = StringProp { kind: tok, value: String::new() };
                    self.do_stringprop(&mut prop)?;
                    growth.kids.push(RegionKid::StringProp(prop));
                }
                T::region_class_class => {
                    let mut class_class = ClassClass::new(tok);
                    self.do_class_class(&mut class_class)?;
                    growth.kids.push(RegionKid::ClassClass(class_class));
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                _ => return Err(self.unexpected_cur()),
            }

            tok = self.next()?;

            if tok == T::RIGHT {
                if growth.rules.is_none() {
                    return Err(self.lex.expecting_tok(T::rule));
                }
                return Ok(());
            }
        }
    }

    pub fn do_class_class(&mut self, growth: &mut ClassClass) -> PResult<()> {
        let tok = self.next()?;
        self.expecting_left(tok)?;

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }

            match tok {
                T::classes => {
                    if growth.classes.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut classes = Classes::default();
                    self.do_classes(&mut classes)?;
                    growth.classes = Some(classes);
                }
                T::rule => {
                    if growth.kind == T::region_class_class {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rule = Rule::new(T::rule);
                    self.do_rule(&mut rule)?;
                    growth.kids.push(ClassClassKid::Rule(rule));
                }
                T::layer_rule => {
                    if growth.kind == T::region_class_class {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut layer_rule = LayerRule::default();
                    self.do_layer_rule(&mut layer_rule)?;
                    growth.kids.push(ClassClassKid::LayerRule(layer_rule));
                }
                _ => return Err(self.lex.unexpected_tok(tok)),
            }
        }
    }

    fn do_classes(&mut self, growth: &mut Classes) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) {
            return Err(self.lex.expecting("class_id"));
        }

        growth.class_ids.push(self.text());

        loop {
            let tok = self.next()?;

            if !is_symbol(tok) {
                return Err(self.lex.expecting("class_id"));
            }

            growth.class_ids.push(self.text());

            if self.next()? == T::RIGHT {
                return Ok(());
            }
        }
    }

    fn do_grid(&mut self, growth: &mut Grid) -> PResult<()> {
        let tok = self.next()?;

        match tok {
            T::via | T::wire | T::via_keepout | T::snap | T::place => {
                growth.grid_type = tok;
                growth.dimension = self.need_number()?;
                let mut tok = self.next()?;

                if tok == T::LEFT {
                    loop {
                        tok = self.next()?;
                        if tok == T::RIGHT {
                            break;
                        }
                        if tok == T::EOF {
                            return Err(self.lex.unexpected_tok(tok));
                        }

                        if tok == T::direction {
                            if growth.grid_type == T::place {
                                return Err(self.lex.unexpected_tok(tok));
                            }
                            tok = self.next()?;
                            if tok != T::x && tok != T::y {
                                return Err(self.unexpected_cur());
                            }
                            growth.direction = tok;
                            self.need_right()?;
                        } else if tok == T::offset {
                            if growth.grid_type == T::place {
                                return Err(self.lex.unexpected_tok(tok));
                            }
                            growth.offset = self.need_number()?;
                            self.need_right()?;
                        } else if tok == T::image_type {
                            if growth.grid_type != T::place {
                                return Err(self.lex.unexpected_tok(tok));
                            }
                            tok = self.next()?;
                            if tok != T::smd && tok != T::pin {
                                return Err(self.unexpected_cur());
                            }
                            growth.image_type = tok;
                            self.need_right()?;
                        }
                    }
                }
                Ok(())
            }
            _ => Err(self.lex.unexpected_tok(tok)),
        }
    }

    pub fn do_layer_rule(&mut self, growth: &mut LayerRule) -> PResult<()> {
        self.lex.need_symbol()?;

        let tok = loop {
            growth.layer_ids.push(self.text());
            let tok = self.next()?;
            if !is_symbol(tok) {
                break tok;
            }
        };

        self.expecting_left(tok)?;

        if self.next()? != T::rule {
            return Err(self.lex.expecting_tok(T::rule));
        }

        let mut rule = Rule::new(T::rule);
        self.do_rule(&mut rule)?;
        growth.rule = Some(rule);

        self.need_right()
    }

    fn do_place(&mut self, growth: &mut Place) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) {
            return Err(self.lex.expecting("component_id"));
        }

        growth.component_id = self.text();

        let tok = self.next()?;

        if tok == T::NUMBER {
            let x = self.double()?;
            let y = self.need_number()?;
            growth.set_vertex(Point { x, y });

            let tok = self.next()?;
            if tok != T::front && tok != T::back {
                return Err(self.lex.expecting("front|back"));
            }
            growth.side = tok;

            if self.next()? != T::NUMBER {
                return Err(self.lex.expecting("rotation"));
            }
            growth.set_rotation(self.double()?);
        }

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::mirror => {
                    let tok = self.next()?;
                    if tok == T::x || tok == T::y || tok == T::xy || tok == T::off {
                        growth.mirror = tok;
                    } else {
                        return Err(self.lex.expecting("x|y|xy|off"));
                    }
                }
                T::status => {
                    let tok = self.next()?;
                    if tok == T::added || tok == T::deleted || tok == T::substituted {
                        growth.status = tok;
                    } else {
                        return Err(self.lex.expecting("added|deleted|substituted"));
                    }
                }
                T::logical_part => {
                    if !growth.logical_part.is_empty() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let tok = self.next()?;
                    if !is_symbol(tok) {
                        return Err(self.lex.expecting("logical_part_id"));
                    }
                    growth.logical_part = self.text();
                }
                T::place_rule => {
                    if growth.place_rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::place_rule);
                    self.do_rule(&mut rules)?;
                    growth.place_rules = Some(rules);
                }
                T::property => {
                    if !growth.properties.is_empty() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    self.do_properties(&mut growth.properties)?;
                }
                T::lock_type => {
                    let tok = self.next()?;
                    if tok == T::position || tok == T::gate || tok == T::subgate || tok == T::pin {
                        growth.lock_type = tok;
                    } else {
                        return Err(self.lex.expecting("position|gate|subgate|pin"));
                    }
                }
                T::rule => {
                    if growth.rules.is_some() || growth.region.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::region => {
                    if growth.rules.is_some() || growth.region.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut region = Region::default();
                    self.do_region(&mut region)?;
                    growth.region = Some(region);
                }
                T::pn => {
                    if !growth.part_number.is_empty() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    growth.part_number = self.need_symbol_or_number()?;
                    self.need_right()?;
                }
                _ => return Err(self.lex.unexpected_tok(tok)),
            }
        }
    }

    fn do_component(&mut self, growth: &mut Component) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) && tok != T::NUMBER {
            return Err(self.lex.expecting("image_id"));
        }

        growth.image_id = self.text();

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::place => {
                    let mut place = Place::default();
                    self.do_place(&mut place)?;
                    growth.places.push(place);
                }
                _ => return Err(self.lex.unexpected_tok(tok)),
            }
        }
    }

    pub fn do_placement(&mut self, growth: &mut Placement) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            if tok == T::EOF {
                return Err(self.lex.unexpected_tok(tok));
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::unit | T::resolution => {
                    let mut unit = UnitRes::new(tok);
                    if tok == T::resolution {
                        self.do_resolution(&mut unit)?;
                    } else {
                        self.do_unit(&mut unit)?;
                    }
                    growth.unit = Some(unit);
                }
                T::place_control => {
                    self.need_right()?;
                    let tok = self.next()?;
                    if tok != T::flip_style {
                        return Err(self.lex.expecting_tok(T::flip_style));
                    }

                    let tok = self.next()?;
                    if tok == T::mirror_first || tok == T::rotate_first {
                        growth.flip_style = tok;
                    } else {
                        return Err(self.lex.expecting("mirror_first|rotate_first"));
                    }

                    self.need_right()?;
                    self.need_right()?;
                }
                T::component => {
                    let mut component = Component::default();
                    self.do_component(&mut component)?;
                    growth.components.push(component);
                }
                _ => return Err(self.lex.unexpected_tok(tok)),
            }
        }
    }

    fn do_padstack(&mut self, growth: &mut Padstack) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) && tok != T::NUMBER {
            return Err(self.lex.expecting("m_padstack_id"));
        }

        growth.padstack_id = self.text();

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::unit => {
                    if growth.unit.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut unit = UnitRes::new(tok);
                    self.do_unit(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::rotate => {
                    growth.rotate = self.on_off_token()?;
                    self.need_right()?;
                }
                T::absolute => {
                    growth.absolute = self.on_off_token()?;
                    self.need_right()?;
                }
                T::shape => {
                    let mut shape = Shape::new(T::shape);
                    self.do_shape(&mut shape)?;
                    growth.kids.push(shape);
                }
                T::attach => {
                    let tok = self.next()?;
                    if tok != T::off && tok != T::on {
                        return Err(self.lex.expecting("off|on"));
                    }

                    growth.attach = tok;
                    let tok = self.next()?;

                    if tok == T::LEFT {
                        if self.next()? != T::use_via {
                            return Err(self.lex.expecting_tok(T::use_via));
                        }

                        growth.via_id = self.need_symbol()?;

                        self.need_right()?;
                        self.need_right()?;
                    }
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn on_off_token(&mut self) -> PResult<T> {
        let tok = self.next()?;
        if tok != T::on && tok != T::off {
            return Err(self.lex.expecting("on|off"));
        }
        Ok(tok)
    }

    fn do_shape(&mut self, growth: &mut Shape) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let mut tok = self.next()?;

            match tok {
                T::polyline_path => tok = T::path,
                T::rect | T::circle | T::path | T::polygon | T::qarc => {}
                _ => {
                    if self.lex.cur_text() == "circ" {
                        tok = T::circle;
                    }
                }
            }
            if matches!(tok, T::rect | T::circle | T::path | T::polygon | T::qarc) && growth.shape.is_some() {
                return Err(self.lex.unexpected_tok(tok));
            }

            match tok {
                T::rect | T::circle | T::path | T::polygon | T::qarc => {
                    growth.shape = Some(self.read_shape_descriptor(tok)?);
                }
                T::connect => {
                    growth.connect = self.on_off_token()?;
                    self.need_right()?;
                }
                T::window => {
                    let mut window = Window::default();
                    self.do_window(&mut window)?;
                    growth.windows.push(window);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_image(&mut self, growth: &mut Image) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) && tok != T::NUMBER {
            return Err(self.lex.expecting("image_id"));
        }

        growth.image_id = self.text();

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::unit => {
                    if growth.unit.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut unit = UnitRes::new(tok);
                    self.do_unit(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::side => {
                    let tok = self.next()?;
                    if tok != T::front && tok != T::back && tok != T::both {
                        return Err(self.lex.expecting("front|back|both"));
                    }
                    growth.side = tok;
                    self.need_right()?;
                }
                T::outline => {
                    let mut outline = Shape::new(T::outline);
                    self.do_shape(&mut outline)?;
                    growth.kids.push(outline);
                }
                T::pin => {
                    let mut pin = Pin::default();
                    self.do_pin(&mut pin)?;
                    growth.pins.push(pin);
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(tok);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::place_rule => {
                    if growth.place_rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(tok);
                    self.do_rule(&mut rules)?;
                    growth.place_rules = Some(rules);
                }
                T::keepout | T::place_keepout | T::via_keepout | T::wire_keepout | T::bend_keepout | T::elongate_keepout => {
                    let mut keepout = Keepout::new(tok);
                    self.do_keepout(&mut keepout)?;
                    growth.keepouts.push(keepout);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_pin(&mut self, growth: &mut Pin) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) && tok != T::NUMBER {
            return Err(self.lex.expecting("m_padstack_id"));
        }

        growth.padstack_id = self.text();

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }

            if tok == T::LEFT {
                let tok = self.next()?;
                if tok != T::rotate {
                    return Err(self.lex.expecting_tok(T::rotate));
                }

                growth.set_rotation(self.need_number()?);
                self.need_right()?;
            } else {
                if !is_symbol(tok) && tok != T::NUMBER {
                    return Err(self.lex.expecting("pin_id"));
                }

                growth.pin_id = self.text();
                growth.vertex.x = self.need_number()?;
                growth.vertex.y = self.need_number()?;
            }
        }
    }

    pub fn do_library(&mut self, growth: &mut Library) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::unit => {
                    if growth.unit.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut unit = UnitRes::new(tok);
                    self.do_unit(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::padstack => {
                    let mut padstack = Padstack::default();
                    self.do_padstack(&mut padstack)?;
                    growth.padstacks.push(padstack);
                }
                T::image => {
                    let mut image = Image::default();
                    self.do_image(&mut image)?;
                    growth.images.push(image);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }
}
