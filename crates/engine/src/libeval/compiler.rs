// Port of KiCad 10.0.8 common/libeval_compiler/libeval_compiler.cpp (lexer, tree, Compile) and common/libeval_compiler/grammar.lemon (parser).

use super::units::{NoUnits, UnitResolver};
use super::vm::{
    EnvFamily, ErrorCallback, TR_OP_BOOL_AND, TR_OP_BOOL_NOT, TR_OP_BOOL_OR, TR_OP_ADD, TR_OP_DIV, TR_OP_EQUAL, TR_OP_GREATER,
    TR_OP_GREATER_EQUAL, TR_OP_LESS, TR_OP_LESS_EQUAL, TR_OP_MUL, TR_OP_NOT_EQUAL, TR_OP_SUB, Uop,
};

pub const TR_UNDEFINED: i32 = 0;
pub const TR_NUMBER: i32 = 1;
pub const TR_IDENTIFIER: i32 = 2;
pub const TR_ASSIGN: i32 = 3;
pub const TR_STRUCT_REF: i32 = 4;
pub const TR_STRING: i32 = 5;
pub const TR_UNIT: i32 = 6;
pub const TR_ARG_LIST: i32 = 7;
pub const TR_NULL: i32 = 8;

const YYSTACKDEPTH: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompilationStage {
    Parse,
    Codegen,
    Runtime,
}

