// Port of KiCad 10.0.8 qa/tests/common/text_eval/test_text_eval_numeric_compat.cpp (suite TextEvalNumericCompat).
use kelvin_engine::libeval::units::EdaUnits;
use kelvin_engine::text_eval::{ExpressionEvaluator, NumericEvaluatorCompat, Value};

fn close(text: &str, expected: f64, percent: f64) {
    let actual: f64 = text.parse().unwrap_or(0.0);
    let diff = (actual - expected).abs();
    assert!(diff <= percent / 100.0 * actual.abs() && diff <= percent / 100.0 * expected.abs(), "{text} is not close to {expected}");
}

#[test]
fn basic() {
    let mut evaluator = ExpressionEvaluator::new();
    assert_eq!(evaluator.evaluate("@{1}"), "1");
    assert!(!evaluator.has_errors());
}

#[test]
fn set_var() {
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.set_variable("MoL", 42.0);
    assert_eq!(evaluator.evaluate("@{1 + ${MoL}}"), "43");
    assert!(!evaluator.has_errors());
    evaluator.set_variable("MoL", 422.0);
    assert_eq!(evaluator.evaluate("@{1 + ${MoL}}"), "423");
    assert!(!evaluator.has_errors());
    evaluator.set_variable("pi", 3.14);
    assert!(evaluator.has_variable("pi"));
    assert!(evaluator.remove_variable("pi"));
    assert!(!evaluator.has_variable("pi"));
    assert!(evaluator.has_variable("MoL"));
    evaluator.set_variable("piish", 3.1);
    assert_eq!(evaluator.evaluate("@{1 + ${MoL} + ${piish}}"), "426.1");
    assert!(!evaluator.has_errors());
    evaluator.clear_variables();
    assert!(!evaluator.has_variable("MoL"));
    assert!(!evaluator.has_variable("piish"));
}

#[test]
fn valid_results() {
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.evaluate("@{}");
    assert!(evaluator.has_errors());
    let cases = [
        ("@{1}", "1"),
        ("@{1.5}", "1.5"),
        ("@{1+2}", "3"),
        ("@{1 + 2}", "3"),
        ("@{1.5 + 0.2 + 0.1}", "1.8"),
        ("@{3 - 10}", "-7"),
        ("@{1 + 2 + 10 + 1000.05}", "1013.05"),
        ("@{1 + 2 - 4 * 20 / 2}", "-37"),
        ("@{(1)}", "1"),
        ("@{-(1 + (2 - 4)) * 20.8 / 2}", "10.4"),
        ("@{+2 - 1}", "1"),
    ];
    for (input, expected) in cases {
        assert_eq!(evaluator.evaluate(input), expected, "{input}");
        assert!(!evaluator.has_errors(), "{input}");
    }
}

#[test]
fn invalid_results() {
    let mut evaluator = ExpressionEvaluator::new();
    for input in ["@{1+}", "@{*2 + 1}", "@{1 / 0}", "@{1 + ${unknown}}", "@{(1 + 2}", "@{1 + 2)}", "@{1 $ 2}"] {
        let result = evaluator.evaluate(input);
        assert!(evaluator.has_errors(), "{input}");
        if input.contains("${unknown}") {
            assert_eq!(result, input);
        }
    }
}

#[test]
fn variable_expressions() {
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.set_variable("x", 10.0);
    evaluator.set_variable("y", 5.0);
    let cases = [
        ("@{${x}}", "10"),
        ("@{${y}}", "5"),
        ("@{${x} + ${y}}", "15"),
        ("@{${x} * ${y}}", "50"),
        ("@{${x} - ${y}}", "5"),
        ("@{${x} / ${y}}", "2"),
        ("@{(${x} + ${y}) * 2}", "30"),
    ];
    for (input, expected) in cases {
        assert_eq!(evaluator.evaluate(input), expected, "{input}");
        assert!(!evaluator.has_errors());
    }
    for input in ["@{${undefined}}", "@{${x} + ${undefined}}"] {
        assert_eq!(evaluator.evaluate(input), input);
        assert!(evaluator.has_errors());
    }
}

#[test]
fn math_functions() {
    let mut evaluator = ExpressionEvaluator::new();
    let cases = [
        ("@{abs(-5)}", "5"),
        ("@{min(3, 7)}", "3"),
        ("@{max(3, 7)}", "7"),
        ("@{sqrt(16)}", "4"),
        ("@{ceil(3.2)}", "4"),
        ("@{floor(3.8)}", "3"),
        ("@{round(3.6)}", "4"),
        ("@{pow(2, 3)}", "8"),
        ("@{sum(1, 2, 3)}", "6"),
        ("@{avg(2, 4, 6)}", "4"),
    ];
    for (input, expected) in cases {
        assert_eq!(evaluator.evaluate(input), expected, "{input}");
        assert!(!evaluator.has_errors());
    }
}

