#![forbid(unsafe_code)]
//! Deterministic property/fuzz-style differential testing over generated input.

mod common;
use cjson_rs::{minify, parse_bytes_with_opts, parse_with_opts};
use common::{hex, run_hex};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

fn whitespace(rng: &mut Rng) -> &'static str {
    ["", " ", "\n", " \t", "\r\n", "\u{b}", "\u{1f}"][rng.below(7)]
}

fn number(rng: &mut Rng) -> String {
    match rng.below(12) {
        0 => "0".into(),
        1 => "-0".into(),
        2 => format!("0{}", rng.below(1000)),
        3 => format!("{}.{}", rng.next(), rng.next()),
        4 => format!(
            "-{}.{}e-{}",
            rng.below(10000),
            rng.below(10000),
            rng.below(300)
        ),
        5 => format!("{}E+{}", rng.below(10000), rng.below(300)),
        6 => "1e+".into(),
        7 => "1.".into(),
        8 => "9999999999999999999999999999999999999999999999912345678901234567".into(),
        9 => format!("{}", f64::from_bits(rng.next())),
        10 => format!("-{}-{}", rng.below(100), rng.below(100)),
        _ => format!("{}", rng.next()),
    }
}

fn string(rng: &mut Rng) -> String {
    let mut output = String::from("\"");
    for _ in 0..rng.below(12) {
        match rng.below(18) {
            0 => output.push_str("\\\""),
            1 => output.push_str("\\\\"),
            2 => output.push_str("\\/"),
            3 => output.push_str("\\b\\f\\n\\r\\t"),
            4 => output.push_str("\\u20AC"),
            5 => output.push_str("\\uD83D\\udc31"),
            6 => output.push_str("\\u0000"),
            7 => output.push_str("\\uNOPE"),
            8 => output.push('猫'),
            9 => output.push('🐱'),
            10 => output.push('\n'),
            11 => output.push(' '),
            12 => output.push('\u{1}'),
            _ => output.push((b'a' + rng.below(26) as u8) as char),
        }
    }
    output.push('"');
    output
}

fn value(rng: &mut Rng, depth: usize) -> String {
    let choice = if depth == 0 {
        rng.below(6)
    } else {
        rng.below(8)
    };
    match choice {
        0 => "null".into(),
        1 => "true".into(),
        2 => "false".into(),
        3 => number(rng),
        4 | 5 => string(rng),
        6 => {
            let mut output = format!("[{}", whitespace(rng));
            for index in 0..rng.below(5) {
                if index > 0 {
                    output.push_str(&format!("{}{}", whitespace(rng), ","));
                }
                output.push_str(whitespace(rng));
                output.push_str(&value(rng, depth - 1));
                output.push_str(whitespace(rng));
            }
            output.push(']');
            output
        }
        _ => {
            let mut output = format!("{{{}", whitespace(rng));
            for index in 0..rng.below(5) {
                if index > 0 {
                    output.push_str(&format!("{}{}", whitespace(rng), ","));
                }
                output.push_str(whitespace(rng));
                // Repetition deliberately creates duplicate object keys.
                let key = if rng.below(3) == 0 {
                    "\"key\"".to_owned()
                } else {
                    string(rng)
                };
                output.push_str(&key);
                output.push_str(whitespace(rng));
                output.push(':');
                output.push_str(whitespace(rng));
                output.push_str(&value(rng, depth - 1));
                output.push_str(whitespace(rng));
            }
            output.push('}');
            output
        }
    }
}

fn mutate(rng: &mut Rng, input: &str) -> String {
    let mut chars: Vec<char> = input.chars().collect();
    if chars.is_empty() {
        return "x".into();
    }
    let index = rng.below(chars.len());
    match rng.below(4) {
        0 => {
            chars.remove(index);
        }
        1 => {
            chars.insert(
                index,
                "{}[],:\"\\x01e+ -".chars().nth(rng.below(15)).unwrap(),
            );
        }
        2 => chars[index] = "{}[],:\"\\x01e+ -".chars().nth(rng.below(15)).unwrap(),
        _ => chars.truncate(index),
    }
    chars.into_iter().collect()
}

fn rust_parse(input: &[u8], length: bool, strict: bool) -> String {
    let result = if length {
        parse_bytes_with_opts(input, strict)
    } else {
        parse_with_opts(std::str::from_utf8(input).unwrap(), strict)
    };
    match result {
        Ok(parsed) => format!(
            "O {} {} {}",
            parsed.end,
            hex(parsed.value.print_unformatted().unwrap().as_bytes()),
            hex(parsed.value.print().unwrap().as_bytes())
        ),
        Err(error) if error.kind == cjson_rs::ErrorKind::InvalidUtf8 => "E invalid-utf8".to_owned(),
        Err(error) => format!("E {}", error.offset),
    }
}

fn compare(mode: &str, inputs: &[Vec<u8>], length: bool, strict: bool) {
    let expected = run_hex(mode, inputs);
    let mut failures = Vec::new();
    for (input, expected) in inputs.iter().zip(expected) {
        let actual = rust_parse(input, length, strict);
        // The safe String representation deliberately rejects byte strings
        // that are not UTF-8; tests/differential.rs pins this sole exception.
        if actual == "E invalid-utf8" && expected.starts_with("O ") {
            continue;
        }
        if actual != expected {
            failures.push(format!(
                "input={:?}\nC={expected}\nRust={actual}",
                String::from_utf8_lossy(input)
            ));
            if failures.len() == 5 {
                break;
            }
        }
    }
    assert!(
        failures.is_empty(),
        "mode={mode}:\n{}",
        failures.join("\n---\n")
    );
}

#[test]
fn property_generated_values_match_c_in_all_parse_modes() {
    let mut rng = Rng(0xc150_1719);
    let inputs: Vec<Vec<u8>> = (0..400).map(|_| value(&mut rng, 4).into_bytes()).collect();
    compare("parse", &inputs, false, false);
    compare("length", &inputs, true, false);
    compare("strict", &inputs, false, true);
}

#[test]
fn fuzz_style_character_mutations_match_c() {
    let mut rng = Rng(0x5eed_c150_0019);
    let inputs: Vec<Vec<u8>> = (0..1000)
        .map(|_| {
            let generated = value(&mut rng, 3);
            mutate(&mut rng, &generated).into_bytes()
        })
        .collect();
    compare("parse", &inputs, false, false);
    compare("length", &inputs, true, false);
    compare("strict", &inputs, false, true);
}

#[test]
fn property_minify_generated_and_mutated_inputs() {
    let mut rng = Rng(0x1111_f119);
    let inputs: Vec<Vec<u8>> = (0..400)
        .map(|_| {
            let mut generated = value(&mut rng, 3);
            if rng.below(2) == 0 {
                generated.push_str("// comment\n");
            }
            if rng.below(3) == 0 {
                generated = mutate(&mut rng, &generated);
            }
            generated.into_bytes()
        })
        .collect();
    let expected = run_hex("minify", &inputs);
    for (input, expected) in inputs.iter().zip(expected) {
        let actual = format!(
            "M {}",
            hex(minify(std::str::from_utf8(input).unwrap()).as_bytes())
        );
        assert_eq!(actual, expected, "input={}", String::from_utf8_lossy(input));
    }
}
