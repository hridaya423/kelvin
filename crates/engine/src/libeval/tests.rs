use super::compiler::Compiler;
use super::numeric::NumericEvaluator;
use super::units::{EdaUnits, PcbUnitResolver};
use super::value::Value;
use super::vm::{Context, NullResolver, Ucode};

fn eval(expr: &str) -> Result<Value, String> {
    let mut compiler: Compiler<()> = Compiler::new(Box::new(PcbUnitResolver));
    let mut ucode = Ucode::new(Box::new(NullResolver));
    let mut preflight = Context::new(());
    if !compiler.compile(expr, &mut ucode, &mut preflight) {
        return Err(compiler.error().message.clone());
    }
    let mut ctx = Context::new(());
    let result = ucode.run(&mut ctx);
    let mut out = Value::undefined();
    out.set_from(&result);
    Ok(out)
}

#[test]
fn simple_expressions() {
    let cases: &[(&str, bool, f64)] = &[
        ("10mm + 20 mm", false, 30e6),
        ("3*(7+8)", false, 3.0 * (7.0 + 8.0)),
        ("3*7+8", false, 3.0 * 7.0 + 8.0),
        ("(3*7)+8", false, 3.0 * 7.0 + 8.0),
        ("10mm + 20)", true, 0.0),
        ("1", false, 1.0),
        ("1.5", false, 1.5),
        ("1,5", false, 1.5),
        ("1mm", false, 1e6),
        ("   1 +     2    ", false, 3.0),
        ("1.5 + 0.2 + 0.1", false, 1.8),
        ("3 - 10", false, -7.0),
        ("1 + 2 + 10 + 1000.05", false, 1013.05),
        ("1 + 2 - 4 * 20 / 2", false, -37.0),
        ("(1)", false, 1.0),
        ("-(1 + (2 - 4)) * 20.8 / 2", false, 10.4),
        ("+2 - 1", false, 1.0),
        ("(2 || 0) == 1", false, 1.0),
        ("(7 || 0) + 5", false, 6.0),
    ];
    for (expr, expect_error, expected) in cases {
        match eval(expr) {
            Err(message) => assert!(*expect_error, "{expr}: unexpected error {message}"),
            Ok(value) => {
                assert!(!*expect_error, "{expr}: expected an error");
                assert_eq!(value.as_double(), *expected, "{expr}");
            }
        }
    }
}

fn numeric_results() -> Vec<(&'static str, &'static str)> {
    vec![
        ("", "0"),
        ("1", "1"),
        ("1.5", "1.5"),
        ("1,5", "1.5"),
        ("1;", "NaN"),
        ("1mm", "1"),
        ("1in", "25.4"),
        ("1 in", "25.4"),
        ("1+2", "3"),
        ("1 + 10mm + 1\" + 1.5in + 500mil", "87.2"),
        ("   1 +     2    ", "3"),
        ("1.5 + 0.2 + .1", "1.8"),
        ("3 - 10", "-7"),
        ("1 + 2 + 10 + 1000.05", "1013.05"),
        ("1 + 2 - 4 * 20 / 2", "-37"),
        ("(1)", "1"),
        ("-(1 + (2 - 4)) * 20.8 / 2", "10.4"),
        ("+2 - 1", "1"),
        ("x = 1; 1 + x", "2"),
        ("x = 1; y = 2; 10 + x - y", "9"),
    ]
}

#[test]
fn numeric_evaluator_results() {
    let mut eval = NumericEvaluator::new(EdaUnits::Mm);
    for (input, expected) in numeric_results() {
        eval.clear();
        assert!(eval.process(input), "{input}");
        assert!(eval.is_valid(), "{input}");
        assert_eq!(eval.result(), expected, "{input}");
        assert_eq!(eval.original_text(), input);
    }
}

#[test]
fn numeric_evaluator_invalid() {
    let mut eval = NumericEvaluator::new(EdaUnits::Mm);
    for input in ["1+", "*2 + 1", "1 2", "(1)(2)", "1 $ 2", "(1 + 2", "1 + 2)", "sdfsdf sdfsd", "1 / 0", "1 + unknown", ";", ";1", ";1;"] {
        eval.clear();
        eval.process(input);
        assert!(!eval.is_valid(), "{input}");
        assert_eq!(eval.original_text(), input);
    }
}

#[test]
fn numeric_evaluator_variables() {
    let mut eval = NumericEvaluator::new(EdaUnits::Mm);
    eval.process("1");
    assert_eq!(eval.result(), "1");
    eval.set_var("MoL", 42.0);
    eval.process("1 + MoL");
    assert_eq!(eval.get_var("MoL"), 42.0);
    assert_eq!(eval.result(), "43");
    eval.set_var("MoL", 422.0);
    eval.process("1 + MoL");
    assert_eq!(eval.result(), "423");
    eval.set_var("pi", 3.14);
    assert_eq!(eval.get_var("pi"), 3.14);
    eval.remove_var("pi");
    assert_eq!(eval.get_var("pi"), 0.0);
    assert_eq!(eval.get_var("MoL"), 422.0);
    eval.set_var("piish", 3.1);
    eval.clear();
    eval.process("1 + MoL + piish");
    assert_eq!(eval.result(), "426.1");
    eval.clear_var();
    assert_eq!(eval.get_var("MoL"), 0.0);
    assert_eq!(eval.get_var("piish"), 0.0);
}

#[test]
fn numeric_evaluator_degree_sign() {
    let mut eval = NumericEvaluator::new(EdaUnits::Mm);
    eval.set_default_units(EdaUnits::Degrees);
    eval.clear();
    assert!(eval.process("1\u{b0}"));
    assert!(eval.is_valid());
    assert_eq!(eval.original_text(), "1\u{b0}");
}

