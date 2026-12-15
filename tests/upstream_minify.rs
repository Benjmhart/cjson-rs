#![forbid(unsafe_code)]
//! Behavioral port of upstream minify_tests.c.
use cjson_rs::{minify, minify_in_place};

#[test]
fn cjson_minify_should_not_overflow_buffer() {
    assert_eq!(minify("/* bla"), "");
    assert_eq!(minify("\"\\"), "\"\\");
}

#[test]
fn cjson_minify_should_remove_comments_and_spaces() {
    assert_eq!(
        minify("{// this is {} \"some kind\" of [] comment /*, don't you see\n}"),
        "{}"
    );
    assert_eq!(minify("{ \"key\":\ttrue\r\n    }"), "{\"key\":true}");
    assert_eq!(
        minify("{/* this is\n a /* multi\n //line \n {comment \"\\\" */}"),
        "{}"
    );
}

#[test]
fn cjson_minify_should_not_modify_strings() {
    let input = "\"this is a string \\\" \\t bla\"";
    let mut owned = input.to_owned();
    minify_in_place(&mut owned);
    assert_eq!(owned, input);
}

#[test]
fn cjson_minify_should_minify_json() {
    let input = "{\n    \"glossary\": { // comment\n        \"title\": \"example glossary\",\n  /* multi\n line */\n\t\t\"GlossDiv\": {\n            \"title\": \"S\",\n\t\t\t\"GlossList\": {\n                \"GlossEntry\": {\n                    \"ID\": \"SGML\",\n\t\t\t\t\t\"SortAs\": \"SGML\",\n\t\t\t\t\t\"Acronym\": \"SGML\",\n\t\t\t\t\t\"Abbrev\": \"ISO 8879:1986\",\n\t\t\t\t\t\"GlossDef\": {\n\t\t\t\t\t\t\"GlossSeeAlso\": [\"GML\", \"XML\"]\n                    },\n\t\t\t\t\t\"GlossSee\": \"markup\"\n                }\n            }\n        }\n    }\n}";
    let expected = "{\"glossary\":{\"title\":\"example glossary\",\"GlossDiv\":{\"title\":\"S\",\"GlossList\":{\"GlossEntry\":{\"ID\":\"SGML\",\"SortAs\":\"SGML\",\"Acronym\":\"SGML\",\"Abbrev\":\"ISO 8879:1986\",\"GlossDef\":{\"GlossSeeAlso\":[\"GML\",\"XML\"]},\"GlossSee\":\"markup\"}}}}}";
    assert_eq!(minify(input), expected);
}

#[test]
fn cjson_minify_should_not_loop_infinitely_and_keeps_slash_quirk() {
    assert_eq!(minify("8 / 5\n"), "85");
    assert_eq!(minify("8/5"), "85");
    assert_eq!(minify("true\0false"), "true");
}
