// Port of KiCad 10.0.8 qa/tests/common/text_eval/test_text_eval_parser_integration.cpp (suite TextEvalParserIntegration).
use kelvin_engine::text_eval::{ExpressionEvaluator, Value};

fn leading_number(text: &str, chars: &str) -> f64 {
    let number: String = text.chars().skip_while(|c| !chars.contains(*c)).take_while(|c| chars.contains(*c)).collect();
    number.parse().unwrap()
}

fn check_close(actual: f64, expected: f64, percent: f64) {
    let diff = (actual - expected).abs();
    assert!(diff <= percent / 100.0 * actual.abs() && diff <= percent / 100.0 * expected.abs(), "{actual} is not close to {expected}");
}

#[test]
fn real_world_scenarios() {
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.set_variable("board_width", 100.0);
    evaluator.set_variable("board_height", 80.0);
    evaluator.set_variable("trace_width", 0.2);
    evaluator.set_variable("component_count", 45.0);
    evaluator.set_variable("revision", 3.0);
    evaluator.set_variable("project_name", "My PCB Project");
    evaluator.set_variable("designer", "John Doe");
    let cases = [
        ("Board area: @{${board_width} * ${board_height}} mm²", "Board area: 8000 mm²"),
        ("Perimeter: @{2 * (${board_width} + ${board_height})} mm", "Perimeter: 360 mm"),
        ("Diagonal: @{format(sqrt(pow(${board_width}, 2) + pow(${board_height}, 2)), 1)} mm", "Diagonal: 128.1 mm"),
        (
            "Project: ${project_name} | Designer: ${designer} | Rev: @{${revision}}",
            "Project: My PCB Project | Designer: John Doe | Rev: 3",
        ),
        (
            "Components: @{${component_count}} | Density: @{format(${component_count} / (${board_width} * ${board_height} / 10000), 2)} per cm²",
            "Components: 45 | Density: 56.25 per cm²",
        ),
        ("Status: @{if(${component_count} > 50, \"Complex\", \"Simple\")} design", "Status: Simple design"),
        ("Status: @{if(${trace_width} >= 0.2, \"Standard\", \"Fine pitch\")} (@{${trace_width}}mm)", "Status: Standard (0.2mm)"),
        (
            "PCB Summary:\n- Size: @{${board_width}}×@{${board_height}}mm\n- Area: @{${board_width} * ${board_height}}mm²\n- Components: @{${component_count}}",
            "PCB Summary:\n- Size: 100×80mm\n- Area: 8000mm²\n- Components: 45",
        ),
    ];
    for (expression, expected) in cases {
        let result = evaluator.evaluate(expression);
        assert!(!evaluator.has_errors(), "{expression}: {}", evaluator.error_summary());
        assert_eq!(result, expected);
    }

    let dated = evaluator.evaluate("Created: @{dateformat(today())} | Build: @{today()} days since epoch");
    assert!(!evaluator.has_errors());
    let rest = dated.strip_prefix("Created: ").unwrap();
    let (date, rest) = rest.split_at(10);
    assert!(date.as_bytes()[4] == b'-' && date.as_bytes()[7] == b'-');
    let days = rest.strip_prefix(" | Build: ").unwrap().strip_suffix(" days since epoch").unwrap();
    assert!(days.chars().all(|c| c.is_ascii_digit()));

    evaluator.evaluate("Invalid: @{${undefined_var}} test");
    assert!(evaluator.has_errors());
}

#[test]
fn callback_variable_resolution() {
    let callback = |name: &str| -> Result<Value, String> {
        match name {
            "dynamic_value" => Ok(Value::Number(42.0)),
            "dynamic_string" => Ok(Value::from("Hello from callback")),
            "computed_value" => Ok(Value::Number((3.14159f64 / 4.0).sin() * 100.0)),
            _ => Err(format!("Variable '{name}' not found in callback")),
        }
    };
    let mut evaluator = ExpressionEvaluator::with_callback(callback);
    assert_eq!(evaluator.evaluate("@{${dynamic_value}}"), "42");
    assert!(!evaluator.has_errors());
    assert_eq!(evaluator.evaluate("Message: ${dynamic_string}"), "Message: Hello from callback");
    assert!(!evaluator.has_errors());
    for (expression, expected) in [("@{format(${computed_value}, 1)}", 70.7), ("@{${dynamic_value} + ${computed_value}}", 112.7)] {
        let result = evaluator.evaluate(expression);
        assert!(!evaluator.has_errors());
        check_close(leading_number(&result, "0123456789."), expected, 10.0);
    }
    assert_eq!(evaluator.evaluate("${nonexistent}"), "${nonexistent}");
    assert!(evaluator.has_errors());
}

