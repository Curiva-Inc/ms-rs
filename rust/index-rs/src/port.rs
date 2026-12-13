//! The Rust port of `src/index.ts` (the `ms` library): parse and format durations.

#![forbid(unsafe_code)]

use crate::js;
use regex::Regex;
use serde_json::Value;
use std::sync::OnceLock;

const S: f64 = 1000.0;
const M: f64 = S * 60.0;
const H: f64 = M * 60.0;
const D: f64 = H * 24.0;
const W: f64 = D * 7.0;
const Y: f64 = D * 365.25;
const MO: f64 = Y / 12.0;

fn unit_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // ASCII only, like the JS pattern without the `u` flag: `\d` is 0-9 and `/i` never
        // folds a non-ASCII letter onto an ASCII one.
        Regex::new(
            r"(?i-u)^(?P<value>-?[0-9]*\.?[0-9]+) *(?P<unit>milliseconds?|msecs?|ms|seconds?|secs?|s|minutes?|mins?|m|hours?|hrs?|h|days?|d|weeks?|w|months?|mo|years?|yrs?|y)?$",
        )
        .expect("the unit pattern is valid") // INFALLIBLE: a constant pattern that compiles, checked by every test run
    })
}

/// `JSON.stringify` of a string given as UTF-16 units (lone surrogates become `\udxxx`).
fn json_quote_units(units: &[u16]) -> String {
    let mut out = String::from("\"");
    for r in char::decode_utf16(units.iter().copied()) {
        match r {
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{c}') => out.push_str("\\f"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok(c) if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            Ok(c) => out.push(c),
            Err(e) => out.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
        }
    }
    out.push('"');
    out
}

fn json_quote(s: &str) -> String {
    json_quote_units(&s.encode_utf16().collect::<Vec<u16>>())
}

/// `JSON.stringify(value)` used inside a template literal: `undefined` prints as "undefined".
/// `None` means a position where JSON.stringify yields `undefined` (omitted in objects, null in arrays).
fn stringify(value: &Value) -> Option<String> {
    if js::is_undefined(value) {
        return None;
    }
    if let Some(n) = js::as_number(value) {
        return Some(if n.is_finite() {
            js::number_to_string(n)
        } else {
            "null".into()
        });
    }
    if let Some(units) = js::string_units(value) {
        return Some(json_quote_units(&units));
    }
    match value {
        Value::Null => Some("null".into()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(js::number_to_string(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => Some(json_quote(s)),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .map(|v| stringify(v).unwrap_or_else(|| "null".into()))
                .collect();
            Some(format!("[{}]", parts.join(",")))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .filter_map(|(k, v)| stringify(v).map(|v| format!("{}:{}", json_quote(k), v)))
                .collect();
            Some(format!("{{{}}}", parts.join(",")))
        }
    }
}

fn truthy(value: &Value) -> bool {
    if js::is_undefined(value) {
        return false;
    }
    if let Some(n) = js::as_number(value) {
        return !(n == 0.0 || n.is_nan());
    }
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `options?.long`
fn wants_long(options: &Option<Value>) -> bool {
    match options {
        Some(Value::Object(o)) if !js::is_undefined(&Value::Object(o.clone())) => {
            o.get("long").is_some_and(truthy)
        }
        _ => false,
    }
}

fn parse_units(units: &[u16], text: Option<&str>) -> Result<f64, String> {
    if units.is_empty() || units.len() > 100 {
        return Err(format!(
            "Error: Value provided to ms.parse() must be a string with length between 1 and 99. value={}",
            json_quote_units(units)
        ));
    }
    let Some(text) = text else {
        return Ok(f64::NAN);
    };
    let Some(caps) = unit_regex().captures(text) else {
        return Ok(f64::NAN);
    };
    let value = &caps["value"];
    let n: f64 = value
        .parse()
        .map_err(|_| format!("Error: cannot read {value}"))?;
    let unit = caps
        .name("unit")
        .map_or("ms", |u| u.as_str())
        .to_ascii_lowercase();
    let factor = match unit.as_str() {
        "years" | "year" | "yrs" | "yr" | "y" => Y,
        "months" | "month" | "mo" => MO,
        "weeks" | "week" | "w" => W,
        "days" | "day" | "d" => D,
        "hours" | "hour" | "hrs" | "hr" | "h" => H,
        "minutes" | "minute" | "mins" | "min" | "m" => M,
        "seconds" | "second" | "secs" | "sec" | "s" => S,
        _ => 1.0,
    };
    Ok(if factor == 1.0 { n } else { n * factor })
}

/// Port of `ms` (`src/index.ts:50`).
pub fn ms(value: Value, options: Option<Value>) -> Result<Value, String> {
    if let Some(units) = js::string_units(&value) {
        let text = String::from_utf16(&units).ok();
        return parse_units(&units, text.as_deref()).map(js::number);
    }
    if let Some(n) = js::as_number(&value) {
        return format(n, options).map(Value::String);
    }
    Err(format!(
        "Error: Value provided to ms() must be a string or number. value={}",
        stringify(&value).unwrap_or_else(|| "undefined".into())
    ))
}

/// Port of `parse` (`src/index.ts:71`).
pub fn parse(str: String) -> Result<f64, String> {
    let units: Vec<u16> = str.encode_utf16().collect();
    parse_units(&units, Some(&str))
}

/// Port of `parseStrict` (`src/index.ts:156`).
pub fn parse_strict(value: String) -> Result<f64, String> {
    parse(value)
}

fn rounded(x: f64) -> String {
    js::number_to_string(js::math_round(x))
}

fn plural(ms: f64, ms_abs: f64, n: f64, name: &str) -> String {
    let is_plural = ms_abs >= n * 1.5;
    format!(
        "{} {}{}",
        rounded(ms / n),
        name,
        if is_plural { "s" } else { "" }
    )
}

/// Port of `format` (`src/index.ts:225`).
pub fn format(ms: f64, options: Option<Value>) -> Result<String, String> {
    if !ms.is_finite() {
        return Err("Error: Value provided to ms.format() must be of type number.".into());
    }
    let a = ms.abs();
    if wants_long(&options) {
        for (n, name) in [
            (Y, "year"),
            (MO, "month"),
            (W, "week"),
            (D, "day"),
            (H, "hour"),
            (M, "minute"),
            (S, "second"),
        ] {
            if a >= n {
                return Ok(plural(ms, a, n, name));
            }
        }
        return Ok(format!("{} ms", js::number_to_string(ms)));
    }
    for (n, name) in [
        (Y, "y"),
        (MO, "mo"),
        (W, "w"),
        (D, "d"),
        (H, "h"),
        (M, "m"),
        (S, "s"),
    ] {
        if a >= n {
            return Ok(format!("{}{}", rounded(ms / n), name));
        }
    }
    Ok(format!("{}ms", js::number_to_string(ms)))
}