#[test]
fn unit_support() {
    let mut evaluator_mm = ExpressionEvaluator::with_units(EdaUnits::Mm);
    let evaluator_inch = ExpressionEvaluator::with_units(EdaUnits::Inch);
    let evaluator_mil = ExpressionEvaluator::with_units(EdaUnits::Mils);
    assert_eq!(evaluator_mm.default_units(), EdaUnits::Mm);
    assert_eq!(evaluator_inch.default_units(), EdaUnits::Inch);
    assert_eq!(evaluator_mil.default_units(), EdaUnits::Mils);
    evaluator_mm.set_default_units(EdaUnits::Inch);
    assert_eq!(evaluator_mm.default_units(), EdaUnits::Inch);
    assert_eq!(evaluator_mm.evaluate("@{1 + 2}"), "3");
    assert!(!evaluator_mm.has_errors());

    let callback = |name: &str| -> Result<Value, String> {
        if name == "width" { Ok(Value::Number(10.0)) } else { Err(format!("Variable not found: {name}")) }
    };
    let mut evaluator_callback = ExpressionEvaluator::with_callback(callback);
    evaluator_callback.set_default_units(EdaUnits::Mm);
    assert_eq!(evaluator_callback.default_units(), EdaUnits::Mm);
    assert!(evaluator_callback.has_variable_callback());
    assert_eq!(evaluator_callback.evaluate("@{${width} * 2}"), "20");
    assert!(!evaluator_callback.has_errors());
}

#[test]
fn unit_infrastructure_readiness() {
    let mut evaluator_mm = ExpressionEvaluator::with_units(EdaUnits::Mm);
    let mut evaluator_inch = ExpressionEvaluator::with_units(EdaUnits::Inch);
    let mut evaluator_mil = ExpressionEvaluator::with_units(EdaUnits::Mils);
    let mut evaluator_cm = ExpressionEvaluator::with_units(EdaUnits::Cm);
    let mut evaluator_um = ExpressionEvaluator::with_units(EdaUnits::Um);
    assert_eq!(evaluator_cm.default_units(), EdaUnits::Cm);
    assert_eq!(evaluator_um.default_units(), EdaUnits::Um);
    evaluator_mm.set_default_units(EdaUnits::Inch);
    assert_eq!(evaluator_mm.default_units(), EdaUnits::Inch);
    evaluator_inch.set_default_units(EdaUnits::Mils);
    assert_eq!(evaluator_inch.default_units(), EdaUnits::Mils);
    assert_eq!(evaluator_mm.evaluate("@{5 * 2}"), "10");
    assert_eq!(evaluator_inch.evaluate("@{3.5 + 1.5}"), "5");
    assert_eq!(evaluator_mil.evaluate("@{100 / 4}"), "25");
    assert_eq!(evaluator_cm.evaluate("@{(10 + 5) * 2 - 1}"), "29");
    evaluator_um.set_variable("length", 25.4);
    assert_eq!(evaluator_um.evaluate("@{${length} * 2}"), "50.8");

    let mut persistent = ExpressionEvaluator::with_units(EdaUnits::Mils);
    persistent.evaluate("@{1 + 1}");
    persistent.set_variable("test", 42.0);
    persistent.evaluate("@{${test} + 8}");
    assert_eq!(persistent.default_units(), EdaUnits::Mils);
    assert_eq!(persistent.evaluate("@{${test} + 8}"), "50");
}

#[test]
fn unit_mixing_expectations() {
    let mut evaluator = ExpressionEvaluator::with_units(EdaUnits::Mm);
    assert_eq!(evaluator.evaluate("@{2 + 3}"), "5");
    assert_eq!(evaluator.evaluate("@{(1 + 2) * 3}"), "9");
    close(&evaluator.evaluate("@{25.4 + 12.7}"), 38.1, 0.01);
    evaluator.set_variable("inch_in_mm", 25.4);
    evaluator.set_variable("mil_in_mm", 0.0254);
    assert_eq!(evaluator.evaluate("@{${inch_in_mm} + ${mil_in_mm}}"), "25.4254");
    evaluator.set_variable("mm_part", 1.0);
    evaluator.set_variable("in_part", 25.4);
    assert_eq!(evaluator.evaluate("@{${mm_part} + ${in_part}}"), "26.4");
    evaluator.set_variable("one_inch", 25.4);
    evaluator.set_variable("thousand_mils", 25.4);
    assert_eq!(evaluator.evaluate("@{${one_inch} + ${thousand_mils}}"), "50.8");
    assert_eq!(evaluator.evaluate("@{1mm}"), "1");
    assert_eq!(evaluator.evaluate("@{1in}"), "25.4");
    assert_eq!(evaluator.evaluate("@{1000mil}"), "25.4");
    assert_eq!(evaluator.evaluate("@{1mm + 1in}"), "26.4");
    assert_eq!(evaluator.evaluate("@{1in + 1000mil}"), "50.8");
    assert_eq!(evaluator.evaluate("@{10mm + 0.5in + 500mil}"), "35.4");
    assert_eq!(evaluator.evaluate("@{1 mm}"), "1");
    assert_eq!(evaluator.evaluate("@{1 in}"), "25.4");
    evaluator.set_variable("width", 10.0);
    assert_eq!(evaluator.evaluate("@{${width}mm + 1in}"), "35.4");
    assert_eq!(evaluator.evaluate("@{${width} * 1mm + 1in}"), "35.4");
    let mut evaluator_inch = ExpressionEvaluator::with_units(EdaUnits::Inch);
    assert_eq!(evaluator_inch.evaluate("@{1in}"), "1");
    assert_eq!(evaluator_inch.evaluate("@{25.4mm}"), "1");
}

