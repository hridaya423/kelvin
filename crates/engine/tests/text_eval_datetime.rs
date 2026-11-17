// Port of KiCad 10.0.8 qa/tests/common/text_eval/test_text_eval_parser_datetime.cpp (suite TextEvalParserDateTime).
use kelvin_engine::text_eval::ExpressionEvaluator;

fn check_cases(cases: &[(&str, &str, bool)]) {
    let mut evaluator = ExpressionEvaluator::new();
    for (expression, expected, should_error) in cases {
        let result = evaluator.evaluate(expression);
        if *should_error {
            assert!(evaluator.has_errors(), "expected an error for {expression}, got {result}");
        } else {
            assert!(!evaluator.has_errors(), "error in {expression}: {}", evaluator.error_summary());
            assert_eq!(result, *expected, "{expression}");
        }
    }
}

#[test]
fn date_formatting() {
    check_cases(&[
        ("@{dateformat(0)}", "1970-01-01", false),
        ("@{dateformat(0, \"ISO\")}", "1970-01-01", false),
        ("@{dateformat(0, \"iso\")}", "1970-01-01", false),
        ("@{dateformat(0, \"US\")}", "01/01/1970", false),
        ("@{dateformat(0, \"us\")}", "01/01/1970", false),
        ("@{dateformat(0, \"EU\")}", "01/01/1970", false),
        ("@{dateformat(0, \"european\")}", "01/01/1970", false),
        ("@{dateformat(0, \"long\")}", "January 1, 1970", false),
        ("@{dateformat(0, \"short\")}", "Jan 1, 1970", false),
        ("@{dateformat(365)}", "1971-01-01", false),
        ("@{dateformat(1000)}", "1972-09-27", false),
        ("@{weekdayname(0)}", "Thursday", false),
        ("@{weekdayname(1)}", "Friday", false),
        ("@{weekdayname(2)}", "Saturday", false),
        ("@{weekdayname(3)}", "Sunday", false),
        ("@{weekdayname(4)}", "Monday", false),
        ("@{weekdayname(5)}", "Tuesday", false),
        ("@{weekdayname(6)}", "Wednesday", false),
        ("@{weekdayname(7)}", "Thursday", false),
        ("@{dateformat(-1)}", "1969-12-31", false),
        ("@{weekdayname(-1)}", "Wednesday", false),
    ]);
}

#[test]
fn cjk_date_formatting() {
    check_cases(&[
        ("@{dateformat(0, \"Chinese\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"chinese\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"CN\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"cn\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"Japanese\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"japanese\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"JP\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"jp\")}", "1970年01月01日", false),
        ("@{dateformat(0, \"Korean\")}", "1970년 01월 01일", false),
        ("@{dateformat(0, \"korean\")}", "1970년 01월 01일", false),
        ("@{dateformat(0, \"KR\")}", "1970년 01월 01일", false),
        ("@{dateformat(0, \"kr\")}", "1970년 01월 01일", false),
        ("@{dateformat(365, \"Chinese\")}", "1971年01月01日", false),
        ("@{dateformat(365, \"Japanese\")}", "1971年01月01日", false),
        ("@{dateformat(365, \"Korean\")}", "1971년 01월 01일", false),
        ("@{dateformat(1000, \"Chinese\")}", "1972年09月27日", false),
        ("@{dateformat(1000, \"Japanese\")}", "1972年09月27日", false),
        ("@{dateformat(1000, \"Korean\")}", "1972년 09월 27일", false),
        ("@{dateformat(-1, \"Chinese\")}", "1969年12月31日", false),
        ("@{dateformat(-1, \"Japanese\")}", "1969年12月31日", false),
        ("@{dateformat(-1, \"Korean\")}", "1969년 12월 31일", false),
        ("@{dateformat(789, \"Chinese\")}", "1972年02月29日", false),
        ("@{dateformat(789, \"Japanese\")}", "1972年02月29日", false),
        ("@{dateformat(789, \"Korean\")}", "1972년 02월 29일", false),
    ]);
}

