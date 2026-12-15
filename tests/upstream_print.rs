#![forbid(unsafe_code)]
//! Behavioral ports of upstream print_*.c.

use cjson_rs::{Json, parse};

fn compact_number(expected: &str, input: f64) {
    assert_eq!(Json::Number(input).print_unformatted().unwrap(), expected);
}

#[test]
fn print_number_should_match_upstream_cases() {
    for (expected, input) in [
        ("0", 0.0),
        ("0", -0.0),
        ("-1", -1.0),
        ("-32768", -32768.0),
        ("-2147483648", -2147483648.0),
        ("1", 1.0),
        ("32767", 32767.0),
        ("2147483647", 2147483647.0),
        ("0.123", 0.123),
        ("1e-09", 10e-10),
        ("1000000000000", 10e11),
        ("1.23e+129", 123e127),
        ("1.23e-126", 123e-128),
        ("3.1415926535897931", std::f64::consts::PI),
        ("-0.0123", -0.0123),
        ("-1e-09", -10e-10),
        ("-1e+21", -10e20),
        ("-1.23e+129", -123e127),
        ("-1.23e-126", -123e-128),
        ("null", f64::NAN),
        ("null", f64::INFINITY),
        ("null", f64::NEG_INFINITY),
    ] {
        compact_number(expected, input);
    }
}

#[test]
fn print_string_should_print_empty_ascii_and_utf8() {
    assert_eq!(Json::string("").print_unformatted().unwrap(), "\"\"");
    let ascii: String = (1..0x7f).map(char::from).collect();
    assert_eq!(
        Json::string(ascii).print_unformatted().unwrap(),
        "\"\\u0001\\u0002\\u0003\\u0004\\u0005\\u0006\\u0007\\b\\t\\n\\u000b\\f\\r\\u000e\\u000f\\u0010\\u0011\\u0012\\u0013\\u0014\\u0015\\u0016\\u0017\\u0018\\u0019\\u001a\\u001b\\u001c\\u001d\\u001e\\u001f !\\\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\""
    );
    assert_eq!(
        Json::string("ü猫慕").print_unformatted().unwrap(),
        "\"ü猫慕\""
    );
}

#[test]
fn print_string_should_honor_c_nul_termination() {
    assert_eq!(
        Json::string("before\0after").print_unformatted().unwrap(),
        "\"before\""
    );
    assert_eq!(Json::raw("[1]\0[2]").print_unformatted().unwrap(), "[1]");
}

#[test]
fn print_array_should_match_upstream_cases() {
    for (formatted, compact) in [
        ("[]", "[]"),
        ("[1]", "[1]"),
        ("[\"hello!\"]", "[\"hello!\"]"),
        ("[[]]", "[[]]"),
        ("[null]", "[null]"),
        ("[1, 2, 3]", "[1,2,3]"),
        (
            "[1, null, true, false, [], \"hello\", {\n\t}]",
            "[1,null,true,false,[],\"hello\",{}]",
        ),
    ] {
        let value = parse(compact).unwrap();
        assert_eq!(value.print_unformatted().unwrap(), compact);
        assert_eq!(value.print().unwrap(), formatted);
    }
}

#[test]
fn print_object_should_match_upstream_cases() {
    for (formatted, compact) in [
        ("{\n}", "{}"),
        ("{\n\t\"one\":\t1\n}", "{\"one\":1}"),
        ("{\n\t\"hello\":\t\"world!\"\n}", "{\"hello\":\"world!\"}"),
        ("{\n\t\"array\":\t[]\n}", "{\"array\":[]}"),
        ("{\n\t\"null\":\tnull\n}", "{\"null\":null}"),
        (
            "{\n\t\"one\":\t1,\n\t\"two\":\t2,\n\t\"three\":\t3\n}",
            "{\"one\":1,\"two\":2,\"three\":3}",
        ),
        (
            "{\n\t\"one\":\t1,\n\t\"NULL\":\tnull,\n\t\"TRUE\":\ttrue,\n\t\"FALSE\":\tfalse,\n\t\"array\":\t[],\n\t\"world\":\t\"hello\",\n\t\"object\":\t{\n\t}\n}",
            "{\"one\":1,\"NULL\":null,\"TRUE\":true,\"FALSE\":false,\"array\":[],\"world\":\"hello\",\"object\":{}}",
        ),
    ] {
        let value = parse(compact).unwrap();
        assert_eq!(value.print_unformatted().unwrap(), compact);
        assert_eq!(value.print().unwrap(), formatted);
    }
}

#[test]
fn print_value_should_print_all_supported_types() {
    for input in [
        "null",
        "true",
        "false",
        "1.5",
        "\"\"",
        "\"hello\"",
        "[]",
        "{}",
    ] {
        assert_eq!(parse(input).unwrap().print_unformatted().unwrap(), input);
    }
    assert!(Json::Invalid.print_unformatted().is_err());
}

#[test]
fn print_raw_is_verbatim_and_nonfinite_is_null() {
    let mut object = Json::object();
    assert!(object.add("raw", Json::raw("[true, false]")));
    assert!(object.add("nan", Json::Number(f64::NAN)));
    assert_eq!(
        object.print_unformatted().unwrap(),
        "{\"raw\":[true, false],\"nan\":null}"
    );
}
