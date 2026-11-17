// Port of KiCad 10.0.8 common/text_eval/text_eval_wrapper.cpp (EXPRESSION_EVALUATOR::Evaluate,
// evaluateWithPartialErrorRecovery, KIEVAL_TEXT_TOKENIZER), common/text_eval/text_eval.lemon and the arithmetic of
// include/text_eval/text_eval_parser.h (VALUE_UTILS), for numeric expressions. An expression that holds a string, a
// variable, a function, a unit or an SI prefix is not ported and stays as written.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Token {
    Number(f64),
    LParen,
    RParen,
    Plus,
    Minus,
    Multiply,
    Divide,
    Modulo,
    Power,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
}

/// `EXPRESSION_EVALUATOR::Evaluate`: each balanced `@{...}` that evaluates without an error is replaced by its value.
pub fn evaluate(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut ranges = Vec::new();
    let mut pos = 0;
    while let Some(found) = input[pos..].find("@{") {
        let start = pos + found;
        let expr_start = start + 2;
        let mut brace_count = 1;
        let mut search = expr_start;
        while search < bytes.len() && brace_count > 0 {
            match bytes[search] {
                b'{' => brace_count += 1,
                b'}' => brace_count -= 1,
                _ => {}
            }
            search += 1;
        }
        if brace_count == 0 {
            ranges.push((start, search));
            pos = search;
        } else {
            pos = expr_start;
        }
    }
    let mut result = input.to_string();
    for &(start, end) in ranges.iter().rev() {
        if let Some(value) = tokenize(&input[start + 2..end - 1]).and_then(|tokens| Parser { tokens, pos: 0 }.calculation()) {
            result.replace_range(start..end, &to_string(value));
        }
    }
    result
}

/// `CHARACTER_CLASSIFIER::is_whitespace`.
fn is_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0c' | '\x0b' | '\u{a0}' | '\u{2000}'..='\u{200b}' | '\u{2028}' | '\u{2029}' | '\u{3000}')
}

/// `KIEVAL_TEXT_TOKENIZER::get_next_token` in expression context.
fn tokenize(expression: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = expression.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if is_whitespace(c) {
            i += 1;
            continue;
        }
        let next = chars.get(i + 1).copied();
        let two = match (c, next) {
            ('<', Some('=')) => Some(Token::Le),
            ('>', Some('=')) => Some(Token::Ge),
            ('=', Some('=')) => Some(Token::Eq),
            ('!', Some('=')) => Some(Token::Ne),
            _ => None,
        };
        if let Some(token) = two {
            tokens.push(token);
            i += 2;
            continue;
        }
        let one = match c {
            '(' => Some(Token::LParen),
            ')' => Some(Token::RParen),
            '+' => Some(Token::Plus),
            '-' => Some(Token::Minus),
            '*' => Some(Token::Multiply),
            '/' => Some(Token::Divide),
            '%' => Some(Token::Modulo),
            '^' => Some(Token::Power),
            '<' => Some(Token::Lt),
            '>' => Some(Token::Gt),
            _ => None,
        };
        if let Some(token) = one {
            tokens.push(token);
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) {
            tokens.push(Token::Number(parse_number(&chars, &mut i)?));
            continue;
        }
        return None;
    }
    Some(tokens)
}

