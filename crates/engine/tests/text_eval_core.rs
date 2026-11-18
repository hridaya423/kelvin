// Port of KiCad 10.0.8 qa/tests/common/text_eval/test_text_eval_parser_core.cpp (suite TextEvalParserLowLevel).
// NodeCreation, ErrorHandling and TokenTypes test the C++ factories, ERROR_COLLECTOR and TOKEN_TYPE, which are a Rust
// enum, a Vec and an enum here.
use std::path::Path;

use kelvin_engine::text_eval::parser::{Doc, Node};
use kelvin_engine::text_eval::value::{self, Op, Value};
use kelvin_engine::text_eval::visitor::{EvalVisitor, process};

fn test_variables(name: &str) -> Result<Value, String> {
    match name {
        "x" => Ok(Value::Number(10.0)),
        "y" => Ok(Value::Number(5.0)),
        "name" => Ok(Value::Text("KiCad".to_string())),
        "pi" => Ok(Value::Number(3.14159)),
        _ => Err(format!("Variable not found: {name}")),
    }
}

fn number(value: Result<Value, String>) -> f64 {
    match value {
        Ok(Value::Number(number)) => number,
        other => panic!("not a number: {other:?}"),
    }
}

fn text(value: Result<Value, String>) -> String {
    match value {
        Ok(Value::Text(text)) => text,
        other => panic!("not a string: {other:?}"),
    }
}

fn function(name: &str, args: Vec<Node>) -> Node {
    Node::Function(name.to_string(), args)
}

#[test]
fn value_utils() {
    assert_eq!(value::to_double(&Value::Number(42.5)), Ok(42.5));
    assert_eq!(value::to_double(&Value::from("123.45")), Ok(123.45));
    assert!(value::to_double(&Value::from("not_a_number")).is_err());
    assert_eq!(value::to_string(&Value::Number(42.0)), "42");
    assert_eq!(value::to_string(&Value::from("Hello")), "Hello");
    assert!(value::is_truthy(&Value::Number(1.0)));
    assert!(!value::is_truthy(&Value::Number(0.0)));
    assert!(value::is_truthy(&Value::from("non-empty")));
    assert!(!value::is_truthy(&Value::from("")));

    let (left, right) = (Value::Number(10.0), Value::Number(3.0));
    let op = |op| number(value::arithmetic_op(&left, &right, op));
    assert_eq!(op(Op::Add), 13.0);
    assert_eq!(op(Op::Sub), 7.0);
    assert_eq!(op(Op::Mul), 30.0);
    assert!((op(Op::Div) - 3.333).abs() < 0.01);
    assert_eq!(op(Op::Mod), 1.0);
    assert_eq!(op(Op::Pow), 1000.0);

    let zero = Value::Number(0.0);
    assert!(value::arithmetic_op(&left, &zero, Op::Div).is_err());
    assert!(value::arithmetic_op(&left, &zero, Op::Mod).is_err());

    assert_eq!(value::concat_strings(&Value::from("Hello "), &Value::from("World")), Value::from("Hello World"));
    assert_eq!(value::concat_strings(&Value::Number(42.0), &Value::from(" items")), Value::from("42 items"));
}

#[test]
fn evaluation_visitor() {
    let visitor = EvalVisitor { callback: Some(&test_variables), vcs_context: Path::new(".") };
    assert_eq!(number(visitor.evaluate(&Node::Number(42.5))), 42.5);
    assert_eq!(text(visitor.evaluate(&Node::Str("Hello".to_string()))), "Hello");
    assert_eq!(number(visitor.evaluate(&Node::Var("x".to_string()))), 10.0);
    assert!(visitor.evaluate(&Node::Var("undefined".to_string())).is_err());
    let sum = Node::BinOp(Box::new(Node::Number(10.0)), Op::Add, Box::new(Node::Number(5.0)));
    assert_eq!(number(visitor.evaluate(&sum)), 15.0);
    let concat = Node::BinOp(Box::new(Node::Str("Hello ".to_string())), Op::Add, Box::new(Node::Str("World".to_string())));
    assert_eq!(text(visitor.evaluate(&concat)), "Hello World");
}

#[test]
fn function_evaluation() {
    let visitor = EvalVisitor { callback: Some(&test_variables), vcs_context: Path::new(".") };
    assert_eq!(number(visitor.evaluate(&function("abs", vec![Node::Number(-5.0)]))), 5.0);
    assert_eq!(number(visitor.evaluate(&function("sqrt", vec![Node::Number(16.0)]))), 4.0);
    assert!(visitor.evaluate(&function("sqrt", vec![Node::Number(-1.0)])).is_err());
    let max = function("max", vec![Node::Number(3.0), Node::Number(7.0), Node::Number(1.0)]);
    assert_eq!(number(visitor.evaluate(&max)), 7.0);
    assert_eq!(text(visitor.evaluate(&function("upper", vec![Node::Str("hello".to_string())]))), "HELLO");
    assert_eq!(text(visitor.evaluate(&function("format", vec![Node::Number(3.14159), Node::Number(2.0)]))), "3.14");
    assert!(visitor.evaluate(&function("unknownfunc", vec![Node::Number(1.0)])).is_err());
    assert!(number(visitor.evaluate(&function("today", vec![]))) > 18000.0);
    let random = number(visitor.evaluate(&function("random", vec![])));
    assert!((0.0..1.0).contains(&random));
}

#[test]
fn document_processor() {
    let doc = Doc {
        nodes: vec![
            Node::Text("Value is ".to_string()),
            Node::Calc(Box::new(Node::BinOp(Box::new(Node::Number(2.0)), Op::Add, Box::new(Node::Number(3.0))))),
            Node::Text(" units".to_string()),
        ],
    };
    let visitor = EvalVisitor { callback: Some(&test_variables), vcs_context: Path::new(".") };
    assert_eq!(process(&doc, &visitor), ("Value is 5 units".to_string(), false));
}
