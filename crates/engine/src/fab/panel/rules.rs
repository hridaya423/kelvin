use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;

use crate::libeval::units::wild_compare_string;
use crate::libeval::value::Value;
use crate::pcb::board::Board;
use crate::pcb::expr::functions::{in_pair_named, sniff_kiid};
use crate::pcb::expr::resolver::net_class_value;
use crate::pcb::net_settings::NetSettings;
use crate::pcb::netclass::NetClass;
use crate::project::project_file::ProjectFile;

use super::super::FabError;
use super::build::renamed;
use super::{Plan, Source, invalid};

#[derive(Clone, Copy, PartialEq)]
enum Domain {
    Net,
    Class,
    HasClass,
    ExactClass,
    DiffPair,
    Footprint,
    Reference,
    Endpoint,
}

struct Names {
    nets: BTreeSet<String>,
    classes: HashMap<String, Arc<NetClass>>,
    footprints: Vec<(String, String)>,
    pads: Vec<(String, String)>,
}

fn literal(text: &str) -> Value {
    Value::from_string(text, text.contains('?') || text.contains('*'))
}

impl Names {
    fn of(board: &Board, project: Option<&ProjectFile>) -> Names {
        let settings = NetSettings::load(project, &board.legacy);
        let nets: BTreeSet<String> = board.nets.iter().cloned().collect();
        let classes = nets.iter().map(|net| (net.clone(), Arc::new(settings.effective_net_class(net)))).collect();
        let footprints = board.footprints.iter().map(|fp| (fp.reference().to_string(), fp.fpid.format())).collect();
        let pads = board.footprints.iter().flat_map(|fp| fp.pads.iter().map(|pad| (fp.reference().to_string(), pad.number.to_string()))).collect();
        Names { nets, classes, footprints, pads }
    }

    fn matched(&self, domain: Domain, pattern: &str) -> BTreeSet<String> {
        let wanted = literal(pattern);
        let nets = |test: &dyn Fn(&str) -> bool| self.nets.iter().filter(|net| test(net)).cloned().collect();
        match domain {
            Domain::Net => nets(&|net| Value::from_string(net, false).equal_to(&wanted)),
            Domain::Class => nets(&|net| net_class_value(self.classes[net].clone()).equal_to(&wanted)),
            Domain::HasClass => nets(&|net| self.classes[net].contains_netclass_with_name(pattern)),
            Domain::ExactClass => nets(&|net| self.classes[net].name() == pattern),
            Domain::DiffPair => nets(&|net| in_pair_named(|name| self.nets.contains(name), net, pattern)),
            Domain::Footprint => self
                .footprints
                .iter()
                .filter(|(reference, fpid)| wild_compare_string(pattern, reference, true) || (pattern.contains(':') && wild_compare_string(pattern, fpid, true)))
                .map(|(reference, _)| reference.clone())
                .collect(),
            Domain::Reference => self.footprints.iter().filter(|(reference, _)| Value::from_string(reference, false).equal_to(&wanted)).map(|(reference, _)| reference.clone()).collect(),
            Domain::Endpoint => self
                .pads
                .iter()
                .flat_map(|(reference, number)| [(reference, ""), (reference, number.as_str())])
                .filter(|(reference, number)| {
                    let name = if number.is_empty() { (*reference).clone() } else { format!("{reference}-{number}") };
                    wild_compare_string(pattern, &name, false)
                })
                .map(|(reference, number)| format!("{reference}\t{number}"))
                .collect(),
        }
    }
}

fn image(domain: Domain, id: &str, number: usize) -> String {
    match domain {
        Domain::Footprint | Domain::Reference => format!("{id}_{number}"),
        Domain::Endpoint => {
            let (reference, pad) = id.split_once('\t').unwrap_or((id, ""));
            format!("{reference}_{number}\t{pad}")
        }
        _ => renamed(id, number),
    }
}

