use crate::Json;
use crate::value::{c_prefix, compare_double};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PrintError;
impl fmt::Display for PrintError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("cJSON_Invalid cannot be printed")
    }
}
impl Error for PrintError {}

impl Json {
    /// cJSON_Print formatting (tabs and newlines in objects, spaces after array commas).
    pub fn print(&self) -> Result<String, PrintError> {
        render(self, true)
    }

    /// cJSON_PrintUnformatted formatting.
    pub fn print_unformatted(&self) -> Result<String, PrintError> {
        render(self, false)
    }
}

fn render(item: &Json, formatted: bool) -> Result<String, PrintError> {
    let mut output = String::new();
    print_value(item, formatted, 0, &mut output)?;
    Ok(output)
}

fn print_value(
    item: &Json,
    formatted: bool,
    depth: usize,
    output: &mut String,
) -> Result<(), PrintError> {
    match item {
        Json::Invalid => return Err(PrintError),
        Json::Null => output.push_str("null"),
        Json::False => output.push_str("false"),
        Json::True => output.push_str("true"),
        Json::Number(number) => output.push_str(&format_number(*number)),
        Json::Raw(raw) => {
            // cJSON stores raw text as a NUL-terminated allocation.
            output.push_str(std::str::from_utf8(c_prefix(raw)).expect("c_prefix of str is UTF-8"));
        }
        Json::String(value) => print_string(value, output),
        Json::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                    if formatted {
                        output.push(' ');
                    }
                }
                print_value(item, formatted, depth + 1, output)?;
            }
            output.push(']');
        }
        Json::Object(items) => {
            output.push('{');
            if formatted {
                output.push('\n');
            }
            for (index, (key, value)) in items.iter().enumerate() {
                if formatted {
                    for _ in 0..=depth {
                        output.push('\t');
                    }
                }
                print_string(key, output);
                output.push(':');
                if formatted {
                    output.push('\t');
                }
                print_value(value, formatted, depth + 1, output)?;
                if index + 1 < items.len() {
                    output.push(',');
                }
                if formatted {
                    output.push('\n');
                }
            }
            if formatted {
                for _ in 0..depth {
                    output.push('\t');
                }
            }
            output.push('}');
        }
    }
    Ok(())
}

fn print_string(value: &str, output: &mut String) {
    output.push('"');
    let prefix = std::str::from_utf8(c_prefix(value)).expect("truncating at NUL preserves UTF-8");
    for character in prefix.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\u{8}' => output.push_str("\\b"),
            '\u{c}' => output.push_str("\\f"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            '\u{0}'..='\u{1f}' => {
                const HEX: &[u8; 16] = b"0123456789abcdef";
                let byte = character as u8;
                output.push_str("\\u00");
                output.push(HEX[(byte >> 4) as usize] as char);
                output.push(HEX[(byte & 15) as usize] as char);
            }
            _ => output.push(character),
        }
    }
    output.push('"');
}

/// Reproduce the two-stage `%1.15g` / `%1.17g` strategy used by cJSON.
pub(crate) fn format_number(number: f64) -> String {
    if !number.is_finite() {
        return "null".to_owned();
    }
    let integer = if number >= i32::MAX as f64 {
        i32::MAX
    } else if number <= i32::MIN as f64 {
        i32::MIN
    } else if number.is_nan() {
        0
    } else {
        number as i32
    };
    if number == integer as f64 {
        return integer.to_string();
    }
    let candidate = format_general(number, 15);
    let roundtrips = candidate
        .parse::<f64>()
        .is_ok_and(|parsed| compare_double(parsed, number));
    if roundtrips {
        candidate
    } else {
        format_general(number, 17)
    }
}

/// Format a finite double like C printf's `%.*g` in the C locale.
fn format_general(value: f64, precision: usize) -> String {
    let scientific = format!("{:.*e}", precision - 1, value);
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("Rust scientific format contains e");
    let exponent: i32 = exponent
        .parse()
        .expect("Rust scientific exponent is an integer");
    if exponent < -4 || exponent >= precision as i32 {
        let mantissa = trim_decimal(mantissa.to_owned());
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.unsigned_abs())
    } else {
        let decimal_places = (precision as i32 - exponent - 1).max(0) as usize;
        trim_decimal(format!("{:.*}", decimal_places, value))
    }
}

fn trim_decimal(mut value: String) -> String {
    if value.contains('.') {
        while value.ends_with('0') {
            value.pop();
        }
        if value.ends_with('.') {
            value.pop();
        }
    }
    value
}