/// `KIEVAL_TEXT_TOKENIZER::parse_number` for a number without an SI prefix or a unit.
fn parse_number(chars: &[char], i: &mut usize) -> Option<f64> {
    let mut text = String::new();
    let digits = |i: &mut usize, text: &mut String| {
        while *i < chars.len() && chars[*i].is_ascii_digit() {
            text.push(chars[*i]);
            *i += 1;
        }
    };
    digits(i, &mut text);
    if chars.get(*i) == Some(&'.') {
        text.push('.');
        *i += 1;
    }
    digits(i, &mut text);
    if matches!(chars.get(*i), Some('e' | 'E')) {
        let sign = usize::from(matches!(chars.get(*i + 1), Some('+' | '-')));
        if chars.get(*i + 1 + sign).is_some_and(char::is_ascii_digit) {
            text.extend(&chars[*i..*i + 1 + sign]);
            *i += 1 + sign;
            digits(i, &mut text);
        }
    }
    let mut after = *i;
    while after < chars.len() && is_whitespace(chars[after]) {
        after += 1;
    }
    if chars.get(*i).is_some_and(|c| c.is_alphabetic() || *c == '_') || chars.get(after).is_some_and(|c| c.is_alphabetic() || matches!(c, '"' | '\'')) {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    value.is_finite().then_some(value)
}

/// The expression rules of text_eval.lemon, with its precedence: comparisons, then `+ -`, then `* / %`, then unary
/// `- +`, then `^` (right-associative).
struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn calculation(mut self) -> Option<f64> {
        let value = self.expression()?;
        (self.pos == self.tokens.len()).then_some(value)
    }

    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn expression(&mut self) -> Option<f64> {
        let mut left = self.additive()?;
        while let Some(op @ (Token::Lt | Token::Gt | Token::Le | Token::Ge | Token::Eq | Token::Ne)) = self.peek() {
            self.pos += 1;
            let right = self.additive()?;
            let truth = match op {
                Token::Lt => left < right,
                Token::Gt => left > right,
                Token::Le => left <= right,
                Token::Ge => left >= right,
                Token::Eq => left == right,
                _ => left != right,
            };
            left = if truth { 1.0 } else { 0.0 };
        }
        Some(left)
    }

    fn additive(&mut self) -> Option<f64> {
        let mut left = self.term()?;
        while let Some(op @ (Token::Plus | Token::Minus)) = self.peek() {
            self.pos += 1;
            let right = self.term()?;
            left = if op == Token::Plus { left + right } else { left - right };
        }
        Some(left)
    }

    fn term(&mut self) -> Option<f64> {
        let mut left = self.factor()?;
        while let Some(op @ (Token::Multiply | Token::Divide | Token::Modulo)) = self.peek() {
            self.pos += 1;
            let right = self.factor()?;
            left = match op {
                Token::Multiply => left * right,
                _ if right == 0.0 => return None,
                Token::Divide => left / right,
                _ => left % right,
            };
        }
        Some(left)
    }

    fn factor(&mut self) -> Option<f64> {
        match self.peek()? {
            Token::Minus => {
                self.pos += 1;
                Some(0.0 - self.factor()?)
            }
            Token::Plus => {
                self.pos += 1;
                self.factor()
            }
            _ => {
                let base = self.primary()?;
                if self.peek() == Some(Token::Power) {
                    self.pos += 1;
                    return Some(base.powf(self.factor()?));
                }
                Some(base)
            }
        }
    }

    fn primary(&mut self) -> Option<f64> {
        let token = self.peek()?;
        self.pos += 1;
        match token {
            Token::Number(value) => Some(value),
            Token::LParen => {
                let value = self.expression()?;
                if self.peek() != Some(Token::RParen) {
                    return None;
                }
                self.pos += 1;
                Some(value)
            }
            _ => None,
        }
    }
}

/// `VALUE_UTILS::ToString` of a number: a whole number within the tolerance without decimals, else fmt's shortest
/// form, which switches to an exponent below 1e-4 and from 1e16.
fn to_string(num: f64) -> String {
    let rounded = num.round();
    if (num - rounded).abs() < 1e-10 && rounded.abs() < 1e15 {
        return format!("{rounded:.0}");
    }
    if num.is_nan() {
        return "nan".to_string();
    }
    if num.is_infinite() {
        return if num < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    let scientific = format!("{num:e}");
    let (mantissa, exp) = scientific.split_once('e').expect("an exponent form");
    let exp: i32 = exp.parse().expect("an exponent");
    if (-4..16).contains(&exp) {
        return format!("{num}");
    }
    format!("{mantissa}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs())
}

#[cfg(test)]
mod tests {
    use super::evaluate;

    #[test]
    fn evaluates_numeric_expressions() {
        assert_eq!(evaluate("/sub1/Out@{(2-2)*8+0}"), "/sub1/Out0");
        assert_eq!(evaluate("@{-2^2} @{2^3^2} @{7%3} @{1/4} @{1<2}"), "-4 512 1 0.25 1");
        assert_eq!(evaluate("@{1/0} @{1mm} @{x}"), "@{1/0} @{1mm} @{x}");
        assert_eq!(evaluate("@{0.00001} @{1.5e17} @{1e15}"), "1e-05 1.5e+17 1000000000000000");
    }
}