struct Carried<'a> {
    own: Vec<Names>,
    panel: Names,
    sources: &'a [Source<'a>],
    placed: Vec<usize>,
}

struct Found {
    patterns: Vec<String>,
    shared_netless: bool,
}

impl Carried<'_> {
    fn expected(&self, domain: Domain, pattern: &str, applies: &[usize]) -> BTreeSet<String> {
        let mut expected = BTreeSet::new();
        for &source in applies {
            let matched = self.own[source].matched(domain, pattern);
            for (index, &placed) in self.placed.iter().enumerate() {
                if placed == source {
                    expected.extend(matched.iter().map(|id| image(domain, id, index + 1)));
                }
            }
        }
        let present = self.panel.matched(domain, "*");
        if matches!(domain, Domain::Footprint | Domain::Reference | Domain::Endpoint) {
            expected.retain(|id| present.contains(id));
        } else {
            expected.retain(|id| self.panel.nets.contains(id));
        }
        expected
    }

    fn candidates(&self, domain: Domain, pattern: &str, applies: &[usize]) -> Vec<Vec<String>> {
        let numbered = |number: &str| match domain {
            Domain::Net | Domain::DiffPair => match pattern.strip_prefix("unconnected-(") {
                Some(rest) => format!("unconnected-(B{number}-{rest}"),
                None => format!("B{number}-{pattern}"),
            },
            Domain::Footprint | Domain::Reference => format!("{pattern}_{number}"),
            Domain::Endpoint => match pattern.rsplit_once('-') {
                Some((head, tail)) => format!("{head}_{number}-{tail}"),
                None => format!("{pattern}_{number}"),
            },
            Domain::Class | Domain::HasClass | Domain::ExactClass => pattern.to_string(),
        };
        let mut candidates = vec![vec![pattern.to_string()]];
        if matches!(domain, Domain::Class | Domain::HasClass | Domain::ExactClass) {
            let mut aliased = vec![pattern.to_string()];
            aliased.extend(applies.iter().skip_while(|&&source| source == 0).map(|&source| format!("{pattern}_{}", self.sources[source].name)));
            candidates.push(aliased.clone());
            candidates.push(aliased.split_off(1));
        } else {
            candidates.push(vec![numbered("*")]);
            candidates.push(self.placed.iter().enumerate().filter(|(_, source)| applies.contains(source)).map(|(index, _)| numbered(&(index + 1).to_string())).collect());
        }
        candidates.retain(|candidate| !candidate.is_empty());
        candidates
    }

    fn rewrite(&self, domain: Domain, pattern: &str, applies: &[usize]) -> Option<Found> {
        let expected = self.expected(domain, pattern, applies);
        let shared_netless = expected.contains("");
        self.candidates(domain, pattern, applies)
            .into_iter()
            .find(|candidate| {
                let actual: BTreeSet<String> = candidate.iter().flat_map(|pattern| self.panel.matched(domain, pattern)).collect();
                actual == expected
            })
            .map(|patterns| Found { patterns, shared_netless })
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Name(String),
    Text(String),
    Other(String),
}

struct Lexed {
    token: Token,
    at: Range<usize>,
}