#[test]
fn thread_safety() {
    let mut evaluators: Vec<ExpressionEvaluator> = (0..10)
        .map(|i| {
            let mut evaluator = ExpressionEvaluator::new();
            evaluator.set_variable("thread_id", i as f64);
            evaluator.set_variable("multiplier", 5.0);
            evaluator
        })
        .collect();
    for (i, evaluator) in evaluators.iter_mut().enumerate() {
        let result = evaluator.evaluate("@{${thread_id} * ${multiplier}}");
        assert!(!evaluator.has_errors());
        assert_eq!(result.parse::<f64>().unwrap(), (i * 5) as f64);
    }
}

#[test]
fn memory_management() {
    let mut evaluator = ExpressionEvaluator::new();
    let sum: Vec<String> = (0..100).map(|i| i.to_string()).collect();
    assert_eq!(evaluator.evaluate(&format!("@{{{}}}", sum.join(" + "))), "4950");
    assert!(!evaluator.has_errors());
    for i in 0..1000 {
        assert_eq!(evaluator.evaluate(&format!("@{{{i} * 2}}")), (i * 2).to_string());
        assert!(!evaluator.has_errors());
    }
}

#[test]
fn parsing_edge_cases() {
    let mut evaluator = ExpressionEvaluator::new();
    let exact = [
        ("@{ 2 + 3 }", "5"),
        ("@{\t2\t+\t3\t}", "5"),
        ("@{\n2\n+\n3\n}", "5"),
        ("@{\"Hello\\\"World\\\"\"}", "Hello\"World\""),
        ("@{\"Line1\\nLine2\"}", "Line1\nLine2"),
        ("A: @{1+1}, B: @{2*2}, C: @{3^2}", "A: 2, B: 4, C: 9"),
        ("@{((((2))))}", "2"),
        ("@{(2 + 3) * (4 + 5)}", "45"),
        ("No calculations here", "No calculations here"),
        ("", ""),
        ("@{0}", "0"),
        ("@{-0}", "0"),
    ];
    for (expression, expected) in exact {
        let result = evaluator.evaluate(expression);
        assert!(!evaluator.has_errors(), "{expression}: {}", evaluator.error_summary());
        assert_eq!(result, expected);
    }
    for (expression, expected) in [("@{0.1 + 0.2}", 0.3), ("@{1.0 / 3.0}", 0.333333), ("@{1000000 * 1000000}", 1e12)] {
        let result = evaluator.evaluate(expression);
        check_close(leading_number(&result, "0123456789.eE+-"), expected, 1.0);
    }
    assert_eq!(evaluator.evaluate("Good @{2+2} bad @{2+} good @{3+3}"), "Good 4 bad @{2+} good 6");
    assert!(evaluator.has_errors());
}

#[test]
fn real_world_performance() {
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.set_variable("board_layers", 4.0);
    evaluator.set_variable("component_count", 150.0);
    evaluator.set_variable("net_count", 200.0);
    evaluator.set_variable("via_count", 300.0);
    evaluator.set_variable("board_width", 120.0);
    evaluator.set_variable("board_height", 80.0);
    let expressions = [
        "Layer @{${board_layers}}/4",
        "Components: @{${component_count}}",
        "Nets: @{${net_count}}",
        "Vias: @{${via_count}}",
        "Area: @{${board_width} * ${board_height}} mm²",
        "Density: @{format(${component_count} / (${board_width} * ${board_height} / 100), 1)} /cm²",
        "Via density: @{format(${via_count} / (${board_width} * ${board_height} / 100), 1)} /cm²",
        "Layer utilization: @{format(${net_count} / ${board_layers}, 1)} nets/layer",
        "Design complexity: @{if(${component_count} > 100, \"High\", \"Low\")}",
        "Board aspect ratio: @{format(${board_width} / ${board_height}, 2)}:1",
    ];
    let start = std::time::Instant::now();
    for _ in 0..100 {
        for expression in expressions {
            assert!(!evaluator.evaluate(expression).is_empty());
            assert!(!evaluator.has_errors());
        }
    }
    assert!(start.elapsed().as_millis() < 100, "{:?}", start.elapsed());
    for expression in expressions {
        let first = evaluator.evaluate(expression);
        assert_eq!(first, evaluator.evaluate(expression));
    }
}
