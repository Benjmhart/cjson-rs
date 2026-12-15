#![forbid(unsafe_code)]
//! Safe-Rust counterparts of cjson_add.c, misc_tests.c and compare_tests.c.
use cjson_rs::{Json, JsonType, parse};

fn compare(a: &str, b: &str, case_sensitive: bool) -> bool {
    parse(a)
        .unwrap()
        .cjson_eq(&parse(b).unwrap(), case_sensitive)
}

#[test]
fn cjson_add_helpers_should_add_every_type() {
    let mut root = Json::object();
    assert!(root.add("null", Json::Null));
    assert!(root.add("true", Json::True));
    assert!(root.add("false", Json::False));
    assert!(root.add("bool", Json::bool(true)));
    assert!(root.add("number", Json::Number(42.0)));
    assert!(root.add("string", Json::string("Hello World!")));
    assert!(root.add("raw", Json::raw("{}")));
    assert!(root.add("object", Json::object()));
    assert!(root.add("array", Json::array()));
    assert_eq!(root.len(), 9);
    assert_eq!(root.get("number").unwrap().value_int(), Some(42));
    assert_eq!(root.get("string").unwrap().as_str(), Some("Hello World!"));
    assert!(!Json::Null.add("cannot", Json::Null));
}

#[test]
fn cjson_array_iteration_should_preserve_order() {
    let array = Json::from(
        (0..10)
            .map(|value| Json::Number(value as f64))
            .collect::<Vec<_>>(),
    );
    let values: Vec<_> = array
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_number().unwrap())
        .collect();
    assert_eq!(values, [0., 1., 2., 3., 4., 5., 6., 7., 8., 9.]);
}

#[test]
fn cjson_get_object_item_should_match_case_rules() {
    let object = parse("{\"one\":1,\"Two\":2,\"tHree\":3}").unwrap();
    assert_eq!(object.get("ONE").unwrap().as_number(), Some(1.));
    assert_eq!(object.get("tWo").unwrap().as_number(), Some(2.));
    assert_eq!(object.get("three").unwrap().as_number(), Some(3.));
    assert!(object.get_case_sensitive("One").is_none());
    assert_eq!(
        object.get_case_sensitive("Two").unwrap().as_number(),
        Some(2.)
    );
    assert!(object.contains_key("oNe"));
    assert!(Json::from(vec![Json::Number(1.)]).get("0").is_none());
}

#[test]
fn typecheck_functions_should_check_type() {
    let cases = [
        (Json::Invalid, JsonType::Invalid),
        (Json::False, JsonType::False),
        (Json::True, JsonType::True),
        (Json::Null, JsonType::Null),
        (Json::Number(1.), JsonType::Number),
        (Json::string("x"), JsonType::String),
        (Json::array(), JsonType::Array),
        (Json::object(), JsonType::Object),
        (Json::raw("x"), JsonType::Raw),
    ];
    for (value, expected) in cases {
        assert_eq!(value.json_type(), expected);
    }
    assert!(Json::True.is_bool());
    assert!(Json::False.is_bool());
    assert!(!Json::Null.is_bool());
}

#[test]
fn cjson_set_values_should_preserve_other_types() {
    let mut number = Json::Number(0.);
    for (new, integer) in [
        (1.5, 1),
        (-1.5, -1),
        (1. + i32::MAX as f64, i32::MAX),
        (-1. + i32::MIN as f64, i32::MIN),
    ] {
        assert_eq!(number.set_number(new), Some(new));
        assert_eq!(number.value_int(), Some(integer));
    }
    assert_eq!(Json::Number(f64::NAN).value_int(), Some(0));
    assert_eq!(Json::Number(f64::INFINITY).value_int(), Some(i32::MAX));
    assert_eq!(Json::Number(f64::NEG_INFINITY).value_int(), Some(i32::MIN));
    let mut string = Json::string("old");
    assert!(string.set_string("a longer replacement"));
    assert_eq!(string.as_str(), Some("a longer replacement"));
    assert!(!Json::Number(1.).set_string("no"));
    let mut boolean = Json::False;
    assert!(boolean.set_bool(true));
    assert!(boolean.is_true());
    assert!(boolean.set_bool(false));
    assert!(boolean.is_false());
    assert!(!Json::object().set_bool(true));
}

#[test]
fn cjson_insert_detach_delete_replace_should_match_list_semantics() {
    let mut array = Json::from(vec![Json::from(0), Json::from(2)]);
    assert!(array.insert(1, Json::from(1)));
    assert!(array.insert(3, Json::from(3)));
    assert!(array.insert(99, Json::from(4)));
    assert_eq!(array.print_unformatted().unwrap(), "[0,1,2,3,4]");
    assert_eq!(array.detach(1).unwrap().as_number(), Some(1.));
    assert_eq!(array.detach(0).unwrap().as_number(), Some(0.));
    assert_eq!(array.detach(2).unwrap().as_number(), Some(4.));
    assert_eq!(array.print_unformatted().unwrap(), "[2,3]");
    assert!(array.delete(0));
    assert!(!array.delete(9));
    array = Json::from(vec![Json::Null, Json::Null, Json::Null]);
    for (index, value) in [(0, 1), (1, 2), (2, 3)] {
        assert_eq!(array.replace(index, Json::from(value)).unwrap(), Json::Null);
    }
    assert_eq!(array.print_unformatted().unwrap(), "[1,2,3]");
}

