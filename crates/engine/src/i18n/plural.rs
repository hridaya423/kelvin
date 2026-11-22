// Forced by GNU gettext: the Plural-Forms header of a catalogue holds a C expression of `n`.

#[derive(Debug, Clone, PartialEq, Eq)]
enum Node {
    Number(u64),
    N,
    Not(Box<Node>),
    Binary(char, Box<Node>, Box<Node>),
    Ternary(Box<Node>, Box<Node>, Box<Node>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluralForms {
    pub count: u32,
    expression: Node,
}

impl PluralForms {
    pub fn parse(header: &str) -> Option<PluralForms> {
        let mut count = None;
        let mut expression = None;
        for part in header.split(';') {
            let part = part.trim();
            if let Some(value) = part.strip_prefix("nplurals") {
                count = value.trim_start().strip_prefix('=')?.trim().parse().ok();
            } else if let Some(value) = part.strip_prefix("plural") {
                expression = Some(value.trim_start().strip_prefix('=')?.trim().to_string());
            }
        }
        let tokens = tokenize(&expression?)?;
        let mut parser = Parser { tokens, position: 0 };
        let node = parser.ternary()?;
        (parser.position == parser.tokens.len()).then_some(PluralForms { count: count?, expression: node })
    }

    pub fn index(&self, n: u64) -> u32 {
        let value = evaluate(&self.expression, n);
        if value >= u64::from(self.count) { 0 } else { value as u32 }
    }
}

fn evaluate(node: &Node, n: u64) -> u64 {
    match node {
        Node::Number(value) => *value,
        Node::N => n,
        Node::Not(inner) => u64::from(evaluate(inner, n) == 0),
        Node::Ternary(condition, yes, no) => {
            if evaluate(condition, n) != 0 {
                evaluate(yes, n)
            } else {
                evaluate(no, n)
            }
        }
        Node::Binary(operator, left, right) => {
            let (left, right) = (evaluate(left, n), evaluate(right, n));
            match operator {
                '|' => u64::from(left != 0 || right != 0),
                '&' => u64::from(left != 0 && right != 0),
                '=' => u64::from(left == right),
                '!' => u64::from(left != right),
                '<' => u64::from(left < right),
                '>' => u64::from(left > right),
                'l' => u64::from(left <= right),
                'g' => u64::from(left >= right),
                '+' => left.wrapping_add(right),
                '-' => left.wrapping_sub(right),
                '*' => left.wrapping_mul(right),
                '/' => left.checked_div(right).unwrap_or(0),
                '%' => left.checked_rem(right).unwrap_or(0),
                _ => 0,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(u64),
    N,
    Symbol(&'static str),
}

fn tokenize(text: &str) -> Option<Vec<Token>> {
    const SYMBOLS: [&str; 18] = ["||", "&&", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "%", "!", "(", ")", "?", ":"];
    let characters: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut position = 0;
    while position < characters.len() {
        let character = characters[position];
        if character.is_whitespace() {
            position += 1;
        } else if character.is_ascii_digit() {
            let start = position;
            while position < characters.len() && characters[position].is_ascii_digit() {
                position += 1;
            }
            tokens.push(Token::Number(characters[start..position].iter().collect::<String>().parse().ok()?));
        } else if character == 'n' {
            tokens.push(Token::N);
            position += 1;
        } else {
            let rest: String = characters[position..].iter().take(2).collect();
            let symbol = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol))?;
            tokens.push(Token::Symbol(symbol));
            position += symbol.len();
        }
    }
    Some(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn accept(&mut self, symbol: &str) -> bool {
        let found = matches!(self.tokens.get(self.position), Some(Token::Symbol(found)) if *found == symbol);
        if found {
            self.position += 1;
        }
        found
    }

    fn ternary(&mut self) -> Option<Node> {
        let condition = self.binary(0)?;
        if !self.accept("?") {
            return Some(condition);
        }
        let yes = self.ternary()?;
        if !self.accept(":") {
            return None;
        }
        let no = self.ternary()?;
        Some(Node::Ternary(Box::new(condition), Box::new(yes), Box::new(no)))
    }

    fn binary(&mut self, level: usize) -> Option<Node> {
        const LEVELS: [&[(&str, char)]; 6] = [
            &[("||", '|')],
            &[("&&", '&')],
            &[("==", '='), ("!=", '!')],
            &[("<=", 'l'), (">=", 'g'), ("<", '<'), (">", '>')],
            &[("+", '+'), ("-", '-')],
            &[("*", '*'), ("/", '/'), ("%", '%')],
        ];
        let Some(operators) = LEVELS.get(level) else { return self.unary() };
        let mut left = self.binary(level + 1)?;
        'next: loop {
            for (symbol, operator) in *operators {
                if self.accept(symbol) {
                    let right = self.binary(level + 1)?;
                    left = Node::Binary(*operator, Box::new(left), Box::new(right));
                    continue 'next;
                }
            }
            return Some(left);
        }
    }

    fn unary(&mut self) -> Option<Node> {
        if self.accept("!") {
            return Some(Node::Not(Box::new(self.unary()?)));
        }
        if self.accept("(") {
            let inner = self.ternary()?;
            return self.accept(")").then_some(inner);
        }
        let token = self.tokens.get(self.position)?.clone();
        self.position += 1;
        match token {
            Token::Number(value) => Some(Node::Number(value)),
            Token::N => Some(Node::N),
            Token::Symbol(_) => None,
        }
    }
}
