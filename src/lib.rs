//! A safe, dependency-free Rust port of cJSON 1.7.19.
//!
//! The default parser intentionally accepts the same useful extensions as
//! cJSON: trailing input, leading zeroes, and unescaped control bytes in
//! strings. Use [`parse_with_opts`] with `require_null_terminated = true` when
//! trailing garbage must be rejected.

#![forbid(unsafe_code)]

mod minify;
mod parser;
mod printer;
mod value;

pub use minify::{minify, minify_in_place};
pub use parser::{
    Error, ErrorKind, Parsed, parse, parse_bytes, parse_bytes_with_opts, parse_with_opts,
};
pub use printer::PrintError;
pub use value::{Json, JsonType, compare_double};

/// The upstream release whose behavior this crate implements.
pub const CJSON_VERSION: &str = "1.7.19";
/// Maximum array/object nesting accepted by the parser, matching upstream.
pub const CJSON_NESTING_LIMIT: usize = 1000;
/// Maximum child recursion used by [`Json::duplicate`], matching upstream.
pub const CJSON_CIRCULAR_LIMIT: usize = 10000;
