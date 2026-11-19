// Port of KiCad 10.0.8 common/io/cadstar/cadstar_parts_lib_grammar.h and common/io/cadstar/cadstar_parts_lib_parser.cpp.
// A PEG matcher replaces PEGTL. As in PEGTL, an action runs as soon as its rule matches, and it stays applied when an
// enclosing rule fails later; rules inside `not_at` run no action.

use std::collections::{BTreeMap, BTreeSet};
use std::mem::take;
use std::path::Path;

use super::archive_parts::{CadstarPinPosition, CadstarPinType};
use super::parts_lib_model::*;

type Match = Result<bool, ParseError>;
type Exclusion = fn(&mut Parser) -> Match;

/// A PEGTL `parse_error`: its message and the byte offset of its position.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub position: usize,
}

/// `CADSTAR_LIB_PARSER_STATE`.
#[derive(Default)]
struct State {
    current_string: String,
    current_attr_name: String,
    current_signal_name: String,
    current_long: i64,
    current_node: CadstarPartNode,
    current_node_idx: i64,
    current_pin_equivalence_group: Vec<i64>,
    current_elements_parsed: BTreeSet<&'static str>,
    read_only: bool,
    current_swap_group: CadstarSwapGroup,
    current_pin: CadstarPartPin,
    current_pin_list: Vec<CadstarPartPin>,
    current_symbol: CadstarPartSymbolEntry,
    current_part: CadstarPartEntry,
    parsed_model: CadstarPartsLibModel,
}

struct Parser {
    input: Vec<u8>,
    pos: usize,
    actions: bool,
    s: State,
}

/// `helperStringToLong`: a `long` of MSVC, which `operator>>` sets to `LONG_MAX` on overflow.
fn helper_string_to_long(digits: &str) -> i64 {
    let max = i64::from(i32::MAX);
    digits.parse::<i64>().map_or(max, |value| value.min(max))
}

const RESERVED_WORDS_STAR_LINES: [&str; 14] =
    ["VALUE", "PNM", "PLB", "EQU", "SYM", "INT", "EXT", "DFN", "NGS", "NPV", "STM", "MXP", "SPI", "PAC"];

impl Parser {
    fn new(input: Vec<u8>, actions: bool) -> Parser {
        Parser { input, pos: 0, actions, s: State::default() }
    }

    fn text(&self, start: usize) -> String {
        String::from_utf8_lossy(&self.input[start..self.pos]).into_owned()
    }

    fn long_at(&self, start: usize) -> i64 {
        helper_string_to_long(&self.text(start))
    }

