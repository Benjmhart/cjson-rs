#![forbid(unsafe_code)]
//! Behavioral port of upstream readme_examples.c.
use cjson_rs::{Json, compare_double, parse};

const EXPECTED: &str = "{\n\t\"name\":\t\"Awesome 4K\",\n\t\"resolutions\":\t[{\n\t\t\t\"width\":\t1280,\n\t\t\t\"height\":\t720\n\t\t}, {\n\t\t\t\"width\":\t1920,\n\t\t\t\"height\":\t1080\n\t\t}, {\n\t\t\t\"width\":\t3840,\n\t\t\t\"height\":\t2160\n\t\t}]\n}";

fn create_monitor() -> Json {
    let mut monitor = Json::object();
    monitor.add("name", Json::string("Awesome 4K"));
    let mut resolutions = Json::array();
    for (width, height) in [(1280, 720), (1920, 1080), (3840, 2160)] {
        let mut resolution = Json::object();
        resolution.add("width", Json::from(width));
        resolution.add("height", Json::from(height));
        resolutions.push(resolution);
    }
    monitor.add("resolutions", resolutions);
    monitor
}

fn supports_full_hd(monitor: &str) -> bool {
    let Ok(monitor) = parse(monitor) else {
        return false;
    };
    let Some(resolutions) = monitor
        .get_case_sensitive("resolutions")
        .and_then(Json::as_array)
    else {
        return false;
    };
    resolutions.iter().any(|resolution| {
        let width = resolution
            .get_case_sensitive("width")
            .and_then(Json::as_number);
        let height = resolution
            .get_case_sensitive("height")
            .and_then(Json::as_number);
        width.is_some_and(|value| compare_double(value, 1920.0))
            && height.is_some_and(|value| compare_double(value, 1080.0))
    })
}

#[test]
fn create_monitor_should_create_a_monitor() {
    assert_eq!(create_monitor().print().unwrap(), EXPECTED);
}

#[test]
fn create_monitor_with_helpers_should_create_same_monitor() {
    // Rust's add/push helpers are the native equivalent of both upstream
    // constructor-heavy and Add*ToObject implementations.
    let first = create_monitor();
    let second = Json::from(vec![
        ("name".to_owned(), Json::string("Awesome 4K")),
        (
            "resolutions".to_owned(),
            Json::from(vec![
                Json::from(vec![
                    ("width".to_owned(), Json::from(1280)),
                    ("height".to_owned(), Json::from(720)),
                ]),
                Json::from(vec![
                    ("width".to_owned(), Json::from(1920)),
                    ("height".to_owned(), Json::from(1080)),
                ]),
                Json::from(vec![
                    ("width".to_owned(), Json::from(3840)),
                    ("height".to_owned(), Json::from(2160)),
                ]),
            ]),
        ),
    ]);
    assert_eq!(first.print().unwrap(), second.print().unwrap());
}

#[test]
fn supports_full_hd_should_check_for_full_hd_support() {
    assert!(supports_full_hd(EXPECTED));
    let smaller = EXPECTED.replace("1920", "640").replace("1080", "480");
    assert!(!supports_full_hd(&smaller));
    assert!(!supports_full_hd("not json"));
}
