#![forbid(unsafe_code)]
//! Compare the safe port with the actual v1.7.19 C implementation.

mod common;
use cjson_rs::{Json, minify, parse_bytes_with_opts, parse_with_opts};
use common::{hex, run_hex, run_lines};

fn rust_parse(input: &[u8], length_mode: bool, strict: bool) -> String {
    let result = if length_mode {
        parse_bytes_with_opts(input, strict)
    } else {
        match std::str::from_utf8(input) {
            Ok(text) => parse_with_opts(text, strict),
            Err(_) => return "E invalid-utf8".to_owned(),
        }
    };
    match result {
        Ok(parsed) => format!(
            "O {} {} {}",
            parsed.end,
            hex(parsed.value.print_unformatted().unwrap().as_bytes()),
            hex(parsed.value.print().unwrap().as_bytes()),
        ),
        Err(error) => format!("E {}", error.offset),
    }
}

fn assert_same(mode: &str, inputs: &[Vec<u8>], length_mode: bool, strict: bool) {
    let expected = run_hex(mode, inputs);
    for (input, expected) in inputs.iter().zip(expected) {
        let actual = rust_parse(input, length_mode, strict);
        assert_eq!(
            actual,
            expected,
            "mode={mode} input={}",
            String::from_utf8_lossy(input)
        );
    }
}

#[test]
fn differential_curated_parse_print_and_errors() {
    let cases: &[&[u8]] = &[
        b"",
        b" ",
        b"null",
        b"null trailing",
        b"true",
        b"false",
        b"TRUE",
        b"0",
        b"-0",
        b"01",
        b"1.",
        b".5",
        b"-.5",
        b"1e",
        b"1e+",
        b"1e-2",
        b"1-2",
        b"+1",
        b"9999999999999999999999999999999999999999999999912345678901234567E10",
        b"\"\"",
        b"\"hello\"",
        b"\"\\u20AC\\u732b\"",
        b"\"\\uD83D\\udc31\"",
        b"\"\\uD800\"",
        b"\"\\uDC00\"",
        b"\"\\uNOPE\"",
        b"\"\\x\"",
        b"\"unterminated",
        b"\"line\nfeed\"",
        b"[]",
        b"[1,2,3]",
        b"[1,]",
        b"[[],{},null]",
        b"[",
        b"{}",
        b"{\"one\":1,\"one\":2}",
        b"{\"x\":true,}",
        b"{\"x\" 1}",
        b"{",
        b"\xef\xbb\xbf{}",
        b"\xef\xbb\xbf0",
        b" \t\r\n [ true ] garbage",
        b"true\0false",
        b"{} \0garbage",
    ];
    let inputs: Vec<Vec<u8>> = cases.iter().map(|case| case.to_vec()).collect();
    assert_same("parse", &inputs, false, false);
    assert_same("length", &inputs, true, false);
    assert_same("strict", &inputs, false, true);
}

#[test]
fn differential_upstream_example_files() {
    let inputs: Vec<Vec<u8>> = (1..=11)
        .map(|number| std::fs::read(format!("upstream/tests/inputs/test{number}")).unwrap())
        .collect();
    assert_same("parse", &inputs, false, false);
}

#[test]
fn differential_number_formatting_over_bit_patterns() {
    let mut state = 0x7a91_02bc_551e_e39du64;
    let mut inputs = Vec::new();
    let special = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.123,
        std::f64::consts::PI,
        1e-9,
        1e20,
        1e21,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        i32::MIN as f64,
        i32::MAX as f64,
        2147483648.0,
    ];
    inputs.extend(
        special
            .iter()
            .map(|number| format!("{:016x}", number.to_bits())),
    );
    for _ in 0..4096 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        inputs.push(format!("{state:016x}"));
    }
    let expected = run_lines("number", &inputs);
    for (input, expected) in inputs.iter().zip(expected) {
        let bits = u64::from_str_radix(input, 16).unwrap();
        let actual = format!(
            "O {}",
            hex(Json::Number(f64::from_bits(bits))
                .print_unformatted()
                .unwrap()
                .as_bytes())
        );
        assert_eq!(actual, expected, "number bits={input}");
    }
}

#[test]
fn differential_minify() {
    let cases: &[&[u8]] = &[
        b"",
        b"{ \"key\":\ttrue\r\n }",
        b"// comment\n{}",
        b"/* multi\nline */[]",
        b"/* unclosed",
        b"\"this is \\\" a string\"",
        b"\"\\",
        b"8 / 5\n",
        b"true\0 false",
        "\"ü猫 // 慕\"".as_bytes(),
    ];
    let inputs: Vec<Vec<u8>> = cases.iter().map(|case| case.to_vec()).collect();
    let expected = run_hex("minify", &inputs);
    for (input, expected) in inputs.iter().zip(expected) {
        let text = std::str::from_utf8(input).unwrap();
        let actual = format!("M {}", hex(minify(text).as_bytes()));
        assert_eq!(actual, expected, "minify input={input:?}");
    }
}

#[test]
fn documented_non_utf8_difference_is_explicit() {
    let input = b"\"\xff\"".to_vec();
    let expected = run_hex("parse", std::slice::from_ref(&input));
    assert!(expected[0].starts_with("O "), "C accepts arbitrary bytes");
    assert_eq!(rust_parse(&input, false, false), "E invalid-utf8");
}