#[test]
fn actual_unit_parsing() {
    let mut evaluator = ExpressionEvaluator::with_units(EdaUnits::Mm);
    let cases = [
        ("@{2+3}", "5"),
        ("@{1}", "1"),
        ("@{1in}", "25.4"),
        ("@{1mil}", "0.0254"),
        ("@{1mm}", "1"),
        ("@{1000mil}", "25.4"),
        ("@{1mm + 1in}", "26.4"),
        ("@{1in + 1000mil}", "50.8"),
        ("@{10mm + 0.5in + 500mil}", "35.4"),
        ("@{1 mm}", "1"),
        ("@{1cm}", "10"),
        ("@{1000um}", "1"),
        ("@{1\"}", "25.4"),
    ];
    for (input, expected) in cases {
        assert_eq!(evaluator.evaluate(input), expected, "{input}");
    }
    close(&evaluator.evaluate("@{(1in + 500mil) * 2}"), 76.2, 0.001);
    let mut evaluator_inch = ExpressionEvaluator::with_units(EdaUnits::Inch);
    assert_eq!(evaluator_inch.evaluate("@{1in}"), "1");
    close(&evaluator_inch.evaluate("@{25.4mm}"), 1.0, 0.1);
    assert_eq!(evaluator_inch.evaluate("@{1in + 1000mil}"), "2");
}

#[test]
fn unit_parsing_edge_cases() {
    let mut evaluator = ExpressionEvaluator::with_units(EdaUnits::Mm);
    evaluator.evaluate("@{1xyz}");
    let cases = [("@{25.4}", "25.4"), ("@{0mm}", "0"), ("@{0in}", "0"), ("@{2.54cm}", "25.4"), ("@{0.5in}", "12.7"), ("@{1um}", "0.001")];
    for (input, expected) in cases {
        assert_eq!(evaluator.evaluate(input), expected, "{input}");
    }
}

#[test]
fn numeric_evaluator_compatibility() {
    let mut eval = NumericEvaluatorCompat::new(EdaUnits::Mm);
    assert!(eval.process("1 + 2"));
    assert!(eval.is_valid());
    assert_eq!(eval.result(), "3");
    assert_eq!(eval.original_text(), "1 + 2");
    eval.set_var("x", 5.0);
    eval.set_var("y", 3.0);
    assert!(eval.process("x + y"));
    assert_eq!(eval.result(), "8");
    assert_eq!(eval.get_var("x"), 5.0);
    assert_eq!(eval.get_var("y"), 3.0);
    assert_eq!(eval.get_var("undefined"), 0.0);
    assert!(eval.process("1in + 1mm"));
    assert_eq!(eval.result(), "26.4");
    assert!(eval.process("sqrt(16)"));
    assert_eq!(eval.result(), "4");
    assert!(!eval.process("1 + * 2"));
    assert!(!eval.is_valid());
    eval.clear();
    assert_eq!(eval.get_var("x"), 5.0);
    assert!(eval.process("x * 2"));
    assert_eq!(eval.result(), "10");
    eval.remove_var("x");
    assert_eq!(eval.get_var("x"), 0.0);
    assert_eq!(eval.get_var("y"), 3.0);
    eval.clear_var();
    assert_eq!(eval.get_var("y"), 0.0);
    assert!(eval.process("42"));
    assert_eq!(eval.result(), "42");
    assert!(eval.process("3.14"));
    assert_eq!(eval.result(), "3.14");
}

#[test]
fn unit_parsing_priority() {
    let mut evaluator = ExpressionEvaluator::with_units(EdaUnits::Mm);
    let cases = [
        ("@{40mil}", 1.016),
        ("@{10mm}", 10.0),
        ("@{1000um}", 1.0),
        ("@{1mm + 40mil}", 2.016),
        ("@{1k}", 1000.0),
        ("@{40m}", 0.04),
        ("@{100thou}", 2.54),
    ];
    for (input, expected) in cases {
        close(&evaluator.evaluate(input), expected, 0.01);
    }
}

#[test]
fn rkm_component_values() {
    let cases = [("@{330R/2}", 165.0), ("@{3k3/2}", 1650.0), ("@{3M3}", 3.3e6), ("@{4F7}", 4.7), ("@{3E3}", 3000.0), ("@{1E+sqrt(4)}", 1e18)];
    for (input, expected) in cases {
        let mut evaluator = ExpressionEvaluator::new();
        let result = evaluator.evaluate(input);
        assert!(!evaluator.has_errors(), "{input}");
        close(&result, expected, 0.01);
    }
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.evaluate("@{1Rin}");
    assert!(evaluator.has_errors());
}