fn lex(condition: &str) -> Option<Vec<Lexed>> {
    let mut tokens = Vec::new();
    let mut chars = condition.char_indices().peekable();
    let name = |c: char| c.is_alphanumeric() || c == '_';
    while let Some((start, first)) = chars.next() {
        if first.is_whitespace() {
            continue;
        }
        let mut end = start + first.len_utf8();
        let token = if first == '\'' {
            let mut text = String::new();
            loop {
                let (at, c) = chars.next()?;
                end = at + c.len_utf8();
                match c {
                    '\'' => break,
                    '\\' if chars.peek().is_some_and(|&(_, next)| next == '\'') => {
                        text.push('\'');
                        chars.next();
                    }
                    other => text.push(other),
                }
            }
            Token::Text(text)
        } else if name(first) {
            let number = first.is_ascii_digit();
            while let Some(&(at, c)) = chars.peek() {
                if !(name(c) || (number && c == '.')) {
                    break;
                }
                end = at + c.len_utf8();
                chars.next();
            }
            let text = condition[start..end].to_string();
            if number { Token::Other(text) } else { Token::Name(text) }
        } else {
            if let Some(&(at, next)) = chars.peek()
                && matches!((first, next), ('=', '=') | ('!', '=') | ('<', '=') | ('>', '=') | ('&', '&') | ('|', '|'))
            {
                end = at + next.len_utf8();
                chars.next();
            }
            Token::Other(condition[start..end].to_string())
        };
        tokens.push(Lexed { token, at: start..end });
    }
    Some(tokens)
}

fn other<'a>(tokens: &'a [Lexed], index: usize) -> &'a str {
    match tokens.get(index).map(|lexed| &lexed.token) {
        Some(Token::Other(text)) => text,
        _ => "",
    }
}

fn text(tokens: &[Lexed], index: usize) -> Option<&str> {
    match tokens.get(index).map(|lexed| &lexed.token) {
        Some(Token::Text(text)) => Some(text),
        _ => None,
    }
}

fn quoted(pattern: &str) -> String {
    format!("'{}'", pattern.replace('\'', "\\'"))
}

fn property_domain(field: &str) -> Result<Option<Domain>, String> {
    let moved = ["position", "start", "end", "origin", "center", "mid"].iter().any(|start| field.starts_with(start)) && (field.ends_with("_x") || field.ends_with("_y"));
    match field {
        "netname" | "net_name" | "net" => Ok(Some(Domain::Net)),
        "netclass" | "net_class" => Ok(Some(Domain::Class)),
        "reference" => Ok(Some(Domain::Reference)),
        "parent" | "uuid" | "netcode" | "net_code" | "orientation" => Err(format!("the panel changes the property {field}")),
        _ if moved => Err("the panel moves the items, so a position means something else there".to_string()),
        _ => Ok(None),
    }
}

struct Rewritten {
    condition: String,
    confined: bool,
}