    fn error(message: String, position: usize) -> ParseError {
        ParseError { message, position }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn one(&mut self, chars: &[u8]) -> bool {
        self.class(|c| chars.contains(&c))
    }

    fn class(&mut self, test: impl Fn(u8) -> bool) -> bool {
        match self.peek() {
            Some(c) if test(c) => {
                self.pos += 1;
                true
            }
            _ => false,
        }
    }

    fn digits(&mut self) -> bool {
        if !self.class(|c| c.is_ascii_digit()) {
            return false;
        }
        while self.class(|c| c.is_ascii_digit()) {}
        true
    }

    fn any(&mut self) -> bool {
        self.class(|_| true)
    }

    fn istring(&mut self, text: &str) -> bool {
        let end = self.pos + text.len();
        if self.input.get(self.pos..end).is_some_and(|bytes| bytes.eq_ignore_ascii_case(text.as_bytes())) {
            self.pos = end;
            return true;
        }
        false
    }

    fn bol(&self) -> bool {
        self.pos == 0 || self.input[self.pos - 1] == b'\n'
    }

    fn eof(&self) -> bool {
        self.pos == self.input.len()
    }

    /// `eol` of PEGTL, `lf_crlf`.
    fn eol(&mut self) -> bool {
        if self.peek() == Some(b'\n') {
            self.pos += 1;
            return true;
        }
        if self.input.get(self.pos..self.pos + 2) == Some(b"\r\n") {
            self.pos += 2;
            return true;
        }
        false
    }

    fn eolf(&mut self) -> bool {
        self.eol() || self.eof()
    }

    fn attempt(&mut self, rule: impl FnOnce(&mut Parser) -> Match) -> Match {
        let start = self.pos;
        let matched = rule(self)?;
        if !matched {
            self.pos = start;
        }
        Ok(matched)
    }

    fn star(&mut self, mut rule: impl FnMut(&mut Parser) -> Match) -> Match {
        while self.attempt(&mut rule)? {}
        Ok(true)
    }

    fn plus(&mut self, mut rule: impl FnMut(&mut Parser) -> Match) -> Match {
        if !self.attempt(&mut rule)? {
            return Ok(false);
        }
        self.star(rule)
    }

    fn opt(&mut self, rule: impl FnOnce(&mut Parser) -> Match) -> Match {
        self.attempt(rule)?;
        Ok(true)
    }

    fn not_at(&mut self, rule: impl FnOnce(&mut Parser) -> Match) -> Match {
        let (start, actions) = (self.pos, self.actions);
        self.actions = false;
        let matched = rule(self);
        self.actions = actions;
        self.pos = start;
        Ok(!matched?)
    }

    fn rep_min_max(&mut self, min: usize, max: usize, rule: fn(&mut Parser) -> Match) -> Match {
        self.attempt(|p| {
            let mut count = 0;
            while count < max && p.attempt(rule)? {
                count += 1;
            }
            Ok(count >= min && p.not_at(rule)?)
        })
    }

    /// A rule with an action: the action runs after the rule matches, with the offset where the match began.
    fn rule(
        &mut self,
        body: impl FnOnce(&mut Parser) -> Match,
        action: impl FnOnce(&mut Parser, usize) -> Result<(), ParseError>,
    ) -> Match {
        let start = self.pos;
        if !self.attempt(body)? {
            return Ok(false);
        }
        if self.actions {
            action(self, start)?;
        }
        Ok(true)
    }

    fn must(&mut self, rule: impl FnOnce(&mut Parser) -> Match, name: &str) -> Result<(), ParseError> {
        if self.attempt(rule)? {
            return Ok(());
        }
        Err(Parser::error(format!("parse error matching {name}"), self.pos))
    }

    fn whitespace(&mut self) -> bool {
        self.one(b" \t")
    }

    fn star_whitespace(&mut self) {
        while self.whitespace() {}
    }

    fn plus_whitespace(&mut self) -> bool {
        if !self.whitespace() {
            return false;
        }
        self.star_whitespace();
        true
    }

    fn empty_line(&mut self) -> Match {
        self.attempt(|p| {
            if !p.bol() {
                return Ok(false);
            }
            p.star_whitespace();
            Ok(p.eol())
        })
    }

    fn line_continuation(&mut self) -> Match {
        self.attempt(|p| Ok(p.one(b"&") && p.eol()))
    }

    fn whitespace_or_continuation(&mut self) -> Match {
        Ok(self.whitespace() || self.line_continuation()?)
    }

    fn str_segment_excluding(&mut self, exclusion: Exclusion) -> Match {
        self.rule(
            |p| p.plus(|p| Ok(p.not_at(|p| Ok(p.eolf() || p.line_continuation()? || exclusion(p)?))? && p.any())),
            |p, start| {
                let segment = p.text(start);
                p.s.current_string.push_str(&segment);
                Ok(())
            },
        )
    }

    fn string_excluding(&mut self, exclusion: Exclusion) -> Match {
        self.plus(|p| Ok(p.str_segment_excluding(exclusion)? && p.opt(Parser::line_continuation)?))
    }

    fn spaced_ch(&mut self, chars: &[u8]) -> Match {
        self.attempt(|p| {
            p.star_whitespace();
            Ok(p.one(chars))
        })
    }

    fn quoted_string(&mut self) -> Match {
        self.attempt(|p| Ok(p.one(b"\"") && p.string_excluding(|p| Ok(p.one(b"\"")))? && p.one(b"\"")))
    }

    fn single_quoted_string(&mut self) -> Match {
        self.attempt(|p| Ok(p.one(b"'") && p.string_excluding(|p| Ok(p.one(b"'")))? && p.one(b"'")))
    }

    fn string_in_brackets(&mut self) -> Match {
        self.attempt(|p| {
            Ok(p.spaced_ch(b"(")? && (p.quoted_string()? || p.string_excluding(|p| Ok(p.one(b")")))?) && p.one(b")"))
        })
    }

    fn close_bracket_eolf(&mut self) -> Match {
        self.attempt(|p| Ok(p.one(b")") && p.eolf()))
    }

    fn string_in_brackets_eolf(&mut self) -> Match {
        self.attempt(|p| {
            Ok(p.spaced_ch(b"(")?
                && (p.quoted_string()? || p.string_excluding(Parser::close_bracket_eolf)?)
                && p.close_bracket_eolf()?)
        })
    }

    fn take_string(&mut self) -> String {
        take(&mut self.s.current_string)
    }

    fn format(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol() && p.one(b"#")) {
                return Ok(false);
            }
            p.star_whitespace();
            if !p.istring("FORMAT") {
                return Ok(false);
            }
            p.star_whitespace();
            let number = p.rule(
                |p| Ok(p.digits()),
                |p, start| {
                    p.s.parsed_model.format_number = Some(p.long_at(start));
                    Ok(())
                },
            )?;
            p.eol();
            Ok(number)
        })
    }

    fn hierarchy_node_index(&mut self) -> Match {
        self.rule(
            |p| Ok(p.digits()),
            |p, start| {
                p.s.current_long = p.long_at(start);
                Ok(())
            },
        )
    }

    fn hierarchy_current_node(&mut self) -> Match {
        self.rule(
            |p| Ok(p.one(b"N") && p.hierarchy_node_index()?),
            |p, _| {
                p.s.current_node_idx = p.s.current_long;
                Ok(())
            },
        )
    }

    fn hierarchy_parent_node(&mut self) -> Match {
        self.rule(
            |p| Ok(p.one(b"N") && p.hierarchy_node_index()?),
            |p, _| {
                p.s.current_node.parent_node_idx = Some(p.s.current_long);
                Ok(())
            },
        )
    }

    fn hierarchy_node_name(&mut self) -> Match {
        self.rule(Parser::single_quoted_string, |p, _| {
            p.s.current_node.name = p.take_string();
            Ok(())
        })
    }

    fn hierarchy_part_name(&mut self) -> Match {
        self.rule(Parser::single_quoted_string, |p, _| {
            let name = p.take_string();
            p.s.current_node.part_names.push(name);
            Ok(())
        })
    }

    fn hierarchy_node_entry(&mut self) -> Match {
        self.rule(
            |p| {
                if !(p.bol() && p.one(b"+") && p.hierarchy_current_node()? && p.plus(Parser::whitespace_or_continuation)?) {
                    return Ok(false);
                }
                p.opt(Parser::hierarchy_parent_node)?;
                p.star(Parser::whitespace_or_continuation)?;
                if !p.hierarchy_node_name()? {
                    return Ok(false);
                }
                p.star(Parser::whitespace_or_continuation)?;
                p.star(|p| Ok(p.hierarchy_part_name()? && p.star(Parser::whitespace_or_continuation)?))?;
                p.eol();
                Ok(true)
            },
            |p, _| {
                let node = take(&mut p.s.current_node);
                p.s.parsed_model.hierarchy_nodes.entry(p.s.current_node_idx).or_insert(node);
                Ok(())
            },
        )
    }

    /// `DEFINE_STRING_ACTION`: a rule whose action moves the current string into the part.
    fn string_rule(
        &mut self,
        body: impl FnOnce(&mut Parser) -> Match,
        store: impl FnOnce(&mut State, String),
    ) -> Match {
        self.rule(body, |p, _| {
            let text = p.take_string();
            store(&mut p.s, text);
            Ok(())
        })
    }

    fn part_name_filter(&mut self) -> Match {
        Ok(self.spaced_ch(b"(")? || self.spaced_ch(b":")? || self.spaced_ch(b";")?)
    }

    fn part_header(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol() && p.one(b".")) {
                return Ok(false);
            }
            p.must(
                |p| p.string_rule(|p| p.string_excluding(Parser::part_name_filter), |s, t| s.current_part.name = t),
                "CADSTAR_PARTS_LIB::PART_NAME",
            )?;
            p.opt(|p| p.string_rule(Parser::string_in_brackets, |s, t| s.current_part.number = Some(t)))?;
            p.opt(|p| {
                Ok(p.spaced_ch(b":")?
                    && p.string_rule(|p| p.string_excluding(|p| p.spaced_ch(b";")), |s, t| s.current_part.version = Some(t))?)
            })?;
            p.opt(|p| {
                Ok(p.spaced_ch(b";")?
                    && p.string_rule(|p| p.string_excluding(|_| Ok(false)), |s, t| s.current_part.description = Some(t))?)
            })?;
            p.eol();
            Ok(true)
        })
    }

    fn part_pcb_component(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol()
                && p.string_rule(|p| p.string_excluding(|p| p.spaced_ch(b"(")), |s, t| s.current_part.pcb_component = t)?)
            {
                return Ok(false);
            }
            p.opt(|p| p.string_rule(Parser::string_in_brackets, |s, t| s.current_part.pcb_alternate = Some(t)))?;
            p.eol();
            Ok(true)
        })
    }

    /// `DECLARE_SINGLE_MATCH_RULE`: a line that a part may have once.
    fn single_match_rule(
        &mut self,
        name: &'static str,
        body: impl FnOnce(&mut Parser) -> Match,
        extra: impl FnOnce(&mut State),
    ) -> Match {
        self.rule(body, |p, start| {
            if !p.s.current_elements_parsed.insert(name) {
                return Err(Parser::error(format!("{name} was already defined for this part!"), start));
            }
            extra(&mut p.s);
            Ok(())
        })
    }

    /// `bol`, the keyword, `plus<WHITESPACE>`, a value line stored by `store`, `opt<eol>`.
    fn keyword_value_line(&mut self, keyword: &str, store: fn(&mut State, String)) -> Match {
        if !(self.bol() && self.istring(keyword) && self.plus_whitespace()) {
            return Ok(false);
        }
        if !self.string_rule(|p| p.string_excluding(|_| Ok(false)), store)? {
            return Ok(false);
        }
        self.eol();
        Ok(true)
    }

    fn part_value(&mut self) -> Match {
        self.single_match_rule("PART_VALUE", |p| p.keyword_value_line("*VALUE", |s, t| s.current_part.value = Some(t)), |_| {})
    }

    fn pinnum(&mut self) -> Match {
        self.rule(
            |p| Ok(p.digits()),
            |p, start| {
                p.s.current_long = p.long_at(start);
                Ok(())
            },
        )
    }

    fn alnum(&mut self) -> Match {
        Ok(self.class(|c| c.is_ascii_alphanumeric()))
    }

    fn pin_names_list(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol() && p.istring("*PNM")) {
                return Ok(false);
            }
            let entries = p.plus(|p| {
                p.rule(
                    |p| {
                        Ok(p.plus(Parser::whitespace_or_continuation)?
                            && p.pinnum()?
                            && p.one(b"=")
                            && p.rule(
                                |p| p.rep_min_max(1, 10, Parser::alnum),
                                |p, start| {
                                    p.s.current_string = p.text(start);
                                    Ok(())
                                },
                            )?)
                    },
                    |p, _| {
                        let name = p.take_string();
                        p.s.current_part.pin_names_map.entry(p.s.current_long).or_insert(name);
                        Ok(())
                    },
                )
            })?;
            p.eol();
            Ok(entries)
        })
    }

    fn pin_labels_list(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol() && p.istring("*PLB")) {
                return Ok(false);
            }
            let entries = p.plus(|p| {
                p.rule(
                    |p| {
                        Ok(p.plus(Parser::whitespace_or_continuation)?
                            && p.pinnum()?
                            && p.one(b"=")
                            && (p.quoted_string()? || p.string_excluding(|p| Ok(p.whitespace()))?))
                    },
                    |p, _| {
                        let label = p.take_string();
                        p.s.current_part.pin_labels_map.entry(p.s.current_long).or_insert(label);
                        Ok(())
                    },
                )
            })?;
            p.eol();
            Ok(entries)
        })
    }

    fn equivalent_pin(&mut self) -> Match {
        self.rule(
            |p| Ok(p.digits()),
            |p, start| {
                let pin = p.long_at(start);
                p.s.current_pin_equivalence_group.push(pin);
                Ok(())
            },
        )
    }

    fn equivalent_pins_group(&mut self) -> Match {
        self.rule(
            |p| {
                Ok(p.plus(Parser::whitespace_or_continuation)?
                    && p.equivalent_pin()?
                    && p.plus(|p| Ok(p.one(b"=") && p.star(Parser::whitespace_or_continuation)? && p.equivalent_pin()?))?)
            },
            |p, _| {
                let group = take(&mut p.s.current_pin_equivalence_group);
                p.s.current_part.pin_equivalences.push(group);
                Ok(())
            },
        )
    }

    fn pin_equivalences(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol() && p.istring("*EQU") && p.equivalent_pins_group()?) {
                return Ok(false);
            }
            p.star(|p| Ok(p.one(b",") && p.equivalent_pins_group()?))?;
            p.eol();
            Ok(true)
        })
    }

    fn sym_line(&mut self) -> Match {
        self.attempt(|p| {
            if !(p.bol() && p.istring("*SYM")) {
                return Ok(false);
            }
            p.star_whitespace();
            p.opt(|p| p.string_rule(|p| p.string_excluding(|_| Ok(false)), |s, t| s.current_swap_group.name = Some(t)))?;
            p.eol();
            Ok(true)
        })
    }

    fn gate_pins_list(&mut self) -> Match {
        self.attempt(|p| {
            Ok(p.plus_whitespace()
                && p.equivalent_pin()?
                && p.star(|p| Ok(p.plus(Parser::whitespace_or_continuation)? && p.equivalent_pin()?))?)
        })
    }

    fn swap_gate(&mut self, keyword: &str) -> Match {
        self.rule(
            |p| {
                if !(p.bol() && p.istring(keyword) && p.gate_pins_list()?) {
                    return Ok(false);
                }
                p.eol();
                Ok(true)
            },
            |p, _| {
                let gate = take(&mut p.s.current_pin_equivalence_group);
                p.s.current_swap_group.gates.push(gate);
                Ok(())
            },
        )
    }

    fn swap_group(&mut self, keyword: &'static str, store: fn(&mut CadstarPartEntry) -> &mut Vec<CadstarSwapGroup>) -> Match {
        self.rule(
            |p| Ok(p.sym_line()? && p.plus(|p| p.swap_gate(keyword))?),
            |p, _| {
                let group = take(&mut p.s.current_swap_group);
                store(&mut p.s.current_part).push(group);
                Ok(())
            },
        )
    }

    fn flag_line(&mut self, name: &'static str, keyword: &str, extra: fn(&mut State)) -> Match {
        self.single_match_rule(
            name,
            |p| {
                if !(p.bol() && p.istring(keyword)) {
                    return Ok(false);
                }
                p.eol();
                Ok(true)
            },
            extra,
        )
    }

    fn mxp_line(&mut self) -> Match {
        self.single_match_rule(
            "MXP_LINE",
            |p| {
                if !(p.bol() && p.istring("*MXP") && p.plus_whitespace()) {
                    return Ok(false);
                }
                let count = p.rule(
                    |p| Ok(p.digits()),
                    |p, start| {
                        p.s.current_part.max_pin_count = Some(p.long_at(start));
                        Ok(())
                    },
                )?;
                if count {
                    p.eol();
                }
                Ok(count)
            },
            |_| {},
        )
    }

    fn spi_line(&mut self) -> Match {
        self.single_match_rule(
            "SPI_LINE",
            |p| {
                if !(p.bol() && p.istring("*SPI") && p.plus_whitespace()) {
                    return Ok(false);
                }
                p.opt(|p| p.string_rule(Parser::string_in_brackets, |s, t| s.current_part.spice_part_name = Some(t)))?;
                p.star_whitespace();
                let model = p.string_rule(
                    |p| Ok(p.quoted_string()? || p.string_excluding(|_| Ok(false))?),
                    |s, t| s.current_part.spice_model = Some(t),
                )?;
                if model {
                    p.eol();
                }
                Ok(model)
            },
            |_| {},
        )
    }

    fn pac_line(&mut self) -> Match {
        self.single_match_rule(
            "PAC_LINE",
            |p| {
                if !(p.bol() && p.istring("*PAC") && p.plus_whitespace()) {
                    return Ok(false);
                }
                p.opt(|p| p.string_rule(Parser::string_in_brackets, |s, t| s.current_part.acceptance_part_name = Some(t)))?;
                if !(p.plus_whitespace()
                    && p.string_rule(|p| p.string_excluding(|_| Ok(false)), |s, t| s.current_part.acceptance_text = Some(t))?)
                {
                    return Ok(false);
                }
                p.eol();
                Ok(true)
            },
            |_| {},
        )
    }

    fn user_part_attribute(&mut self) -> Match {
        self.rule(
            |p| {
                if !(p.bol()
                    && p.one(b"*")
                    && p.string_rule(
                        |p| Ok(p.quoted_string()? || p.string_excluding(|p| Ok(p.whitespace()))?),
                        |s, t| s.current_attr_name = t,
                    )?
                    && p.plus_whitespace()
                    && p.string_excluding(|_| Ok(false))?)
                {
                    return Ok(false);
                }
                p.eol();
                Ok(true)
            },
            |p, start| {
                let name = p.s.current_attr_name.clone();
                if p.s.current_part.user_attributes.contains_key(&name) {
                    return Err(Parser::error(format!("Duplicate attribute name '{name}'"), start));
                }
                if RESERVED_WORDS_STAR_LINES.contains(&name.as_str()) {
                    return Err(Parser::error(
                        format!(
                            "Invalid use of in-built attribute name '{name}'. Either the attribute was already defined \
                             for this part or it has an unexpected syntax."
                        ),
                        start,
                    ));
                }
                let value = p.take_string();
                p.s.current_part.user_attributes.insert(name, value);
                p.s.current_attr_name.clear();
                Ok(())
            },
        )
    }

    /// `GENERIC_ATTRIBUTE` with `DEFINE_ATTRIBUTE_ACTION`.
    fn generic_attribute(
        &mut self,
        start_token: u8,
        store: fn(&mut CadstarPartEntry) -> &mut BTreeMap<String, CadstarAttributeValue>,
    ) -> Match {
        self.rule(
            |p| {
                Ok(p.bol()
                    && p.one(&[start_token])
                    && p.opt(|p| {
                        p.rule(
                            |p| Ok(p.one(b"!")),
                            |p, _| {
                                p.s.read_only = true;
                                Ok(())
                            },
                        )
                    })?
                    && p.string_rule(
                        |p| Ok(p.quoted_string()? || p.string_excluding(|p| p.spaced_ch(b"("))?),
                        |s, t| s.current_attr_name = t,
                    )?
                    && p.string_in_brackets_eolf()?)
            },
            |p, start| {
                let name = take(&mut p.s.current_attr_name);
                if store(&mut p.s.current_part).contains_key(&name) {
                    return Err(Parser::error(format!("Duplicate attribute name '{name}'"), start));
                }
                let value = CadstarAttributeValue { read_only: p.s.read_only, value: p.take_string() };
                store(&mut p.s.current_part).insert(name, value);
                p.s.read_only = false;
                Ok(())
            },
        )
    }

    fn pin_type(&mut self) -> Match {
        self.rule(
            |p| {
                while p.class(|c| c.is_ascii_alphabetic()) {}
                Ok(true)
            },
            |p, start| {
                let token = p.text(start);
                p.s.current_pin.pin_type = match token.as_str() {
                    "U" => CadstarPinType::Uncommitted,
                    "I" => CadstarPinType::PinInput,
                    "N" => CadstarPinType::OutputNotOr,
                    "Y" => CadstarPinType::OutputOr,
                    "Q" => CadstarPinType::OutputNotNormOr,
                    "P" => CadstarPinType::Power,
                    "G" => CadstarPinType::Ground,
                    "T" => CadstarPinType::TristateBidir,
                    "TI" => CadstarPinType::TristateInput,
                    "TD" => CadstarPinType::TristateDriver,
                    _ => return Err(Parser::error(format!("Unexpected pin type '{token}'"), start)),
                };
                Ok(())
            },
        )
    }

    fn pin_entry(&mut self) -> Match {
        self.rule(
            |p| {
                let identifier = p.rule(
                    |p| Ok(p.digits()),
                    |p, start| {
                        p.s.current_pin.identifier = p.long_at(start);
                        Ok(())
                    },
                )?;
                if !(identifier && p.one(b".")) {
                    return Ok(false);
                }
                let position = p.rule(
                    |p| Ok(p.class(|c| (b'0'..=b'3').contains(&c))),
                    |p, start| {
                        p.s.current_pin.position = CadstarPinPosition::from_long(p.long_at(start));
                        Ok(())
                    },
                )?;
                if !position {
                    return Ok(false);
                }
                p.opt(|p| Ok(p.one(b"!") && p.pin_type()?))?;
                p.opt(|p| {
                    Ok(p.one(b":")
                        && p.rule(
                            |p| Ok(p.digits()),
                            |p, start| {
                                p.s.current_pin.loading = Some(p.long_at(start));
                                Ok(())
                            },
                        )?)
                })?;
                Ok(true)
            },
            |p, _| {
                let pin = take(&mut p.s.current_pin);
                p.s.current_pin_list.push(pin);
                Ok(())
            },
        )
    }

    fn pin_list(&mut self) -> Match {
        self.plus(|p| {
            if !p.pin_entry()? {
                return Ok(false);
            }
            p.star_whitespace();
            p.opt(Parser::line_continuation)
        })
    }

    fn symbol_entry(&mut self) -> Match {
        self.rule(
            |p| {
                let name = p.string_rule(
                    |p| Ok(p.quoted_string()? || p.string_excluding(|p| p.spaced_ch(b"("))?),
                    |s, t| s.current_symbol.symbol_name = t,
                )?;
                if !name {
                    return Ok(false);
                }
                p.opt(|p| p.string_rule(Parser::string_in_brackets, |s, t| s.current_symbol.symbol_alternate_name = Some(t)))?;
                p.eol();
                if !p.pin_list()? {
                    return Ok(false);
                }
                p.eol();
                Ok(true)
            },
            |p, _| {
                p.s.current_symbol.pins = take(&mut p.s.current_pin_list);
                let symbol = take(&mut p.s.current_symbol);
                p.s.current_part.symbols.push(symbol);
                Ok(())
            },
        )
    }

    fn hidden_pin_entry(&mut self) -> Match {
        self.rule(
            |p| {
                let signal = p.string_rule(
                    |p| Ok(p.one(b"/") && p.string_excluding(|p| Ok(p.whitespace()))?),
                    |s, t| s.current_signal_name = t,
                )?;
                if !(signal && p.plus_whitespace() && p.pin_list()?) {
                    return Ok(false);
                }
                p.eol();
                Ok(true)
            },
            |p, _| {
                let signal = take(&mut p.s.current_signal_name);
                let pins = take(&mut p.s.current_pin_list);
                p.s.current_part.hidden_pins.entry(signal).or_insert(pins);
                Ok(())
            },
        )
    }

    fn part_line(&mut self) -> Match {
        Ok(self.part_value()?
            || self.pin_names_list()?
            || self.pin_labels_list()?
            || self.pin_equivalences()?
            || self.swap_group("*INT", |part| &mut part.internal_swap_group)?
            || self.swap_group("*EXT", |part| &mut part.external_swap_group)?
            || self.single_match_rule("DFN_LINE", |p| p.keyword_value_line("*DFN", |s, t| s.current_part.part_definition_name = Some(t)), |_| {})?
            || self.flag_line("NGS_LINE", "*NGS", |s| s.current_part.gate_swapping_allowed = false)?
            || self.flag_line("NPV_LINE", "*NPV", |s| s.current_part.pins_visible = false)?
            || self.single_match_rule("STM_LINE", |p| p.keyword_value_line("*STM", |s, t| s.current_part.component_stem = t), |_| {})?
            || self.mxp_line()?
            || self.spi_line()?
            || self.pac_line()?
            || self.user_part_attribute()?
            || self.generic_attribute(b'$', |part| &mut part.sch_attributes)?
            || self.generic_attribute(b'%', |part| &mut part.pcb_attributes)?
            || self.generic_attribute(b'~', |part| &mut part.part_attributes)?
            || self.generic_attribute(b'@', |part| &mut part.sch_and_pcb_attributes)?)
    }

    fn part_entry(&mut self) -> Match {
        self.rule(
            |p| {
                if !(p.part_header()? && p.part_pcb_component()?) {
                    return Ok(false);
                }
                p.star(Parser::part_line)?;
                p.star(Parser::symbol_entry)?;
                p.star(Parser::hidden_pin_entry)
            },
            |p, _| {
                let part = take(&mut p.s.current_part);
                p.s.parsed_model.part_entries.push(part);
                p.s.current_elements_parsed.clear();
                Ok(())
            },
        )
    }

    /// `GRAMMAR`.
    fn grammar(&mut self) -> Result<(), ParseError> {
        self.opt(Parser::format)?;
        self.star(|p| Ok(p.star(Parser::empty_line)? && p.hierarchy_node_entry()?))?;
        self.must(
            |p| {
                p.plus(|p| {
                    if !(p.part_entry()? || p.empty_line()?) {
                        return Ok(false);
                    }
                    p.eol();
                    Ok(true)
                })
            },
            "tao::pegtl::plus<tao::pegtl::sor<CADSTAR_PARTS_LIB::PART_ENTRY,CADSTAR_PARTS_LIB::EMPTY_LINE>,tao::pegtl::opt<tao::pegtl::ascii::eol>>",
        )?;
        self.opt(|p| {
            if !p.istring(".END") {
                return Ok(false);
            }
            p.eol();
            Ok(true)
        })?;
        self.star(Parser::empty_line)?;
        self.must(|p| Ok(p.eof()), "tao::pegtl::eof")
    }

    /// `VALID_HEADER`.
    fn valid_header(&mut self) -> Match {
        Ok(self.format()? || self.attempt(|p| Ok(p.rep_min_max(0, 5, Parser::empty_line)? && p.part_header()?))?)
    }

    /// What `readCadstarHelper` prints on `std::cerr` for a parse error.
    fn error_report(&self, error: &ParseError) -> String {
        let line_start = self.input[..error.position].iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
        let line = 1 + self.input[..error.position].iter().filter(|&&c| c == b'\n').count();
        let column = error.position - line_start + 1;
        let mut line_end = line_start;
        while line_end < self.input.len()
            && self.input[line_end] != b'\n'
            && self.input.get(line_end..line_end + 2) != Some(b"\r\n")
        {
            line_end += 1;
        }
        let text = String::from_utf8_lossy(&self.input[line_start..line_end]);
        format!("Error at line {line}, column {column}\n{text}\n{:>column$}\n{}\n", "^", error.message)
    }
}

/// `CADSTAR_PARTS_LIB_PARSER::CheckContentHeader`.
pub fn check_content_header(source: &[u8]) -> bool {
    Parser::new(source.to_vec(), false).valid_header().unwrap_or(false)
}

/// `CADSTAR_PARTS_LIB_PARSER::CheckFileHeader`.
pub fn check_file_header(path: &Path) -> bool {
    std::fs::read(path).is_ok_and(|bytes| check_content_header(&bytes))
}

/// `CADSTAR_PARTS_LIB_PARSER::ReadContent`: the model, which holds the parts read before a parse error, and the text
/// that KiCad prints on `std::cerr` for that error.
pub fn read_content(source: &[u8]) -> (CadstarPartsLibModel, Option<String>) {
    let mut parser = Parser::new(source.to_vec(), true);
    let report = parser.grammar().err().map(|error| parser.error_report(&error));
    (parser.s.parsed_model, report)
}

/// `CADSTAR_PARTS_LIB_PARSER::ReadFile`. A file that cannot be read is an empty input.
pub fn read_file(path: &Path) -> (CadstarPartsLibModel, Option<String>) {
    read_content(&std::fs::read(path).unwrap_or_default())
}
