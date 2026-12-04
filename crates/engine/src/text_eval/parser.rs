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

const STACK_SYMBOLS: usize = 99;

enum Stop {
    Syntax,
    Overflow,
}

type Parsed<T> = Result<T, Stop>;

pub fn parse(tokens: &[Token]) -> Option<Doc> {
    let mut parser = Parser { tokens, pos: 0, depth: 1 };
    let mut doc = Doc::default();
    loop {
        if parser.peek() == &Token::Ends {
            return Some(doc);
        }
        match parser.content_item() {
            Ok(node) => {
                doc.nodes.push(node);
                parser.depth = 1;
            }
            Err(Stop::Overflow) => {
                doc = Doc::default();
                parser.depth = 1;
            }
            Err(Stop::Syntax) => return None,
        }
    }
}

struct Parser<'t> {
    tokens: &'t [Token],
    pos: usize,
    depth: usize,
}

const ENDS: Token = Token::Ends;

impl<'t> Parser<'t> {
    fn peek(&self) -> &'t Token {
        self.tokens.get(self.pos).unwrap_or(&ENDS)
    }

    fn shift(&mut self) -> Parsed<()> {
        self.pos += 1;
        if self.depth == STACK_SYMBOLS {
            self.depth = 0;
            return Err(Stop::Overflow);
        }
        self.depth += 1;
        Ok(())
    }

    fn expect(&mut self, token: &Token) -> Parsed<()> {
        if self.peek() != token {
            return Err(Stop::Syntax);
        }
        self.shift()
    }

    fn binary(left: Node, op: Op, right: Node) -> Node {
        Node::BinOp(Box::new(left), op, Box::new(right))
    }

    fn content_item(&mut self) -> Parsed<Node> {
        match self.peek() {
            Token::Text(text) => {
                self.shift()?;
                Ok(Node::Text(text.clone()))
            }
            Token::AtOpen => {
                self.shift()?;
                let expression = self.expression()?;
                self.expect(&Token::CloseBrace)?;
                Ok(Node::Calc(Box::new(expression)))
            }
            Token::DollarOpen => Ok(Node::Calc(Box::new(self.variable()?))),
            _ => Err(Stop::Syntax),
        }
    }

    fn operand_after_operator(&mut self, left: Node, op: Op, operand: fn(&mut Self) -> Parsed<Node>) -> Parsed<Node> {
        self.shift()?;
        let right = operand(self)?;
        self.depth -= 2;
        Ok(Self::binary(left, op, right))
    }

    fn expression(&mut self) -> Parsed<Node> {
        let mut left = self.additive()?;
        loop {
            let op = match self.peek() {
                Token::Lt => Op::Lt,
                Token::Gt => Op::Gt,
                Token::Le => Op::Le,
                Token::Ge => Op::Ge,
                Token::Eq => Op::Eq,
                Token::Ne => Op::Ne,
                _ => return Ok(left),
            };
            left = self.operand_after_operator(left, op, Self::additive)?;
        }
    }

    fn additive(&mut self) -> Parsed<Node> {
        let mut left = self.term()?;
        loop {
            let op = match self.peek() {
                Token::Plus => Op::Add,
                Token::Minus => Op::Sub,
                _ => return Ok(left),
            };
            left = self.operand_after_operator(left, op, Self::term)?;
        }
    }

    fn term(&mut self) -> Parsed<Node> {
        let mut left = self.factor()?;
        loop {
            let op = match self.peek() {
                Token::Multiply => Op::Mul,
                Token::Divide => Op::Div,
                Token::Modulo => Op::Mod,
                _ => return Ok(left),
            };
            left = self.operand_after_operator(left, op, Self::factor)?;
        }
    }

    fn factor(&mut self) -> Parsed<Node> {
        match self.peek() {
            Token::Minus => {
                self.shift()?;
                let operand = self.factor()?;
                self.depth -= 1;
                Ok(Self::binary(Node::Number(0.0), Op::Sub, operand))
            }
            Token::Plus => {
                self.shift()?;
                let operand = self.factor()?;
                self.depth -= 1;
                Ok(operand)
            }
            _ => {
                let base = self.primary()?;
                if self.peek() == &Token::Power {
                    return self.operand_after_operator(base, Op::Pow, Self::factor);
                }
                Ok(base)
            }
        }
    }

    fn primary(&mut self) -> Parsed<Node> {
        match self.peek() {
            Token::Number(value) => {
                self.shift()?;
                Ok(Node::Number(*value))
            }
            Token::Str(text) => {
                self.shift()?;
                Ok(Node::Str(text.clone()))
            }
            Token::LParen => {
                self.shift()?;
                let value = self.expression()?;
                self.expect(&Token::RParen)?;
                self.depth -= 2;
                Ok(value)
            }
            Token::DollarOpen => self.variable(),
            Token::Identifier(name) => {
                self.shift()?;
                self.expect(&Token::LParen)?;
                let mut args = Vec::new();
                if self.peek() == &Token::RParen {
                    self.shift()?;
                    self.depth -= 2;
                    return Ok(Node::Function(name.clone(), args));
                }
                args.push(self.expression()?);
                loop {
                    match self.peek() {
                        Token::Comma => {
                            self.shift()?;
                            args.push(self.expression()?);
                            self.depth -= 2;
                        }
                        Token::RParen => {
                            self.shift()?;
                            self.depth -= 3;
                            return Ok(Node::Function(name.clone(), args));
                        }
                        _ => return Err(Stop::Syntax),
                    }
                }
            }
            _ => Err(Stop::Syntax),
        }
    }

    fn variable(&mut self) -> Parsed<Node> {
        self.shift()?;
        let Token::Identifier(name) = self.peek() else { return Err(Stop::Syntax) };
        self.shift()?;
        self.expect(&Token::CloseBrace)?;
        self.depth -= 2;
        Ok(Node::Var(name.clone()))
    }
}