fn condition(carried: &Carried, source: &str, applies: &[usize]) -> Result<Rewritten, String> {
    if source.contains("${") && !source.to_uppercase().contains("${CLASS:") {
        return Err("it uses a text variable".to_string());
    }
    let tokens = lex(source).ok_or("its condition has an unfinished string")?;
    let mut edits: Vec<(Range<usize>, String)> = Vec::new();
    let mut confining = false;
    let find = |domain: Domain, pattern: &str| {
        carried.rewrite(domain, pattern, applies).ok_or_else(|| format!("'{pattern}' cannot be named on the panel without matching other items"))
    };
    for index in 0..tokens.len() {
        let Token::Name(variable) = &tokens[index].token else { continue };
        if other(&tokens, index + 1) != "." || !matches!(variable.as_str(), "A" | "B" | "AB") {
            continue;
        }
        let Some(Lexed { token: Token::Name(field), .. }) = tokens.get(index + 2) else { continue };
        let lower = field.to_lowercase();
        let start = tokens[index].at.start;
        if other(&tokens, index + 3) == "(" {
            let mut arguments = Vec::new();
            let mut close = index + 4;
            while other(&tokens, close) != ")" {
                match tokens.get(close).map(|lexed| &lexed.token) {
                    Some(Token::Text(argument)) => arguments.push(argument.clone()),
                    Some(Token::Other(comma)) if comma == "," => {}
                    _ => return Err(format!("the argument of {field}() is not a plain string")),
                }
                close += 1;
            }
            let domain = match lower.as_str() {
                "indiffpair" => Domain::DiffPair,
                "hasnetclass" => Domain::HasClass,
                "hasexactnetclass" => Domain::ExactClass,
                "memberoffootprint" | "intersectscourtyard" | "intersectsfrontcourtyard" | "intersectsbackcourtyard" | "insidecourtyard" | "insidefrontcourtyard" | "insidebackcourtyard" => Domain::Footprint,
                "fromto" => Domain::Endpoint,
                "insidearea" | "intersectsarea" | "intersectskeepout" | "enclosedbyarea" => {
                    if arguments.iter().any(|argument| sniff_kiid(argument)) {
                        return Err("it names an area by its id, and the panel's areas have new ids".to_string());
                    }
                    continue;
                }
                "getfield" => {
                    if arguments.iter().any(|argument| argument.eq_ignore_ascii_case("reference")) {
                        return Err("it reads the reference field, which the panel renames".to_string());
                    }
                    continue;
                }
                "existsonlayer" | "isplated" | "ismicrovia" | "isblindvia" | "isburiedvia" | "isblindburiedvia" | "memberof" | "memberofgroup" | "memberofsheet" | "memberofsheetorchildren" | "iscoupleddiffpair" | "hascomponentclass" => continue,
                _ => return Err(format!("{field}() is not a function Kelvin knows how to carry")),
            };
            if domain == Domain::Footprint && arguments.iter().all(|argument| matches!(argument.as_str(), "A" | "B") || argument.to_uppercase().starts_with("${CLASS:")) {
                continue;
            }
            let wanted = if domain == Domain::Endpoint { 2 } else { 1 };
            if arguments.len() != wanted {
                return Err(format!("{field}() needs {wanted} arguments"));
            }
            let found = arguments.iter().map(|argument| find(domain, argument)).collect::<Result<Vec<_>, _>>()?;
            confining |= !matches!(other(&tokens, close + 1), "==" | "!=") && found.iter().all(|found| !found.shared_netless);
            if found.iter().zip(&arguments).any(|(found, argument)| found.patterns != [argument.clone()]) {
                let count = found.iter().map(|found| found.patterns.len()).max().unwrap_or(1);
                if found.iter().any(|found| found.patterns.len() != 1 && found.patterns.len() != count) {
                    return Err(format!("the two ends of {field}() cannot be paired on the panel"));
                }
                let calls: Vec<String> = (0..count)
                    .map(|at| {
                        let listed: Vec<String> = found.iter().map(|found| quoted(&found.patterns[at.min(found.patterns.len() - 1)])).collect();
                        format!("{variable}.{field}({})", listed.join(", "))
                    })
                    .collect();
                let replacement = if calls.len() == 1 { calls[0].clone() } else { format!("({})", calls.join(" || ")) };
                edits.push((start..tokens[close].at.end, replacement));
            }
            continue;
        }
        if index >= 2 && matches!(other(&tokens, index - 1), "==" | "!=") && text(&tokens, index - 2).is_some() && property_domain(&lower)?.is_some() {
            return Err(format!("write {variable}.{field} on the left of the comparison"));
        }
        let Some(domain) = property_domain(&lower)? else { continue };
        let operator = other(&tokens, index + 3);
        let Some(pattern) = text(&tokens, index + 4) else {
            if matches!(tokens.get(index + 4).map(|lexed| &lexed.token), Some(Token::Other(_))) && matches!(operator, "==" | "!=") {
                return Err(format!("{variable}.{field} is compared with something that is not a string"));
            }
            continue;
        };
        if !matches!(operator, "==" | "!=") {
            return Err(format!("{variable}.{field} is used with {operator}"));
        }
        let found = find(domain, pattern)?;
        confining |= operator == "==" && !found.shared_netless;
        if found.patterns != [pattern.to_string()] {
            let tests: Vec<String> = found.patterns.iter().map(|pattern| format!("{variable}.{field} {operator} {}", quoted(pattern))).collect();
            let joined = if operator == "==" { " || " } else { " && " };
            let replacement = if tests.len() == 1 { tests[0].clone() } else { format!("({})", tests.join(joined)) };
            edits.push((start..tokens[index + 4].at.end, replacement));
        }
    }
    let branches = tokens.iter().any(|lexed| matches!(&lexed.token, Token::Other(op) if op == "||" || op == "!"));
    let mut written = source.to_string();
    for (range, replacement) in edits.into_iter().rev() {
        written.replace_range(range, &replacement);
    }
    Ok(Rewritten { condition: written, confined: confining && !branches })
}

