//! Replays `cases.jsonl` (what the original TypeScript did, recorded by rust-anything) against the port,
//! directly in Rust: no Node, no napi bridge. `rust-anything diff` makes the same comparison through the
//! bridge; this one runs in a plain `cargo test`.
//!
//! Plus a few hand-written checks of the documented behaviour of `ms`, so that a failure reads as a sentence.

use index_rs::{js, port};
use serde_json::Value;

/// What a call returned, in the shape `cases.jsonl` records it: `Ok(value)` or `Err("Type: message")`.
fn call(function: &str, args: &[Value]) -> Result<Value, String> {
    let text = |v: &Value| -> String {
        let units = js::string_units(v).unwrap_or_else(|| panic!("{function}: argument {v} is not a string"));
        String::from_utf16(&units).expect("recorded strings are well-formed")
    };
    match function {
        "ms" => port::ms(args[0].clone(), args.get(1).cloned()),
        "parse" => port::parse(text(&args[0])).map(js::number),
        "parseStrict" => port::parse_strict(text(&args[0])).map(js::number),
        "format" => {
            let ms = js::as_number(&args[0]).unwrap_or_else(|| panic!("format: argument {} is not a number", args[0]));
            port::format(ms, args.get(1).cloned()).map(Value::String)
        }
        other => panic!("unknown function {other}"),
    }
}

#[test]
fn every_recorded_case_matches() {
    let cases = include_str!("../cases.jsonl");
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    let mut mismatches = Vec::new();
    for (line_no, line) in cases.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let case: Value = serde_json::from_str(line).expect("valid JSON line");
        let function = case["fn"].as_str().expect("fn");
        let args = case["args"].as_array().expect("args");
        let expected = match (case.get("ok"), case.get("error")) {
            (Some(ok), None) => Ok(ok.clone()),
            (None, Some(message)) => Err(format!(
                "{}: {}",
                case["error_type"].as_str().expect("error_type"),
                message.as_str().expect("error message")
            )),
            _ => panic!("line {}: neither ok nor error", line_no + 1),
        };
        let got = call(function, args);
        if got != expected {
            mismatches.push(format!("line {}: {function}{args:?}: got {got:?}, recorded {expected:?}", line_no + 1));
        }
        *counts.entry(function.to_string()).or_default() += 1;
    }
    assert!(mismatches.is_empty(), "{} mismatches:\n{}", mismatches.len(), mismatches.join("\n"));
    // The recording has cases for all four exports; an empty or truncated file must not pass.
    assert_eq!(counts.len(), 4, "{counts:?}");
    assert!(counts.values().all(|&n| n >= 200), "{counts:?}");
}

fn parse(s: &str) -> f64 {
    port::parse(s.to_string()).unwrap()
}

fn format(ms: f64, long: bool) -> String {
    port::format(ms, long.then(|| serde_json::json!({ "long": true }))).unwrap()
}

#[test]
fn parse_reads_units() {
    assert_eq!(parse("100"), 100.0);
    assert_eq!(parse("1s"), 1_000.0);
    assert_eq!(parse("1m"), 60_000.0);
    assert_eq!(parse("1h"), 3_600_000.0);
    assert_eq!(parse("2d"), 172_800_000.0);
    assert_eq!(parse("3w"), 1_814_400_000.0);
    assert_eq!(parse("1y"), 31_557_600_000.0);
    assert_eq!(parse("1.5h"), 5_400_000.0);
    assert_eq!(parse("-3 days"), -259_200_000.0);
    assert_eq!(parse("1   s"), 1_000.0);
    assert_eq!(parse("53 milliseconds"), 53.0);
    assert_eq!(parse("1 HOUR"), 3_600_000.0, "units are case-insensitive");
    assert_eq!(parse(".5ms"), 0.5);
}

#[test]
fn parse_rejects_what_it_cannot_read() {
    for text in ["", "☃", "10-.5", "ms", "1 fortnight", " 1s", "1s "] {
        match port::parse(text.to_string()) {
            Ok(n) => assert!(n.is_nan(), "{text:?} parsed as {n}"),
            Err(message) => assert!(message.starts_with("Error: "), "{text:?}: {message}"),
        }
    }
    // Empty and over-long strings are errors, not NaN.
    assert!(port::parse(String::new()).is_err());
    assert!(port::parse("1".repeat(101)).is_err());
    assert!(parse(&"1".repeat(100)) > 1e99, "100 characters is still accepted");
}

#[test]
fn format_picks_the_largest_unit() {
    assert_eq!(format(500.0, false), "500ms");
    assert_eq!(format(1_000.0, false), "1s");
    assert_eq!(format(60_000.0, false), "1m");
    assert_eq!(format(3_600_000.0, false), "1h");
    assert_eq!(format(86_400_000.0, false), "1d");
    assert_eq!(format(-3_600_000.0, false), "-1h");
    assert_eq!(format(234_234_234.0, false), "3d");

    assert_eq!(format(500.0, true), "500 ms");
    assert_eq!(format(1_000.0, true), "1 second");
    assert_eq!(format(1_200.0, true), "1 second", "below 1.5 units the name is singular");
    assert_eq!(format(10_000.0, true), "10 seconds");
    assert_eq!(format(3_600_000.0, true), "1 hour");
    assert_eq!(format(-86_400_000.0 * 3.0, true), "-3 days");

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(port::format(bad, None).is_err(), "{bad}");
    }
}

#[test]
fn ms_dispatches_on_the_argument_type() {
    let ms = |v: Value| port::ms(v, None);
    assert_eq!(ms(Value::from("2h")), Ok(Value::from(7_200_000)));
    assert_eq!(ms(Value::from(7_200_000)), Ok(Value::from("2h")));
    assert_eq!(port::ms(Value::from(7_200_000), Some(serde_json::json!({ "long": true }))), Ok(Value::from("2 hours")));
    for not_a_duration in [Value::Null, Value::Bool(true), serde_json::json!([]), serde_json::json!({})] {
        let message = ms(not_a_duration.clone()).unwrap_err();
        assert!(message.contains("must be a string or number"), "{not_a_duration}: {message}");
    }
    // Formatting and parsing are inverses on whole units (as long as the next unit up is not reached:
    // six weeks would come back as "1mo").
    for text in ["1s", "5m", "3h", "2d", "3w", "1y"] {
        let millis = ms(Value::from(text)).unwrap();
        assert_eq!(ms(millis), Ok(Value::from(text)), "{text}");
    }
}
