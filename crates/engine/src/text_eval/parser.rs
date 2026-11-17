// Port of KiCad 10.0.8 common/text_eval/text_eval.lemon and the NODE and DOC types of
// include/text_eval/text_eval_parser.h.

use super::tokenizer::Token;
use super::value::Op;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Text(String),
    Calc(Box<Node>),
    Var(String),
    Number(f64),
    Str(String),
    BinOp(Box<Node>, Op, Box<Node>),
    Function(String, Vec<Node>),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Doc {
    pub nodes: Vec<Node>,
}

/// The grammar of text_eval.lemon with its precedence: comparisons, then `+ -`, then `* / %`, then unary `- +`, then
/// `^` (right-associative). `None` is a syntax error.
pub fn parse(tokens: &[Token]) -> Option<Doc> {
    let mut parser = Parser { tokens, pos: 0 };
    let mut doc = Doc::default();
    loop {
        match parser.next() {
            Token::Ends => return Some(doc),
            Token::Text(text) => doc.nodes.push(Node::Text(text.clone())),
            Token::AtOpen => {
                let expression = parser.expression()?;
                parser.expect(&Token::CloseBrace)?;
                doc.nodes.push(Node::Calc(Box::new(expression)));
            }
            Token::DollarOpen => {
                let variable = parser.variable()?;
                doc.nodes.push(Node::Calc(Box::new(variable)));
            }
            _ => return None,
        }
    }
}

struct Parser<'t> {
    tokens: &'t [Token],
    pos: usize,
}

const ENDS: Token = Token::Ends;

impl<'t> Parser<'t> {
    fn peek(&self) -> &'t Token {
        self.tokens.get(self.pos).unwrap_or(&ENDS)
    }

    fn next(&mut self) -> &'t Token {
        let token = self.peek();
        self.pos += 1;
        token
    }

    fn expect(&mut self, token: &Token) -> Option<()> {
        (self.next() == token).then_some(())
    }

    fn binary(left: Node, op: Op, right: Node) -> Node {
        Node::BinOp(Box::new(left), op, Box::new(right))
    }

    fn expression(&mut self) -> Option<Node> {
        let mut left = self.additive()?;
        loop {
            let op = match self.peek() {
                Token::Lt => Op::Lt,
                Token::Gt => Op::Gt,
                Token::Le => Op::Le,
                Token::Ge => Op::Ge,
                Token::Eq => Op::Eq,
                Token::Ne => Op::Ne,
                _ => return Some(left),
            };
            self.pos += 1;
            left = Self::binary(left, op, self.additive()?);
        }
    }

    fn additive(&mut self) -> Option<Node> {
        let mut left = self.term()?;
        loop {
            let op = match self.peek() {
                Token::Plus => Op::Add,
                Token::Minus => Op::Sub,
                _ => return Some(left),
            };
            self.pos += 1;
            left = Self::binary(left, op, self.term()?);
        }
    }

    fn term(&mut self) -> Option<Node> {
        let mut left = self.factor()?;
        loop {
            let op = match self.peek() {
                Token::Multiply => Op::Mul,
                Token::Divide => Op::Div,
                Token::Modulo => Op::Mod,
                _ => return Some(left),
            };
            self.pos += 1;
            left = Self::binary(left, op, self.factor()?);
        }
    }

    fn factor(&mut self) -> Option<Node> {
        match self.peek() {
            Token::Minus => {
                self.pos += 1;
                Some(Self::binary(Node::Number(0.0), Op::Sub, self.factor()?))
            }
            Token::Plus => {
                self.pos += 1;
                self.factor()
            }
            _ => {
                let base = self.primary()?;
                if self.peek() == &Token::Power {
                    self.pos += 1;
                    return Some(Self::binary(base, Op::Pow, self.factor()?));
                }
                Some(base)
            }
        }
    }

    fn primary(&mut self) -> Option<Node> {
        match self.next() {
            Token::Number(value) => Some(Node::Number(*value)),
            Token::Str(text) => Some(Node::Str(text.clone())),
            Token::LParen => {
                let value = self.expression()?;
                self.expect(&Token::RParen)?;
                Some(value)
            }
            Token::DollarOpen => self.variable(),
            Token::Identifier(name) => {
                self.expect(&Token::LParen)?;
                let mut args = Vec::new();
                if self.peek() == &Token::RParen {
                    self.pos += 1;
                    return Some(Node::Function(name.clone(), args));
                }
                loop {
                    args.push(self.expression()?);
                    match self.next() {
                        Token::Comma => {}
                        Token::RParen => return Some(Node::Function(name.clone(), args)),
                        _ => return None,
                    }
                }
            }
            _ => None,
        }
    }

    /// `variable ::= DOLLAR_OPEN IDENTIFIER CLOSE_BRACE`, after the `DOLLAR_OPEN`.
    fn variable(&mut self) -> Option<Node> {
        let Token::Identifier(name) = self.next() else { return None };
        self.expect(&Token::CloseBrace)?;
        Some(Node::Var(name.clone()))
    }
}
