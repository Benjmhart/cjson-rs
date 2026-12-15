#![forbid(unsafe_code)]
//! Behavioral ports of upstream parse_*.c, parse_with_opts.c and parse_examples.c.

use cjson_rs::{
    CJSON_NESTING_LIMIT, ErrorKind, Json, JsonType, parse, parse_bytes, parse_bytes_with_opts,
    parse_with_opts,
};

#[test]
fn parse_value_should_parse_all_types() {
    assert_eq!(parse("null").unwrap().json_type(), JsonType::Null);
    assert_eq!(parse("true").unwrap().json_type(), JsonType::True);
    assert_eq!(parse("false").unwrap().json_type(), JsonType::False);
    assert_eq!(parse("1.5").unwrap().json_type(), JsonType::Number);
    assert_eq!(parse("\"\"").unwrap().json_type(), JsonType::String);
    assert_eq!(parse("\"hello\"").unwrap().as_str(), Some("hello"));
    assert_eq!(parse("[]").unwrap().json_type(), JsonType::Array);
    assert_eq!(parse("{}").unwrap().json_type(), JsonType::Object);
}

#[test]
fn parse_number_should_match_upstream_cases() {
    for (input, expected, integer) in [
        ("0", 0.0, 0),
        ("0.0", 0.0, 0),
        ("-0", -0.0, 0),
        ("-1", -1.0, -1),
        ("-32768", -32768.0, -32768),
        ("-2147483648", -2147483648.0, i32::MIN),
        ("1", 1.0, 1),
        ("32767", 32767.0, 32767),
        ("2147483647", 2147483647.0, i32::MAX),
        ("0.001", 0.001, 0),
        ("10e-10", 10e-10, 0),
        ("10E-10", 10e-10, 0),
        ("10e10", 10e10, i32::MAX),
        ("123e+127", 123e127, i32::MAX),
        ("123e-128", 123e-128, 0),
        ("-0.001", -0.001, 0),
        ("-10e-10", -10e-10, 0),
        ("-10E-10", -10e-10, 0),
        ("-10e20", -10e20, i32::MIN),
        ("-123e+127", -123e127, i32::MIN),
        ("-123e-128", -123e-128, 0),
    ] {
        let parsed = parse(input).unwrap();
        assert_eq!(parsed.as_number(), Some(expected), "{input}");
        assert_eq!(parsed.value_int(), Some(integer), "{input}");
    }
    for input in [
        "9999999999999999999999999999999999999999999999912345678901234567",
        "9999999999999999999999999999999999999999999999912345678901234567E10",
        "999999999999999999999999999999999999999999999991234567890.1234567",
    ] {
        assert!(parse(input).unwrap().is_number());
    }
}

#[test]
fn parse_number_retains_strtod_prefix_behavior() {
    assert_eq!(
        parse_with_opts("01", true).unwrap().value.as_number(),
        Some(1.0)
    );
    assert_eq!(
        parse_with_opts("1.e2", true).unwrap().value.as_number(),
        Some(100.0)
    );
    assert_eq!(parse_with_opts("1e+rest", false).unwrap().end, 1);
    assert_eq!(parse("1-2").unwrap().as_number(), Some(1.0));
    assert!(parse("-").is_err());
}

#[test]
fn parse_string_should_parse_strings_and_utf16() {
    assert_eq!(parse("\"\"").unwrap().as_str(), Some(""));
    assert_eq!(
        parse("\"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u20AC\\u732b\"")
            .unwrap()
            .as_str(),
        Some("\"\\/\u{8}\u{c}\n\r\t€猫")
    );
    assert_eq!(
        parse("\"\u{8}\u{c}\n\r\t\"").unwrap().as_str(),
        Some("\u{8}\u{c}\n\r\t")
    );
    assert_eq!(parse("\"\\uD83D\\udc31\"").unwrap().as_str(), Some("🐱"));
    assert_eq!(parse("\"\\u0000after\"").unwrap().as_str(), Some("\0after"));
}

#[test]
fn parse_string_rejects_bad_escapes_and_surrogates() {
    for input in [
        "\"\\e23\"",
        "\"000000000000000000\\",
        "\"\\uD800\"",
        "\"\\uDC00\"",
        "\"\\uD800\\u0041\"",
    ] {
        assert!(parse(input).is_err(), "{input:?}");
    }
    // parse_hex4 returns zero for non-hex input; this oddity is observable.
    assert_eq!(parse("\"\\uNOPE\"").unwrap().as_str(), Some("\0"));
}

#[test]
fn parse_array_should_match_upstream_cases() {
    assert_eq!(parse("[]").unwrap().len(), 0);
    assert_eq!(parse("[\n\t]").unwrap().len(), 0);
    for (input, len) in [
        ("[1]", 1),
        ("[\"hello!\"]", 1),
        ("[[]]", 1),
        ("[null]", 1),
        ("[1\t,\n2, 3]", 3),
        ("[1, null, true, false, [], \"hello\", {}]", 7),
    ] {
        assert_eq!(parse(input).unwrap().len(), len, "{input}");
    }
    for input in [
        "",
        "[",
        "]",
        "{\"hello\":[]}",
        "42",
        "3.14",
        "\"[]hello world!\n\"",
    ] {
        assert!(parse(input).is_err() || !parse(input).unwrap().is_array());
    }
}

