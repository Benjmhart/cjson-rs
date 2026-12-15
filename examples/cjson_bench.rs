#![forbid(unsafe_code)]
use cjson_rs::{Json, parse_bytes};
use std::hint::black_box;
use std::time::Instant;

fn run_samples(operation: &str, input: &[u8], iterations: usize, samples: usize, mode: i8) {
    for _ in 0..samples {
        let start = Instant::now();
        let mut checksum = 0usize;
        if mode < 0 {
            for _ in 0..iterations {
                let value = parse_bytes(input).unwrap();
                checksum += match &value {
                    Json::Invalid => 0,
                    Json::False => 1,
                    Json::True => 2,
                    Json::Null => 4,
                    Json::Number(_) => 8,
                    Json::String(_) => 16,
                    Json::Array(_) => 32,
                    Json::Object(_) => 64,
                    Json::Raw(_) => 128,
                };
                black_box(&value);
            }
        } else {
            let value = parse_bytes(input).unwrap();
            for _ in 0..iterations {
                let printed = if mode == 0 {
                    value.print_unformatted().unwrap()
                } else {
                    value.print().unwrap()
                };
                checksum += printed.len();
                black_box(&printed);
            }
        }
        println!(
            "rust,{operation},{:.9},{iterations},{checksum}",
            start.elapsed().as_secs_f64()
        );
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    if arguments.len() != 4 {
        eprintln!("usage: {} WORKLOAD ITERATIONS SAMPLES", arguments[0]);
        std::process::exit(2);
    }
    let input = std::fs::read(&arguments[1]).unwrap();
    let iterations: usize = arguments[2].parse().unwrap();
    let samples: usize = arguments[3].parse().unwrap();
    assert!(iterations > 0 && samples > 0);
    // Type-check the benchmark's print mode without duplicating parsing logic.
    let _: Json = parse_bytes(&input).unwrap();
    run_samples("parse", &input, iterations, samples, -1);
    run_samples("compact", &input, iterations, samples, 0);
    run_samples("formatted", &input, iterations, samples, 1);
}