#[derive(Debug)]
enum Node {
    Open(usize),
    Close(usize),
    Word(String, Range<usize>),
}

fn scan(file: &str) -> Option<Vec<Node>> {
    let mut nodes = Vec::new();
    let mut chars = file.char_indices().peekable();
    let mut line_start = true;
    while let Some((start, c)) = chars.next() {
        if c == '\n' {
            line_start = true;
        } else if c.is_whitespace() {
        } else if c == '#' && line_start {
            while chars.peek().is_some_and(|&(_, c)| c != '\n') {
                chars.next();
            }
        } else {
            line_start = false;
            match c {
                '(' => nodes.push(Node::Open(start)),
                ')' => nodes.push(Node::Close(start + 1)),
                '"' => {
                    let mut text = String::new();
                    let end = loop {
                        let (at, c) = chars.next()?;
                        match c {
                            '"' => break at + 1,
                            '\\' => match chars.next()?.1 {
                                escaped @ ('"' | '\\') => text.push(escaped),
                                _ => return None,
                            },
                            other => text.push(other),
                        }
                    };
                    nodes.push(Node::Word(text, start..end));
                }
                _ => {
                    let mut end = start + c.len_utf8();
                    while let Some(&(at, c)) = chars.peek() {
                        if c.is_whitespace() || matches!(c, '(' | ')' | '"') {
                            break;
                        }
                        end = at + c.len_utf8();
                        chars.next();
                    }
                    nodes.push(Node::Word(file[start..end].to_string(), start..end));
                }
            }
        }
    }
    Some(nodes)
}

struct Form {
    at: Range<usize>,
    head: String,
    name: String,
    key: Vec<String>,
    expressions: Vec<(Range<usize>, String, bool)>,
}

fn forms(file: &str) -> Option<Vec<Form>> {
    let nodes = scan(file)?;
    let mut forms = Vec::new();
    let mut open: Vec<Vec<String>> = Vec::new();
    let mut form: Option<Form> = None;
    for node in nodes {
        match node {
            Node::Open(at) => {
                if open.is_empty() {
                    form = Some(Form { at: at..at, head: String::new(), name: String::new(), key: Vec::new(), expressions: Vec::new() });
                }
                open.push(Vec::new());
                form.as_mut()?.key.push("(".to_string());
            }
            Node::Close(end) => {
                open.pop()?;
                form.as_mut()?.key.push(")".to_string());
                if open.is_empty() {
                    let mut done = form.take()?;
                    done.at.end = end;
                    forms.push(done);
                }
            }
            Node::Word(word, at) => {
                let depth = open.len();
                let list = open.last_mut()?;
                let current = form.as_mut()?;
                let head = list.first().map(String::as_str);
                if depth == 1 && head.is_none() {
                    current.head.clone_from(&word);
                } else if depth == 1 && list.len() == 1 {
                    current.name.clone_from(&word);
                }
                if depth == 2 && head == Some("condition") && list.len() == 1 {
                    current.expressions.push((at, word.clone(), true));
                } else if depth == 2 && head == Some("constraint") && list.len() == 2 && list[1] == "assertion" {
                    current.expressions.push((at, word.clone(), false));
                }
                current.key.push(word.clone());
                list.push(word);
            }
        }
    }
    open.is_empty().then_some(forms)
}

fn refused<T>(name: &str, why: &str) -> Result<T, FabError> {
    invalid(format!("the custom rule \"{name}\" cannot be carried onto the panel: {why}"))
}