#[derive(Debug, Clone)]
pub struct ErrorStatus {
    pub pending_error: bool,
    pub stage: CompilationStage,
    pub message: String,
    pub src_pos: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tok {
    Ends,
    Value,
    Unit,
    Str,
    Identifier,
    Plus,
    Minus,
    Mult,
    Divide,
    LessThan,
    GreaterThan,
    LessEqual,
    GreaterEqual,
    Equal,
    NotEqual,
    BoolAnd,
    BoolOr,
    BoolNot,
    ParenL,
    ParenR,
    Semcol,
    StructRef,
    Comma,
}

#[derive(Debug, Clone)]
struct Token {
    tok: Tok,
    text: Option<String>,
    idx: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Assoc {
    Left,
    Right,
    Nonassoc,
}

type Context = Option<(i32, Assoc)>;

fn infix(tok: Tok) -> Option<(i32, Assoc, i32)> {
    Some(match tok {
        Tok::Comma => (2, Assoc::Left, TR_ARG_LIST),
        Tok::BoolAnd => (3, Assoc::Left, TR_OP_BOOL_AND),
        Tok::BoolOr => (4, Assoc::Left, TR_OP_BOOL_OR),
        Tok::LessThan => (6, Assoc::Nonassoc, TR_OP_LESS),
        Tok::GreaterThan => (6, Assoc::Nonassoc, TR_OP_GREATER),
        Tok::LessEqual => (6, Assoc::Nonassoc, TR_OP_LESS_EQUAL),
        Tok::GreaterEqual => (6, Assoc::Nonassoc, TR_OP_GREATER_EQUAL),
        Tok::Equal => (6, Assoc::Nonassoc, TR_OP_EQUAL),
        Tok::NotEqual => (6, Assoc::Nonassoc, TR_OP_NOT_EQUAL),
        Tok::Plus => (8, Assoc::Left, TR_OP_ADD),
        Tok::Minus => (8, Assoc::Left, TR_OP_SUB),
        Tok::Divide => (9, Assoc::Left, TR_OP_DIV),
        Tok::Mult => (9, Assoc::Left, TR_OP_MUL),
        Tok::StructRef => (10, Assoc::Nonassoc, TR_STRUCT_REF),
        _ => return None,
    })
}

pub struct TreeNode<F: EnvFamily> {
    pub text: Option<String>,
    pub num: f64,
    pub idx: i32,
    pub op: i32,
    pub leaf: [Option<usize>; 2],
    pub uop: Option<Uop<F>>,
    pub is_terminal: bool,
    pub is_visited: bool,
    pub src_pos: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LexerState {
    Default,
    Str,
}

pub struct Compiler<F: EnvFamily> {
    pub(super) unit_resolver: Box<dyn UnitResolver>,
    chars: Vec<char>,
    pos: usize,
    source_pos: i32,
    lexer_state: LexerState,
    cur: Token,
    pub(super) error_status: ErrorStatus,
    error_callback: Option<ErrorCallback>,
    pub(super) nodes: Vec<TreeNode<F>>,
    pub(super) tree: Option<usize>,
    depth: usize,
}

fn c_isalnum(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

impl<F: EnvFamily> Compiler<F> {
    pub fn new(unit_resolver: Box<dyn UnitResolver>) -> Compiler<F> {
        Compiler {
            unit_resolver,
            chars: Vec::new(),
            pos: 0,
            source_pos: 0,
            lexer_state: LexerState::Default,
            cur: Token { tok: Tok::Ends, text: None, idx: -1 },
            error_status: ErrorStatus { pending_error: false, stage: CompilationStage::Parse, message: String::new(), src_pos: 0 },
            error_callback: None,
            nodes: Vec::new(),
            tree: None,
            depth: 0,
        }
    }

    pub fn without_units() -> Compiler<F> {
        Compiler::new(Box::new(NoUnits))
    }

    pub fn set_error_callback(&mut self, callback: ErrorCallback) {
        self.error_callback = Some(callback);
    }

    pub fn is_error_pending(&self) -> bool {
        self.error_status.pending_error
    }

    pub fn error(&self) -> &ErrorStatus {
        &self.error_status
    }

    pub fn source_pos(&self) -> i32 {
        self.source_pos
    }

    pub(super) fn report_error(&mut self, stage: CompilationStage, message: &str, pos: Option<i32>) {
        let pos = pos.unwrap_or(self.source_pos);
        self.error_status = ErrorStatus { pending_error: true, stage, message: message.to_string(), src_pos: pos };
        if let Some(callback) = self.error_callback.as_mut() {
            callback(message, pos);
        }
    }

    fn get_char(&self) -> char {
        self.chars.get(self.pos).copied().unwrap_or('\0')
    }

    fn done(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn match_ahead(&self, text: &str, stop: impl Fn(char) -> bool) -> bool {
        let wanted: Vec<char> = text.chars().collect();
        let remaining = self.chars.len() as i64 - self.pos as i64;
        if remaining < wanted.len() as i64 {
            return false;
        }
        if self.chars[self.pos..self.pos + wanted.len()] == wanted[..] {
            return remaining == wanted.len() as i64 || stop(self.chars[self.pos + wanted.len()]);
        }
        false
    }

    fn get_string(&mut self) -> String {
        let mut out = String::new();
        while self.pos < self.chars.len() && self.chars[self.pos] != '\'' {
            if self.chars[self.pos] == '\\' && self.pos + 1 < self.chars.len() && self.chars[self.pos + 1] == '\'' {
                self.pos += 1;
            }
            out.push(self.chars[self.pos]);
            self.pos += 1;
        }
        self.pos += 1;
        out
    }

    fn resolve_units(&mut self) -> i32 {
        let units: Vec<&'static str> = self.unit_resolver.supported_units().to_vec();
        for (unit_id, name) in units.iter().enumerate() {
            if self.match_ahead(name, |c| !c_isalnum(c)) {
                self.pos += name.chars().count();
                return unit_id as i32;
            }
        }
        -1
    }

    fn lex_default(&mut self) -> Option<Token> {
        let mut retval = Token { tok: Tok::Ends, text: None, idx: -1 };

        if self.done() {
            return Some(retval);
        }

        while self.get_char() == ' ' {
            self.pos += 1;
        }
        let ch = self.get_char();

        if ch == '\0' {
        } else if ch.is_ascii_digit() {
            let mut current = String::new();
            let mut have_separator = false;
            let mut c = self.get_char();
            loop {
                let is_separator = c == '.' || c == ',';
                if is_separator && have_separator {
                    break;
                }
                current.push(if is_separator { '.' } else { c });
                if is_separator {
                    have_separator = true;
                }
                self.pos += 1;
                c = self.get_char();
                if !(c.is_ascii_digit() || c == '.' || c == ',') {
                    break;
                }
            }
            retval.tok = Tok::Value;
            retval.text = Some(current);
        } else if let unit @ 0.. = self.resolve_units() {
            retval.tok = Tok::Unit;
            retval.idx = unit;
        } else if ch == '\'' {
            self.lexer_state = LexerState::Str;
            self.pos += 1;
            return None;
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let name: String = self.chars[self.pos..].iter().take_while(|&&c| c_isalnum(c) || c == '_').collect();
            self.pos += name.chars().count();
            retval.tok = Tok::Identifier;
            retval.text = Some(name);
        } else if self.match_ahead("==", |c| c != '=') {
            retval.tok = Tok::Equal;
            self.pos += 2;
        } else if self.match_ahead("!=", |c| c != '=') {
            retval.tok = Tok::NotEqual;
            self.pos += 2;
        } else if self.match_ahead("<=", |c| c != '=') {
            retval.tok = Tok::LessEqual;
            self.pos += 2;
        } else if self.match_ahead(">=", |c| c != '=') {
            retval.tok = Tok::GreaterEqual;
            self.pos += 2;
        } else if self.match_ahead("&&", |c| c != '&') {
            retval.tok = Tok::BoolAnd;
            self.pos += 2;
        } else if self.match_ahead("||", |c| c != '|') {
            retval.tok = Tok::BoolOr;
            self.pos += 2;
        } else {
            match ch {
                '+' => retval.tok = Tok::Plus,
                '!' => retval.tok = Tok::BoolNot,
                '-' => retval.tok = Tok::Minus,
                '*' => retval.tok = Tok::Mult,
                '/' => retval.tok = Tok::Divide,
                '<' => retval.tok = Tok::LessThan,
                '>' => retval.tok = Tok::GreaterThan,
                '(' => retval.tok = Tok::ParenL,
                ')' => retval.tok = Tok::ParenR,
                ';' => retval.tok = Tok::Semcol,
                '.' => retval.tok = Tok::StructRef,
                ',' => retval.tok = Tok::Comma,
                _ => {
                    if self.match_ahead("${", |c| c != '{') {
                        self.report_error(CompilationStage::Parse, "Unresolved text variable reference", Some(self.source_pos + 2));
                    } else {
                        let shown = char::from_u32(ch as u32 & 0xff).unwrap_or('?');
                        self.report_error(CompilationStage::Parse, &format!("Unrecognized character '{shown}'"), None);
                    }
                }
            }
            self.pos += 1;
        }

        Some(retval)
    }

    fn get_token(&mut self) -> Token {
        loop {
            match self.lexer_state {
                LexerState::Default => {
                    if let Some(token) = self.lex_default() {
                        return token;
                    }
                }
                LexerState::Str => {
                    let text = self.get_string();
                    self.lexer_state = LexerState::Default;
                    return Token { tok: Tok::Str, text: Some(text), idx: -1 };
                }
            }
        }
    }

    fn advance(&mut self) {
        self.source_pos = self.pos as i32;
        self.cur = self.get_token();
    }

    pub(super) fn new_node(&mut self, op: i32, text: Option<String>, num: f64, idx: i32) -> usize {
        self.nodes.push(TreeNode {
            text,
            num,
            idx,
            op,
            leaf: [None, None],
            uop: None,
            is_terminal: false,
            is_visited: false,
            src_pos: self.source_pos,
        });
        self.nodes.len() - 1
    }

    fn new_op(&mut self, op: i32, left: Option<usize>, right: Option<usize>) -> usize {
        let node = self.new_node(op, None, 0.0, 0);
        self.nodes[node].leaf = [left, right];
        node
    }

    fn copy_node(&mut self, source: usize) -> usize {
        let (op, text, num, idx, leaf) = {
            let n = &self.nodes[source];
            (n.op, n.text.clone(), n.num, n.idx, n.leaf)
        };
        let node = self.new_node(op, text, num, idx);
        self.nodes[node].leaf = leaf;
        node
    }

    fn syntax_error<T>(&mut self) -> Result<T, ()> {
        self.report_error(CompilationStage::Parse, "Syntax error", None);
        Err(())
    }

    fn parse_expr(&mut self, ctx: Context) -> Result<usize, ()> {
        if self.depth == YYSTACKDEPTH {
            return self.syntax_error();
        }
        self.depth += 1;
        let parsed = self.parse_operations(ctx);
        self.depth -= 1;
        parsed
    }

    fn parse_operations(&mut self, ctx: Context) -> Result<usize, ()> {
        let mut left = self.parse_prefix()?;

        while let Some((prec, assoc, op)) = infix(self.cur.tok) {
            if let Some((rule_prec, rule_assoc)) = ctx {
                if prec < rule_prec {
                    break;
                }
                if prec == rule_prec {
                    match rule_assoc {
                        Assoc::Left => break,
                        Assoc::Right => {}
                        Assoc::Nonassoc => return self.syntax_error(),
                    }
                }
            }
            self.advance();
            let right = self.parse_expr(Some((prec, assoc)))?;
            left = self.new_op(op, Some(left), Some(right));
        }

        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<usize, ()> {
        match self.cur.tok {
            Tok::BoolNot => {
                self.advance();
                let operand = self.parse_expr(Some((7, Assoc::Right)))?;
                Ok(self.new_op(TR_OP_BOOL_NOT, Some(operand), None))
            }
            Tok::Plus => {
                self.advance();
                let operand = self.parse_expr(Some((8, Assoc::Left)))?;
                Ok(self.copy_node(operand))
            }
            Tok::Minus => {
                self.advance();
                let operand = self.parse_expr(Some((8, Assoc::Left)))?;
                let zero = self.new_node(TR_NUMBER, None, 0.0, 0);
                Ok(self.new_op(TR_OP_SUB, Some(zero), Some(operand)))
            }
            Tok::ParenL => {
                self.advance();
                let inner = self.parse_expr(None)?;
                if self.cur.tok != Tok::ParenR {
                    return self.syntax_error();
                }
                let node = self.copy_node(inner);
                self.advance();
                Ok(node)
            }
            Tok::Value => {
                let text = self.cur.text.clone();
                self.advance();
                if self.cur.tok == Tok::Unit {
                    let unit_idx = self.cur.idx;
                    let node = self.new_node(TR_NUMBER, text, 0.0, -1);
                    let unit = self.new_node(TR_UNIT, None, 0.0, unit_idx);
                    self.nodes[node].leaf[0] = Some(unit);
                    self.advance();
                    Ok(node)
                } else {
                    Ok(self.new_node(TR_NUMBER, text, 0.0, -1))
                }
            }
            Tok::Str => {
                let text = self.cur.text.clone();
                let node = self.new_node(TR_STRING, text, 0.0, -1);
                self.advance();
                Ok(node)
            }
            Tok::Identifier => {
                let name = self.cur.text.clone();
                self.advance();
                if self.cur.tok != Tok::ParenL {
                    return Ok(self.new_node(TR_IDENTIFIER, name, 0.0, -1));
                }
                self.advance();
                let args = if self.cur.tok == Tok::ParenR {
                    None
                } else {
                    let args = self.parse_expr(None)?;
                    if self.cur.tok != Tok::ParenR {
                        return self.syntax_error();
                    }
                    Some(args)
                };
                let call = self.new_node(super::vm::TR_OP_FUNC_CALL, None, 0.0, 0);
                let callee = self.new_node(TR_IDENTIFIER, name, 0.0, -1);
                let args = match args {
                    Some(args) => args,
                    None => self.new_node(TR_NULL, None, 0.0, 0),
                };
                self.nodes[call].leaf = [Some(callee), Some(args)];
                self.advance();
                Ok(call)
            }
            _ => self.syntax_error(),
        }
    }

    fn new_string(&mut self, source: &str) {
        self.nodes.clear();
        self.tree = None;
        self.depth = 0;
        self.lexer_state = LexerState::Default;
        self.chars = source.chars().collect();
        self.pos = 0;
    }

    pub fn compile(&mut self, source: &str, code: &mut super::vm::Ucode<F>, preflight: &mut super::vm::Context<'_, F>) -> bool {
        self.new_string(source);

        if source.is_empty() {
            return self.generate_ucode(code, preflight);
        }

        self.advance();

        if self.cur.tok != Tok::Ends {
            match self.parse_expr(None) {
                Ok(root) if self.cur.tok == Tok::Ends => self.tree = Some(root),
                Ok(_) => {
                    let _ = self.syntax_error::<()>();
                }
                Err(()) => {}
            }
        }

        if self.error_status.pending_error {
            return false;
        }

        self.generate_ucode(code, preflight)
    }
}
