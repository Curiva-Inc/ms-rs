//! Calls the port directly from Rust (no Node): durations to milliseconds and back.
//!
//! Run: `cargo run --release --example basic` in `rust/index-rs`.

use index_rs::port;
use serde_json::{json, Value};

fn main() {
    for text in ["2 days", "1d", "10h", "2.5 hrs", "1m", "5s", "100"] {
        let ms = port::parse(text.to_string()).expect("parse");
        println!("parse({text:?}) = {ms}");
    }

    // `ms` turns a string into milliseconds and a number into a short string.
    assert_eq!(port::ms(Value::from("1h"), None), Ok(Value::from(3_600_000)));
    assert_eq!(port::ms(Value::from(60_000), None), Ok(Value::from("1m")));

    // `format` with { long: true } spells the unit out.
    let long = Some(json!({ "long": true }));
    for ms in [500.0, 1_000.0, 90_000.0, 3_600_000.0, 172_800_000.0] {
        let short = port::format(ms, None).unwrap();
        let spelled = port::format(ms, long.clone()).unwrap();
        println!("format({ms}) = {short:6} long: {spelled}");
    }
    assert_eq!(port::format(172_800_000.0, long).unwrap(), "2 days");

    // Unreadable input: parse gives NaN, ms with a non-string, non-number gives an error.
    assert!(port::parse("one fortnight".into()).unwrap().is_nan());
    assert!(port::ms(Value::Null, None).is_err());
}