fn rule(carried: &Carried, file: &str, form: &Form, applies: &[usize], mixed: bool) -> Result<String, FabError> {
    let mut edits = Vec::new();
    let mut confined = false;
    for (at, expression, is_condition) in &form.expressions {
        let rewritten = match condition(carried, expression, applies) {
            Ok(rewritten) => rewritten,
            Err(why) => return refused(&form.name, &why),
        };
        confined |= *is_condition && rewritten.confined;
        if rewritten.condition != *expression {
            edits.push((at.start - form.at.start..at.end - form.at.start, format!("\"{}\"", rewritten.condition.replace('\\', "\\\\").replace('"', "\\\""))));
        }
    }
    if mixed && applies.len() == 1 && !confined {
        let only = &carried.sources[applies[0]].name;
        return refused(&form.name, &format!("only {only} has it, and it does not test a net, class or reference that only {only} has, so on a mixed panel it would apply to the other board too"));
    }
    let mut written = file[form.at.clone()].to_string();
    for (range, replacement) in edits.into_iter().rev() {
        written.replace_range(range, &replacement);
    }
    Ok(written)
}

pub(super) fn carry(sources: &[Source], plan: &Plan, panel: &Board, project: &ProjectFile) -> Result<Option<String>, FabError> {
    if sources.iter().all(|source| source.rules.is_none()) {
        return Ok(None);
    }
    let carried = Carried {
        own: sources.iter().map(|source| Names::of(source.board, source.project)).collect(),
        panel: Names::of(panel, Some(project)),
        sources,
        placed: plan.placements.iter().map(|placement| placement.source).collect(),
    };
    let mixed = sources.len() > 1;
    let mut files = Vec::new();
    for source in sources {
        let file = source.rules.unwrap_or_default();
        let Some(all) = forms(file) else {
            return invalid(format!("the custom rules of {} cannot be read", source.name));
        };
        let mut version = None;
        let mut rules = Vec::new();
        for form in all {
            match form.head.as_str() {
                "version" => version = Some(form),
                "rule" => rules.push(form),
                other => return invalid(format!("the custom rules of {} have a ({other} ...) entry that a panel cannot carry", source.name)),
            }
        }
        files.push((file, version, rules));
    }
    if !mixed {
        let (file, _, rules) = &files[0];
        let mut written = file.to_string();
        for form in rules.iter().rev() {
            written.replace_range(form.at.clone(), &rule(&carried, file, form, &[0], false)?);
        }
        return Ok(Some(written));
    }
    let [(first_file, first_version, first), (second_file, second_version, second)] = &files[..] else {
        return invalid("a panel carries the rules of at most two boards");
    };
    let newline = if first_file.contains("\r\n") || second_file.contains("\r\n") { "\r\n" } else { "\n" };
    let mut written: Vec<String> = Vec::new();
    written.extend(first_version.as_ref().map(|form| first_file[form.at.clone()].to_string()).or_else(|| second_version.as_ref().map(|form| second_file[form.at.clone()].to_string())));
    let position: BTreeMap<&[String], usize> = second.iter().enumerate().map(|(index, form)| (form.key.as_slice(), index)).collect();
    let mut taken = 0;
    for form in first {
        match position.get(form.key.as_slice()) {
            Some(&at) => {
                if at < taken {
                    return refused(&form.name, "the two boards' files order their shared rules differently");
                }
                for own in &second[taken..at] {
                    written.push(rule(&carried, second_file, own, &[1], true)?);
                }
                written.push(rule(&carried, first_file, form, &[0, 1], true)?);
                taken = at + 1;
            }
            None => written.push(rule(&carried, first_file, form, &[0], true)?),
        }
    }
    for own in &second[taken..] {
        written.push(rule(&carried, second_file, own, &[1], true)?);
    }
    Ok(Some(format!("{}{newline}", written.join(newline))))
}
