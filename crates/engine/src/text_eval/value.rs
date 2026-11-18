// Port of KiCad 10.0.8 include/text_eval/text_eval_parser.h (VALUE_UTILS) and include/text_eval/text_eval_types.h.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
}

impl From<f64> for Value {
    fn from(value: f64) -> Value {
        Value::Number(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Value {
        Value::Text(value.to_string())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Value {
        Value::Text(value)
    }
}

/// The operators of `BIN_OP_DATA::op`: KiCad stores `<=`, `>=`, `==` and `!=` as the codes 1 to 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
}

/// `fast_float::from_chars` over the whole string: no sign `+`, no white space, the special values `nan`, `inf` and
/// `infinity` in any case.
pub fn parse_double(text: &str) -> Option<f64> {
    if text.starts_with('+') || text.starts_with("-+") {
        return None;
    }
    let body = text.strip_prefix('-').unwrap_or(text);
    let first = body.chars().next()?;
    if !(first.is_ascii_digit() || first == '.' || matches!(first, 'n' | 'N' | 'i' | 'I')) {
        return None;
    }
    text.parse().ok()
}

/// `VALUE_UTILS::ToDouble`.
pub fn to_double(value: &Value) -> Result<f64, String> {
    match value {
        Value::Number(number) => Ok(*number),
        Value::Text(text) => parse_double(text).ok_or_else(|| format!("Cannot convert '{text}' to number")),
    }
}

/// `VALUE_UTILS::ToString`.
pub fn to_string(value: &Value) -> String {
    match value {
        Value::Text(text) => text.clone(),
        Value::Number(number) => number_to_string(*number),
    }
}

/// `VALUE_UTILS::ToString` of a number: a whole number within the tolerance without decimals, else `fmt::format( "{}" )`.
pub fn number_to_string(num: f64) -> String {
    let rounded = num.round();
    if (num - rounded).abs() < 1e-10 && rounded.abs() < 1e15 {
        return format!("{rounded:.0}");
    }
    fmt_shortest(num)
}

/// `fmt::format( "{}", double )`: the shortest form that reads back, with an exponent below 1e-4 and from 1e16.
pub fn fmt_shortest(num: f64) -> String {
    if num.is_nan() {
        return if num.is_sign_negative() { "-nan" } else { "nan" }.to_string();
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

/// `printf( "%g" )`: six significant digits, an exponent below 1e-4 and from 1e6, no trailing zeros.
pub fn printf_g(num: f64) -> String {
    if num.is_nan() {
        return if num.is_sign_negative() { "-nan" } else { "nan" }.to_string();
    }
    if num.is_infinite() {
        return if num < 0.0 { "-inf" } else { "inf" }.to_string();
    }
    if num == 0.0 {
        return if num.is_sign_negative() { "-0" } else { "0" }.to_string();
    }
    let scientific = format!("{num:.5e}");
    let (mantissa, exp) = scientific.split_once('e').expect("an exponent form");
    let exp: i32 = exp.parse().expect("an exponent");
    let strip = |digits: &str| -> String {
        if digits.contains('.') { digits.trim_end_matches('0').trim_end_matches('.').to_string() } else { digits.to_string() }
    };
    if (-4..6).contains(&exp) {
        let decimals = (5 - exp) as usize;
        return strip(&format!("{num:.decimals$}"));
    }
    format!("{}e{}{:02}", strip(mantissa), if exp < 0 { '-' } else { '+' }, exp.abs())
}

/// `VALUE_UTILS::ToChar`: the first character of the string form, or a space.
pub fn to_char(value: &Value) -> char {
    to_string(value).chars().next().unwrap_or(' ')
}

/// `VALUE_UTILS::IsTruthy`.
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Number(number) => *number != 0.0,
        Value::Text(text) => !text.is_empty(),
    }
}

/// `VALUE_UTILS::ArithmeticOp`.
pub fn arithmetic_op(left: &Value, right: &Value, op: Op) -> Result<Value, String> {
    let left = to_double(left)?;
    let right = to_double(right)?;
    let truth = |condition: bool| Value::Number(if condition { 1.0 } else { 0.0 });
    Ok(match op {
        Op::Add => Value::Number(left + right),
        Op::Sub => Value::Number(left - right),
        Op::Mul => Value::Number(left * right),
        Op::Div if right == 0.0 => return Err("Division by zero".to_string()),
        Op::Div => Value::Number(left / right),
        Op::Mod if right == 0.0 => return Err("Modulo by zero".to_string()),
        Op::Mod => Value::Number(left % right),
        Op::Pow => Value::Number(left.powf(right)),
        Op::Lt => truth(left < right),
        Op::Gt => truth(left > right),
        Op::Le => truth(left <= right),
        Op::Ge => truth(left >= right),
        Op::Eq => truth(left == right),
        Op::Ne => truth(left != right),
    })
}

/// `VALUE_UTILS::ConcatStrings`.
pub fn concat_strings(left: &Value, right: &Value) -> Value {
    Value::Text(to_string(left) + &to_string(right))
}