fn compile_error(expr: &str) -> (String, i32) {
    let mut compiler: Compiler<()> = Compiler::new(Box::new(PcbUnitResolver));
    let mut ucode = Ucode::new(Box::new(NullResolver));
    let mut preflight = Context::new(());
    assert!(!compiler.compile(expr, &mut ucode, &mut preflight), "{expr} should fail");
    (compiler.error().message.clone(), compiler.error().src_pos)
}

#[test]
fn error_positions_follow_the_lexer_position_before_whitespace() {
    assert_eq!(compile_error("1 +"), ("Syntax error".to_string(), 3));
    assert_eq!(compile_error("1 2"), ("Syntax error".to_string(), 1));
    assert_eq!(compile_error("(1"), ("Syntax error".to_string(), 2));
    assert_eq!(compile_error("10mm + 20)"), ("Syntax error".to_string(), 9));
    assert_eq!(compile_error("1 & 2"), ("Unrecognized character '&'".to_string(), 1));
    assert_eq!(compile_error("1 == 2 == 3"), ("Syntax error".to_string(), 6));
    assert_eq!(compile_error("a ; b"), ("Syntax error".to_string(), 1));
    assert_eq!(compile_error("${x}"), ("Unresolved text variable reference".to_string(), 2));
}

#[test]
fn or_binds_tighter_than_and() {
    assert_eq!(eval("1 || 0 && 0").unwrap().as_double(), 0.0);
    assert_eq!(eval("0 && 1 || 1").unwrap().as_double(), 0.0);
    assert_eq!(eval("!0 + 1").unwrap().as_double(), 0.0);
}

#[test]
fn empty_expression_is_true() {
    assert_eq!(eval("").unwrap().as_double(), 1.0);
    assert_eq!(eval("   ").unwrap().as_double(), 1.0);
}

#[test]
fn string_comparison_is_case_insensitive_and_wildcards_match() {
    assert_eq!(eval("'abc' == 'ABC'").unwrap().as_double(), 1.0);
    assert_eq!(eval("'HV_LINE' == 'hv_*'").unwrap().as_double(), 1.0);
    assert_eq!(eval("'a' != 'b'").unwrap().as_double(), 1.0);
    assert_eq!(eval(r"'it\'s' == 'IT\'s'").unwrap().as_double(), 1.0);
}

fn rep(piece: &str, count: usize) -> String {
    piece.repeat(count)
}

fn deep_conditions(x: &str) -> Vec<(String, String)> {
    let mut cases = vec![("ctrl".to_string(), x.to_string())];
    cases.push(("minus99_not".into(), format!("{}!({x})", rep("-", 99))));
    for k in [100, 101, 5000] {
        cases.push((format!("not{k}"), format!("{}({x})", rep("!", k))));
    }
    for k in [96, 97, 98, 99, 100, 150, 5000] {
        cases.push((format!("paren{k}"), format!("{}{x}{}", rep("(", k), rep(")", k))));
    }
    cases.push(("plusparen5000".into(), format!("{}{x}{}", rep("1 + (", 5000), rep(")", 5000))));
    cases.push(("orchain3000".into(), format!("{}{x}", rep(&format!("{x} || "), 3000))));
    cases
}

#[test]
fn conditions_past_the_parser_stack_truncate_or_fail_as_kicads_lemon_parser_does() {
    let syntax_error = || Err("Syntax error".to_string());
    let expected: Vec<(&str, Result<f64, String>)> = vec![
        ("ctrl", Ok(0.0)),
        ("minus99_not", Ok(0.0)),
        ("not100", Ok(0.0)),
        ("not101", Ok(1.0)),
        ("not5000", Ok(0.0)),
        ("paren96", Ok(0.0)),
        ("paren97", syntax_error()),
        ("paren98", syntax_error()),
        ("paren99", syntax_error()),
        ("paren100", syntax_error()),
        ("paren150", syntax_error()),
        ("paren5000", syntax_error()),
        ("plusparen5000", syntax_error()),
        ("orchain3000", Ok(0.0)),
    ];
    let actual: Vec<(String, Result<f64, String>)> = deep_conditions("1 > 2").into_iter().map(|(name, expr)| (name, eval(&expr).map(|value| value.as_double()))).collect();
    assert_eq!(actual.iter().map(|(name, outcome)| (name.as_str(), outcome.clone())).collect::<Vec<_>>(), expected);
}

#[test]
fn a_condition_chain_that_overflows_kicads_stack_evaluates() {
    let chain = format!("{}1 > 2", rep("1 > 2 || ", 100000));
    assert_eq!(eval(&chain).map(|value| value.as_double()), Ok(0.0));
}

#[test]
fn numeric_input_past_the_parser_stack_follows_the_lemon_parser() {
    let mut eval = NumericEvaluator::new(EdaUnits::Mm);
    for (input, valid, result) in [
        (format!("{}1{}", rep("(", 97), rep(")", 97)), true, "1"),
        (format!("{}1{}", rep("(", 100000), rep(")", 100000)), false, "1"),
        (format!("{}1", rep("-", 99)), true, "0"),
        (format!("{}1", rep("-", 100000)), true, "1"),
        (format!("{}1", rep("1+", 100000)), true, "100001"),
    ] {
        eval.clear();
        assert_eq!(eval.process(&input), valid, "{}", &input[..20]);
        assert_eq!(eval.result(), result, "{}", &input[..20]);
    }
}