#[test]
fn cjk_date_parsing() {
    check_cases(&[
        ("@{dateformat(0)}", "1970-01-01", false),
        ("@{upper(\"test\")}", "TEST", false),
        ("@{datestring(\"2024-03-15\")}", "19797", false),
        ("@{datestring(\"1970-01-01\")}", "0", false),
        ("@{datestring('2024年03月15日')}", "19797", false),
        ("@{datestring('1970年01月01日')}", "0", false),
        ("@{datestring('2024年01月01日')}", "19723", false),
        ("@{datestring('1972年02月29日')}", "789", false),
        ("@{datestring('1969年12月31日')}", "-1", false),
        ("@{datestring(\"2024년 03월 15일\")}", "19797", false),
        ("@{datestring(\"1970년 01월 01일\")}", "0", false),
        ("@{datestring(\"2024년 01월 01일\")}", "19723", false),
        ("@{datestring(\"1972년 02월 29일\")}", "789", false),
        ("@{datestring(\"1969년 12월 31일\")}", "-1", false),
        ("@{datestring(\"2024년03월15일\")}", "19797", false),
        ("@{datestring(\"1970년01월01일\")}", "0", false),
        ("@{dateformat(datestring('2024年03월15日'), 'ISO')}", "2024-03-15", false),
        ("@{dateformat(datestring('2024년 03월 15일'), 'ISO')}", "2024-03-15", false),
        ("@{dateformat(datestring('1970年01月01日'), 'US')}", "01/01/1970", false),
        ("@{dateformat(datestring('1970년 01월 01일'), 'EU')}", "01/01/1970", false),
        ("@{dateformat(datestring('2024年03월15日'), 'Chinese')}", "2024年03月15日", false),
        ("@{dateformat(datestring('2024년 03월 15일'), 'Korean')}", "2024년 03월 15일", false),
        ("@{datestring('2024年13月15日')}", "", true),
        ("@{datestring('2024년 02월 30일')}", "", true),
        ("@{datestring('2024年02月')}", "", true),
        ("@{datestring('2024년')}", "", true),
    ]);
}

#[test]
fn current_date_time() {
    let mut evaluator = ExpressionEvaluator::new();
    let today = evaluator.evaluate("@{today()}");
    assert!(!evaluator.has_errors());
    let days: f64 = today.parse().unwrap();
    assert!(days > 19000.0 && days < 50000.0);
    let now: f64 = evaluator.evaluate("@{now()}").parse().unwrap();
    assert!(!evaluator.has_errors());
    let current = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as f64;
    assert!((now - current).abs() <= 0.01 * current);
    assert_eq!(evaluator.evaluate("@{today()}"), today);
    let formatted = evaluator.evaluate("@{dateformat(today(), \"ISO\")}");
    assert!(!evaluator.has_errors());
    let bytes = formatted.as_bytes();
    assert!(bytes.len() == 10 && bytes[4] == b'-' && bytes[7] == b'-', "{formatted}");
}

#[test]
fn date_arithmetic() {
    check_cases(&[
        ("@{dateformat(0 + 1)}", "1970-01-02", false),
        ("@{dateformat(0 + 7)}", "1970-01-08", false),
        ("@{dateformat(0 + 30)}", "1970-01-31", false),
        ("@{dateformat(0 + 365)}", "1971-01-01", false),
        ("@{dateformat(365 + 365 + 366)}", "1973-01-01", false),
        ("@{365 - 0}", "365", false),
    ]);
    let mut evaluator = ExpressionEvaluator::new();
    assert!(!evaluator.evaluate("@{weekdayname(today())}").is_empty());
    assert!(!evaluator.has_errors());
}

#[test]
fn date_edge_cases() {
    check_cases(&[
        ("@{dateformat(365 + 365 + 59)}", "1972-02-29", false),
        ("@{dateformat(365 + 365 + 60)}", "1972-03-01", false),
        ("@{dateformat(365 - 1)}", "1970-12-31", false),
        ("@{dateformat(365)}", "1971-01-01", false),
        ("@{dateformat(30)}", "1970-01-31", false),
        ("@{dateformat(31)}", "1970-02-01", false),
        ("@{dateformat(58)}", "1970-02-28", false),
        ("@{dateformat(59)}", "1970-03-01", false),
        ("@{dateformat(36525)}", "2070-01-01", false),
        ("@{dateformat(-365)}", "1969-01-01", false),
        ("@{dateformat(-1)}", "1969-12-31", false),
        ("@{weekdayname(-1)}", "Wednesday", false),
        ("@{weekdayname(-7)}", "Thursday", false),
        ("@{weekdayname(7000)}", "Thursday", false),
    ]);
}

#[test]
fn date_formatting_mixed() {
    let mut evaluator = ExpressionEvaluator::new();
    evaluator.set_variable("days_offset", 100.0);
    for expression in [
        "Today is @{dateformat(today())} which is @{weekdayname(today())}",
        "Date: @{dateformat(0 + ${days_offset}, \"long\")}",
        "In @{format(${days_offset})} days: @{dateformat(today() + ${days_offset})}",
        "@{upper(weekdayname(today()))}",
        "@{lower(dateformat(today(), \"long\"))}",
        "Start: @{dateformat(0)} End: @{dateformat(365)} Duration: @{365 - 0} days",
    ] {
        let result = evaluator.evaluate(expression);
        assert!(!evaluator.has_errors(), "{expression}: {result}");
        assert!(!result.is_empty());
    }
}

#[test]
fn date_performance() {
    let mut evaluator = ExpressionEvaluator::new();
    let start = std::time::Instant::now();
    for i in 0..1000 {
        evaluator.evaluate(&format!("@{{dateformat({i})}}"));
        assert!(!evaluator.has_errors());
    }
    assert!(start.elapsed().as_millis() < 100, "{:?}", start.elapsed());
}