#[test]
fn parse_object_should_preserve_names_order_and_duplicates() {
    assert_eq!(parse("{}").unwrap().len(), 0);
    assert_eq!(parse("{\n\t}").unwrap().len(), 0);
    let object = parse("{\"one\":1\t,\t\"two\"\n:2, \"three\":3}").unwrap();
    let keys: Vec<_> = object
        .as_object()
        .unwrap()
        .iter()
        .map(|entry| entry.0.as_str())
        .collect();
    assert_eq!(keys, ["one", "two", "three"]);
    let duplicates = parse("{\"x\":1,\"x\":2}").unwrap();
    assert_eq!(duplicates.len(), 2);
    assert_eq!(duplicates.get("x").unwrap().as_number(), Some(1.0));
}

#[test]
fn parse_with_opts_should_handle_empty_and_incomplete_json() {
    assert_eq!(parse("").unwrap_err().offset, 0);
    assert_eq!(parse("{ \"name\": ").unwrap_err().offset, 10);
    assert_eq!(parse_bytes(b"").unwrap_err().kind, ErrorKind::EmptyInput);
}

#[test]
fn parse_with_opts_should_require_null_if_requested() {
    assert!(parse_with_opts("{}", true).is_ok());
    assert!(parse_with_opts("{} \n", true).is_ok());
    assert_eq!(parse_with_opts("{}x", true).unwrap_err().offset, 2);
    assert!(parse_with_opts("{} trailing", false).is_ok());
}

#[test]
fn parse_with_opts_should_return_parse_end_and_skip_bom() {
    let parsed = parse_with_opts("[] empty array XD", false).unwrap();
    assert_eq!(parsed.end, 2);
    assert!(
        parse_with_opts("\u{feff}{}", true)
            .unwrap()
            .value
            .cjson_eq(&Json::object(), true)
    );
    assert!(parse_bytes(b"\xef\xbb\xbf{}").is_ok());
}

#[test]
fn parse_with_length_should_not_read_past_buffer() {
    assert!(parse_bytes(br#"{"without":"nul"}"#).is_ok());
    assert!(parse_bytes(br#"{"truncated":"#).is_err());
    assert!(parse_bytes(b"{\"a\":").is_err());
    assert!(parse_bytes_with_opts(b"{} \0", true).is_ok());
    assert!(parse_bytes_with_opts(b"{} \0garbage", true).is_err());
}

#[test]
fn cjson_should_not_parse_too_deeply_nested_jsons() {
    assert!(parse(&"[".repeat(CJSON_NESTING_LIMIT)).is_err());
    let over_limit = "[".repeat(CJSON_NESTING_LIMIT + 1);
    assert_eq!(
        parse(&over_limit).unwrap_err().kind,
        ErrorKind::NestingLimit
    );
    let accepted = format!(
        "{}0{}",
        "[".repeat(CJSON_NESTING_LIMIT - 1),
        "]".repeat(CJSON_NESTING_LIMIT - 1)
    );
    assert!(parse(&accepted).is_ok());
}

#[test]
fn cjson_parse_big_numbers_should_not_report_error() {
    assert!(parse("{\"a\": true, \"b\": [ null,9999999999999999999999999999999999999999999999912345678901234567]}").is_ok());
    assert!(parse("{\"a\": true, \"b\": [ null,999999999999999999999999999999999999999999999991234567890.1234567E3]}").is_ok());
    assert!(parse("{\"a\": true, \"b\": [ null,99999999999999999999999999999999999999999999999.1234567890.1234567]}").is_err());
    assert!(parse("{\"a\": true, \"b\": [ null,99999999999999999999999999999999999999999999999E1234567890e1234567]}").is_err());
}

#[test]
fn parse_examples_should_match_golden_files() {
    for number in [1, 2, 3, 4, 5, 7, 8, 9, 10, 11] {
        let input = std::fs::read_to_string(format!("upstream/tests/inputs/test{number}")).unwrap();
        let expected =
            std::fs::read_to_string(format!("upstream/tests/inputs/test{number}.expected"))
                .unwrap();
        let actual = parse(&input)
            .unwrap_or_else(|error| panic!("test{number}: {error}"))
            .print()
            .unwrap();
        assert_eq!(actual, expected, "test{number}");
    }
    let invalid = std::fs::read_to_string("upstream/tests/inputs/test6").unwrap();
    assert_eq!(parse(&invalid).unwrap_err().offset, 0);
}

#[test]
fn non_utf8_string_data_is_reported_explicitly() {
    let error = parse_bytes(b"\"\xff\"").unwrap_err();
    assert_eq!(error.kind, ErrorKind::InvalidUtf8);
}
