# cjson-rs

A safe, dependency-free Rust port of [cJSON](https://github.com/DaveGamble/cJSON), pinned to upstream **v1.7.19**. The upstream MIT license is retained in `LICENSE` and `upstream/LICENSE`.

## Rust API

```rust
use cjson_rs::{Json, parse, parse_with_opts};

let mut document = parse(r#"{"name":"Awesome 4K","sizes":[1280,1920]}"#)?;
assert_eq!(document.get("NAME").and_then(Json::as_str), Some("Awesome 4K"));

document.add("ready", Json::from(true));
assert_eq!(document.print_unformatted()?.as_str(),
    r#"{"name":"Awesome 4K","sizes":[1280,1920],"ready":true}"#);

// Like cJSON_Parse, `parse` permits trailing input. Opt into cJSON's
// require_null_terminated behavior when trailing garbage must be rejected.
assert!(parse("true trailing").is_ok());
assert!(parse_with_opts("true trailing", true).is_err());

# Ok::<(), Box<dyn std::error::Error>>(())
```

`Json::Object(Vec<(String, Json)>)` deliberately preserves member order and duplicate keys. Arrays and objects have safe mutation helpers (`push`, `add`, `insert`, `detach`, `replace`, and key-based variants). `Json::duplicate` implements cJSON's shallow/deep duplication rules, and `Json::cjson_eq` implements its tolerance-based comparison rather than Rust's exact `f64` equality.

The parser accepts cJSON's extensions, including leading zeroes, `strtod`-style numeric prefixes, a UTF-8 BOM, and unescaped control characters in strings. `parse_bytes` provides explicit-length behavior without an implicit terminator. Printing non-finite numbers produces `null`; formatted objects use cJSON's tabs and newlines.

## Build and test

```sh
cargo test -j 2                 # unit, upstream, differential, and property tests
cargo clippy -j 2 --all-targets -- -D warnings
make test                       # explicitly builds the C oracle first
make benchmark                  # optimized C and Rust, same workload
```

The tests invoke the system C compiler through `make`; the library itself has no build script, C linkage, or dependencies. Differential tests communicate with the C reference over hex-framed subprocess I/O, so no unsafe FFI is needed. Seeds and workloads are deterministic.

## Safety and C interoperability

Every Rust target uses `#![forbid(unsafe_code)]`. A pointer-based C ABI cannot be implemented honestly under that constraint: dereferencing C pointers and constructing Rust slices from them requires `unsafe`. Therefore this crate provides the Rust-native API, not a misleading C shim. The original C ABI remains available in `upstream/` and is used by the oracle and benchmarks.

See [PORTING.md](PORTING.md) for the compatibility matrix, the explicitly tested non-UTF-8 limitation, test coverage, unsafe-free audit, and measured C/Rust performance.

## How this port was made

An AI coding agent running an open-weight model wrote this port, and a separate AI review checked it: unsafe-free on
every target, differential tests against the unmodified C original (vendored in `upstream/`), clippy clean, and
benchmarks re-run. See `PORTING.md` for the behaviour differences. Issues and corrections are welcome.
