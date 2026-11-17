// Port of KiCad 10.0.8 pcbnew/specctra_import_export/specctra.cpp: SPECCTRA_DB readers from NET to SESSION, readCOMPnPIN, readTIME.

use super::lexer::{atoi, is_symbol};
use super::model::*;
use super::network::{Class, CompOrder, Connect, FromTo, Net, Network, PinRef, Topology, Wire, WireVia, Wiring};
use super::reader::{PResult, Reader};
use super::session::{Ancestor, History, NetOut, PinPair, Route, Session, SupplyPin, Timestamp, WasIs};
use super::tokens::T;
use super::library::Library;
use super::placement::Placement;

const PIN_DEF: &str = "<pin_reference>::=<component_id>-<pin_id>";

impl Reader<'_> {
    pub fn load_session(&mut self) -> PResult<Session> {
        if self.next()? != T::LEFT {
            return Err(self.lex.expecting_tok(T::LEFT));
        }
        if self.next()? != T::session {
            return Err(self.lex.expecting_tok(T::session));
        }
        let mut session = Session::default();
        self.do_session(&mut session)?;
        Ok(session)
    }

    fn read_comp_n_pin(&mut self) -> PResult<PinRef> {
        let mut pin_ref = PinRef::default();

        if !is_symbol(self.lex.cur_tok()) {
            return Err(self.lex.expecting(PIN_DEF));
        }

        if self.lex.cur_tok() != T::STRING {
            let text = self.text();
            let Some((component, pin)) = text.split_once('-') else {
                return Err(self.lex.expecting(PIN_DEF));
            };
            pin_ref.component_id = component.to_string();
            pin_ref.pin_id = pin.to_string();
        } else {
            pin_ref.component_id = self.text();

            if self.next()? != T::DASH {
                return Err(self.lex.expecting(PIN_DEF));
            }

            self.next()?;
            pin_ref.pin_id = self.text();
        }
        Ok(pin_ref)
    }

    fn read_time(&mut self) -> PResult<Timestamp> {
        const TIME_TOKS: &str =
            "<month> <day> <hour> : <minute> : <second> <year> or <month> <day> <hour>:<minute>:<second> <year>";
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

        let mut time = Timestamp { month: 0, day: 0, hour: 0, minute: 0, second: 0, year: 0 };

        self.lex.need_symbol()?;
        let month = self.text();
        time.month = MONTHS.iter().position(|name| name.eq_ignore_ascii_case(&month)).unwrap_or(0);

        if self.next()? != T::NUMBER {
            return Err(self.lex.expecting(TIME_TOKS));
        }
        time.day = self.lex.atoi();

        let tok = self.next()?;

        if tok == T::NUMBER {
            time.hour = self.lex.atoi();
            self.need_colon()?;

            if self.next()? != T::NUMBER {
                return Err(self.lex.expecting(TIME_TOKS));
            }
            time.minute = self.lex.atoi();
            self.need_colon()?;

            if self.next()? != T::NUMBER {
                return Err(self.lex.expecting(TIME_TOKS));
            }
            time.second = self.lex.atoi();
        } else if tok == T::SYMBOL {
            let parts: Vec<&str> = self.lex.cur_text().split(':').collect();
            if parts.len() != 3 {
                return Err(self.lex.expecting(TIME_TOKS));
            }
            time.hour = atoi(parts[0]);
            time.minute = atoi(parts[1]);
            time.second = atoi(parts[2]);
        }

        if self.next()? != T::NUMBER {
            return Err(self.lex.expecting(TIME_TOKS));
        }
        time.year = self.lex.atoi();
        Ok(time)
    }

    fn need_colon(&mut self) -> PResult<()> {
        self.lex.need_symbol()?;
        if self.lex.cur_text() != ":" {
            return Err(self.lex.expecting(
                "<month> <day> <hour> : <minute> : <second> <year> or <month> <day> <hour>:<minute>:<second> <year>",
            ));
        }
        Ok(())
    }

    pub fn do_net(&mut self, growth: &mut Net) -> PResult<()> {
        let tok = self.next()?;

        if !is_symbol(tok) {
            return Err(self.lex.expecting("net_id"));
        }

        growth.net_id = self.text();

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::unassigned => {
                    growth.unassigned = true;
                    self.need_right()?;
                }
                T::net_number => {
                    if self.next()? != T::NUMBER {
                        return Err(self.lex.expecting_tok(T::NUMBER));
                    }
                    growth.net_number = self.lex.atoi();
                    self.need_right()?;
                }
                T::pins | T::order | T::expose | T::noexpose | T::source | T::load | T::terminator => {
                    let mut pin_refs = Vec::new();
                    loop {
                        if self.next()? == T::RIGHT {
                            break;
                        }
                        pin_refs.push(self.read_comp_n_pin()?);
                    }
                    match tok {
                        T::pins | T::order => {
                            growth.pins_type = tok;
                            growth.pins.extend(pin_refs);
                        }
                        T::expose => growth.expose.extend(pin_refs),
                        T::noexpose => growth.noexpose.extend(pin_refs),
                        T::source => growth.source.extend(pin_refs),
                        T::load => growth.load.extend(pin_refs),
                        _ => growth.terminator.extend(pin_refs),
                    }
                }
                T::comp_order => {
                    if growth.comp_order.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut comp_order = CompOrder::default();
                    self.do_comp_order(&mut comp_order)?;
                    growth.comp_order = Some(comp_order);
                }
                T::type_ => {
                    let tok = self.next()?;
                    if tok != T::fix && tok != T::normal {
                        return Err(self.lex.expecting("fix|normal"));
                    }
                    growth.net_type = tok;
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
                T::layer_rule => {
                    let mut layer_rule = LayerRule::default();
                    self.do_layer_rule(&mut layer_rule)?;
                    growth.layer_rules.push(layer_rule);
                }
                T::fromto => {
                    let mut fromto = FromTo::default();
                    self.do_fromto(&mut fromto)?;
                    growth.fromtos.push(fromto);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_topology(&mut self, growth: &mut Topology) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::fromto => {
                    let mut fromto = FromTo::default();
                    self.do_fromto(&mut fromto)?;
                    growth.fromtos.push(fromto);
                }
                T::comp_order => {
                    let mut comp_order = CompOrder::default();
                    self.do_comp_order(&mut comp_order)?;
                    growth.comp_orders.push(comp_order);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    pub fn do_class(&mut self, growth: &mut Class) -> PResult<()> {
        growth.class_id = self.need_symbol()?;

        let mut tok;
        loop {
            tok = self.next()?;
            if !is_symbol(tok) {
                break;
            }
            growth.net_ids.push(self.text());
        }

        while tok != T::RIGHT {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(T::rule);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::layer_rule => {
                    let mut layer_rule = LayerRule::default();
                    self.do_layer_rule(&mut layer_rule)?;
                    growth.layer_rules.push(layer_rule);
                }
                T::topology => {
                    if growth.topology.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut topology = Topology::default();
                    self.do_topology(&mut topology)?;
                    growth.topology = Some(topology);
                }
                T::circuit => {
                    let mut builder = String::new();
                    let mut bracket_nesting = 1;
                    tok = T::NONE;

                    while bracket_nesting != 0 && tok != T::EOF {
                        tok = self.next()?;

                        if tok == T::LEFT {
                            bracket_nesting += 1;
                        } else if tok == T::RIGHT {
                            bracket_nesting -= 1;
                        }

                        if bracket_nesting >= 1 {
                            let previous_tok = self.lex.prev_tok();

                            if previous_tok != T::LEFT && previous_tok != T::circuit && tok != T::RIGHT {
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

                        if bracket_nesting == 0 {
                            growth.circuit.push(builder);
                            break;
                        }
                    }

                    if tok == T::EOF {
                        return Err(self.lex.unexpected_tok(T::EOF));
                    }
                }
                _ => return Err(self.unexpected_cur()),
            }

            tok = self.next()?;
        }
        Ok(())
    }

    pub fn do_network(&mut self, growth: &mut Network) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::net => {
                    let mut net = Net::default();
                    self.do_net(&mut net)?;
                    growth.nets.push(net);
                }
                T::class => {
                    let mut class = Class::default();
                    self.do_class(&mut class)?;
                    growth.classes.push(class);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_comp_order(&mut self, growth: &mut CompOrder) -> PResult<()> {
        let mut tok;
        loop {
            tok = self.next()?;
            if !is_symbol(tok) {
                break;
            }
            growth.placement_ids.push(self.text());
        }

        if tok != T::RIGHT {
            return Err(self.lex.expecting_tok(T::RIGHT));
        }
        Ok(())
    }

    fn do_fromto(&mut self, growth: &mut FromTo) -> PResult<()> {
        let old = self.lex.set_string_delimiter(0);

        let first = self.next()?;
        if !is_symbol(first) {
            self.lex.set_string_delimiter(old);
            return Err(self.lex.expecting_tok(T::SYMBOL));
        }
        growth.from_text = self.text();

        let second = self.next()?;
        if !is_symbol(second) {
            self.lex.set_string_delimiter(old);
            return Err(self.lex.expecting_tok(T::SYMBOL));
        }
        growth.to_text = self.text();

        self.lex.set_string_delimiter(old);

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
                    if tok != T::fix && tok != T::normal && tok != T::soft {
                        return Err(self.lex.expecting("fix|normal|soft"));
                    }
                    growth.fromto_type = tok;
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
                T::layer_rule => {
                    let mut layer_rule = LayerRule::default();
                    self.do_layer_rule(&mut layer_rule)?;
                    growth.layer_rules.push(layer_rule);
                }
                T::net => {
                    if !growth.net_id.is_empty() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    growth.net_id = self.need_symbol()?;
                    self.need_right()?;
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    pub fn do_wire(&mut self, growth: &mut Wire) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::net => {
                    growth.net_id = self.need_symbol_or_number()?;
                    self.need_right()?;
                }
                T::turret => {
                    if self.next()? != T::NUMBER {
                        return Err(self.lex.expecting_tok(T::NUMBER));
                    }
                    growth.turret = self.lex.atoi();
                    self.need_right()?;
                }
                T::type_ => {
                    let tok = self.next()?;
                    if tok != T::fix && tok != T::route && tok != T::normal && tok != T::protect {
                        return Err(self.lex.expecting("fix|route|normal|protect"));
                    }
                    growth.wire_type = tok;
                    self.need_right()?;
                }
                T::attr => {
                    let tok = self.next()?;
                    if tok != T::test && tok != T::fanout && tok != T::bus && tok != T::jumper {
                        return Err(self.lex.expecting("test|fanout|bus|jumper"));
                    }
                    growth.attr = tok;
                    self.need_right()?;
                }
                T::shield => {
                    growth.shield = self.need_symbol()?;
                    self.need_right()?;
                }
                T::window => {
                    let mut window = Window::default();
                    self.do_window(&mut window)?;
                    growth.windows.push(window);
                }
                T::connect => {
                    if growth.connect.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    self.do_connect()?;
                    growth.connect = Some(Connect);
                }
                T::supply => {
                    growth.supply = true;
                    self.need_right()?;
                }
                _ => {
                    if !self.do_wire_shape(tok, growth)? {
                        return Err(self.unexpected_cur());
                    }
                }
            }
        }
    }

    fn do_wire_shape(&mut self, tok: T, growth: &mut Wire) -> PResult<bool> {
        let tok = match tok {
            T::polyline_path => T::path,
            T::rect | T::circle | T::path | T::polygon | T::qarc => tok,
            _ => return Ok(false),
        };
        if growth.shape.is_some() {
            return Err(self.lex.unexpected_tok(tok));
        }
        growth.shape = Some(match tok {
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
        });
        Ok(true)
    }

    pub fn do_wire_via(&mut self, growth: &mut WireVia) -> PResult<()> {
        growth.padstack_id = self.need_symbol()?;

        let mut tok;
        loop {
            tok = self.next()?;
            if tok != T::NUMBER {
                break;
            }
            let x = self.double()?;

            if self.next()? != T::NUMBER {
                return Err(self.lex.expecting("vertex.y"));
            }
            let y = self.double()?;

            growth.vertexes.push(Point { x, y });
        }

        while tok != T::RIGHT {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::net => {
                    growth.net_id = self.need_symbol()?;
                    self.need_right()?;
                }
                T::via_number => {
                    if self.next()? != T::NUMBER {
                        return Err(self.lex.expecting("<via#>"));
                    }
                    growth.via_number = self.lex.atoi();
                    self.need_right()?;
                }
                T::type_ => {
                    let tok = self.next()?;
                    if tok != T::fix && tok != T::route && tok != T::normal && tok != T::protect {
                        return Err(self.lex.expecting("fix|route|normal|protect"));
                    }
                    growth.via_type = tok;
                    self.need_right()?;
                }
                T::attr => {
                    let tok = self.next()?;
                    if tok != T::test && tok != T::fanout && tok != T::jumper && tok != T::virtual_pin {
                        return Err(self.lex.expecting("test|fanout|jumper|virtual_pin"));
                    }

                    growth.attr = tok;

                    if tok == T::virtual_pin {
                        growth.virtual_pin_name = self.need_symbol()?;
                    }

                    self.need_right()?;
                }
                T::contact => {
                    self.lex.need_symbol()?;
                    let mut tok = T::SYMBOL;

                    while is_symbol(tok) {
                        growth.contact_layers.push(self.text());
                        tok = self.next()?;
                    }

                    if tok != T::RIGHT {
                        return Err(self.lex.expecting_tok(T::RIGHT));
                    }
                }
                T::supply => {
                    growth.supply = true;
                    self.need_right()?;
                }
                _ => return Err(self.unexpected_cur()),
            }

            tok = self.next()?;
        }
        Ok(())
    }

    pub fn do_wiring(&mut self, growth: &mut Wiring) -> PResult<()> {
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
                T::resolution => {
                    if growth.unit.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut unit = UnitRes::new(tok);
                    self.do_resolution(&mut unit)?;
                    growth.unit = Some(unit);
                }
                T::wire => {
                    let mut wire = Wire::default();
                    self.do_wire(&mut wire)?;
                    growth.wires.push(wire);
                }
                T::via => {
                    let mut wire_via = WireVia::default();
                    self.do_wire_via(&mut wire_via)?;
                    growth.wire_vias.push(wire_via);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_ancestor(&mut self, growth: &mut Ancestor) -> PResult<()> {
        growth.filename = self.need_symbol()?;

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::created_time => {
                    growth.time_stamp = self.read_time()?;
                    self.need_right()?;
                }
                T::comment => {
                    growth.comment = self.need_symbol()?;
                    self.need_right()?;
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_history(&mut self, growth: &mut History) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::ancestor => {
                    let mut ancestor = Ancestor::default();
                    self.do_ancestor(&mut ancestor)?;
                    growth.ancestors.push(ancestor);
                }
                T::self_ => loop {
                    let tok = self.next()?;
                    if tok == T::RIGHT {
                        break;
                    }
                    self.expecting_left(tok)?;
                    let tok = self.next()?;

                    match tok {
                        T::created_time => {
                            growth.time_stamp = self.read_time()?;
                            self.need_right()?;
                        }
                        T::comment => {
                            growth.comments.push(self.need_symbol()?);
                            self.need_right()?;
                        }
                        _ => return Err(self.unexpected_cur()),
                    }
                },
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_session(&mut self, growth: &mut Session) -> PResult<()> {
        let mut full_path = self.need_symbol()?;

        let mut tok;
        loop {
            tok = self.next()?;
            if tok == T::LEFT {
                break;
            }
            if tok == T::EOF {
                return Err(self.lex.unexpected_tok(tok));
            }
            full_path.push(' ');
            full_path.push_str(self.lex.cur_text());
        }

        growth.session_id = full_path;

        loop {
            self.expecting_left(tok)?;
            tok = self.next()?;

            match tok {
                T::base_design => {
                    growth.base_design = self.need_symbol()?;
                    self.need_right()?;
                }
                T::history => {
                    if growth.history.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut history = History::default();
                    self.do_history(&mut history)?;
                    growth.history = Some(history);
                }
                T::structure => {
                    if growth.structure.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut structure = Structure::default();
                    self.do_structure(&mut structure)?;
                    growth.structure = Some(structure);
                }
                T::placement => {
                    if growth.placement.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut placement = Placement::default();
                    self.do_placement(&mut placement)?;
                    growth.placement = Some(placement);
                }
                T::was_is => {
                    if growth.was_is.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut was_is = WasIs::default();
                    self.do_was_is(&mut was_is)?;
                    growth.was_is = Some(was_is);
                }
                T::routes => {
                    if growth.route.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut route = Route::default();
                    self.do_route(&mut route)?;
                    growth.route = Some(route);
                }
                _ => return Err(self.unexpected_cur()),
            }

            tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
        }
    }

    fn do_was_is(&mut self, growth: &mut WasIs) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::pins => {
                    self.lex.need_symbol()?;
                    let was = self.read_comp_n_pin()?;

                    self.lex.need_symbol()?;
                    let is = self.read_comp_n_pin()?;

                    growth.pin_pairs.push(PinPair { was, is });

                    self.need_right()?;
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_route(&mut self, growth: &mut Route) -> PResult<()> {
        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::resolution => {
                    if growth.resolution.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut resolution = UnitRes::new(tok);
                    self.do_resolution(&mut resolution)?;
                    growth.resolution = Some(resolution);
                }
                T::parser => {
                    let mut parser = Parser::new();
                    self.do_parser(&mut parser)?;
                    growth.parser = Some(parser);
                }
                T::structure_out => {
                    if growth.structure_out.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut structure_out = StructureOut::default();
                    self.do_structure_out(&mut structure_out)?;
                    growth.structure_out = Some(structure_out);
                }
                T::library_out => {
                    if growth.library.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut library = Library::new(tok);
                    self.do_library(&mut library)?;
                    growth.library = Some(library);
                }
                T::network_out => loop {
                    let tok = self.next()?;
                    if tok == T::RIGHT {
                        break;
                    }
                    self.expecting_left(tok)?;
                    let tok = self.next()?;

                    if tok != T::net && !(tok == T::SYMBOL && self.lex.cur_text() == "Net") {
                        return Err(self.unexpected_cur());
                    }

                    let mut net_out = NetOut::default();
                    self.do_net_out(&mut net_out)?;
                    growth.net_outs.push(net_out);
                },
                T::test_points => {
                    if self.next()? != T::RIGHT {
                        return Err(self.unexpected_cur());
                    }
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_net_out(&mut self, growth: &mut NetOut) -> PResult<()> {
        growth.net_id = self.need_symbol_or_number()?;

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }
            self.expecting_left(tok)?;
            let tok = self.next()?;

            match tok {
                T::net_number => {
                    if self.next()? != T::NUMBER {
                        return Err(self.lex.expecting_tok(T::NUMBER));
                    }
                    growth.net_number = self.lex.atoi();
                    self.need_right()?;
                }
                T::rule => {
                    if growth.rules.is_some() {
                        return Err(self.lex.unexpected_tok(tok));
                    }
                    let mut rules = Rule::new(tok);
                    self.do_rule(&mut rules)?;
                    growth.rules = Some(rules);
                }
                T::wire => {
                    let mut wire = Wire::default();
                    self.do_wire(&mut wire)?;
                    growth.wires.push(wire);
                }
                T::via => {
                    let mut wire_via = WireVia::default();
                    self.do_wire_via(&mut wire_via)?;
                    growth.wire_vias.push(wire_via);
                }
                T::supply_pin => {
                    let mut supply_pin = SupplyPin::default();
                    self.do_supply_pin(&mut supply_pin)?;
                    growth.supply_pins.push(supply_pin);
                }
                _ => return Err(self.unexpected_cur()),
            }
        }
    }

    fn do_supply_pin(&mut self, growth: &mut SupplyPin) -> PResult<()> {
        growth.net_id = self.need_symbol()?;

        loop {
            let tok = self.next()?;
            if tok == T::RIGHT {
                return Ok(());
            }

            if is_symbol(tok) {
                let pin_ref = self.read_comp_n_pin()?;
                growth.pin_refs.push(pin_ref);
            } else if tok == T::LEFT {
                let tok = self.next()?;

                if tok != T::net {
                    return Err(self.lex.expecting_tok(T::net));
                }

                growth.net_id = self.text();
                self.need_right()?;
            } else {
                return Err(self.unexpected_cur());
            }
        }
    }
}