#[test]
fn cjson_object_detach_and_replace_should_use_requested_key() {
    let mut object = parse("{\"one\":1,\"Two\":2,\"three\":3}").unwrap();
    assert_eq!(object.detach_key("tWo").unwrap().as_number(), Some(2.));
    assert_eq!(
        object.print_unformatted().unwrap(),
        "{\"one\":1,\"three\":3}"
    );
    assert!(object.delete_key_case_sensitive("one"));
    object.add("child", Json::from(1));
    assert_eq!(
        object
            .replace_key("child", Json::from(2))
            .unwrap()
            .as_number(),
        Some(1.)
    );
    assert_eq!(
        object.get_case_sensitive("child").unwrap().as_number(),
        Some(2.)
    );
    object.replace_key("CHILD", Json::from(3));
    assert!(object.get_case_sensitive("child").is_none());
    assert_eq!(
        object.get_case_sensitive("CHILD").unwrap().as_number(),
        Some(3.)
    );
}

#[test]
fn cjson_duplicate_should_support_shallow_and_recursive_copies() {
    let original = parse("{\"a\":[1,2]}").unwrap();
    assert_eq!(original.duplicate(false), Some(Json::object()));
    assert_eq!(original.duplicate(true), Some(original.clone()));
    assert_eq!(
        Json::from(vec![Json::from(1)]).duplicate(false),
        Some(Json::array())
    );
}

#[test]
fn cjson_duplicate_should_enforce_the_circular_depth_limit() {
    // Use a larger stack because both the original and partial duplicate are
    // recursive owned trees; the test itself remains deterministic and safe.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let mut deep = Json::Null;
            for _ in 0..=cjson_rs::CJSON_CIRCULAR_LIMIT {
                deep = Json::from(vec![deep]);
            }
            assert_eq!(deep.duplicate(true), None);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn cjson_delete_item_from_array_regression() {
    let mut root = parse("{\"rd\":[{\"a\":\"123\"}]}").unwrap();
    root.get_case_sensitive_mut("rd")
        .unwrap()
        .get_index_mut(0)
        .unwrap()
        .add("b", Json::string("456"));
    assert_eq!(
        root.print_unformatted().unwrap(),
        "{\"rd\":[{\"a\":\"123\",\"b\":\"456\"}]}"
    );
    root.get_case_sensitive_mut("rd")
        .unwrap()
        .get_index_mut(0)
        .unwrap()
        .delete_key("a");
    assert_eq!(
        root.print_unformatted().unwrap(),
        "{\"rd\":[{\"b\":\"456\"}]}"
    );
}

#[test]
fn cjson_compare_should_match_numbers_strings_and_scalars() {
    for (a, b, expected) in [
        ("1", "1", true),
        ("0.0001", "0.0001", true),
        ("1E100", "10E99", true),
        ("0.5E-100", "0.5E-101", false),
        ("1", "2", false),
        ("true", "true", true),
        ("false", "false", true),
        ("true", "false", false),
        ("null", "null", true),
        ("null", "true", false),
        ("\"abcdefg\"", "\"abcdefg\"", true),
        ("\"ABCDEFG\"", "\"abcdefg\"", false),
    ] {
        assert_eq!(compare(a, b, false), expected, "{a} vs {b}");
    }
    assert!(!Json::Invalid.cjson_eq(&Json::Invalid, false));
    let nan = Json::Number(f64::NAN);
    assert!(nan.cjson_eq(&nan, true));
    assert!(!nan.cjson_eq(&Json::Number(f64::NAN), true));
    assert!(Json::raw("[true, false]").cjson_eq(&Json::raw("[true, false]"), true));
}

#[test]
fn cjson_compare_should_match_arrays_and_objects() {
    for (a, b, sensitive, expected) in [
        ("[]", "[]", true, true),
        (
            "[false,true,null,42,\"string\",[],{}]",
            "[false, true, null, 42, \"string\", [], {}]",
            true,
            true,
        ),
        ("[[[1], 2]]", "[[[1], 2]]", false, true),
        (
            "[true,null,42,\"string\",[],{}]",
            "[false, true, null, 42, \"string\", [], {}]",
            true,
            false,
        ),
        ("[1,2,3]", "[1,2]", true, false),
        (
            "{\"false\":false,\"true\":true}",
            "{\"true\":true,\"false\":false}",
            true,
            true,
        ),
        ("{\"False\":false}", "{\"false\":false}", true, false),
        ("{\"False\":false}", "{\"false\":false}", false, true),
        (
            "{\"one\":1,\"two\":2}",
            "{\"one\":1,\"two\":2,\"three\":3}",
            true,
            false,
        ),
    ] {
        assert_eq!(compare(a, b, sensitive), expected, "{a} vs {b}");
    }
}

#[test]
fn embedded_nul_uses_c_string_comparison_semantics() {
    assert!(Json::string("a\0x").cjson_eq(&Json::string("a\0y"), true));
    let object = Json::from(vec![("key\0one".to_owned(), Json::from(1))]);
    assert_eq!(object.get("key\0two").unwrap().as_number(), Some(1.));
}
