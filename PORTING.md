# Porting cJSON 1.7.19 to safe Rust

## Scope and provenance

The reference is DaveGamble/cJSON tag **v1.7.19**, commit `c859b25da02955fef659d658b8f324b5cde87be3`, downloaded from the tagged GitHub archive. See `UPSTREAM.md`. `upstream/` is the unmodified archive and retains upstream's MIT license; the crate license is also MIT.

This ports the core `cJSON.c`/`cJSON.h` library. The separately built optional `cJSON_Utils.c` JSON Pointer/Patch addon is not part of this crate. The reference behavior is the default direct C build in the C locale (no `ENABLE_LOCALES` definition), matching the oracle and benchmark builds.

## Approach

The implementation is written as a Rust-native owned data model rather than a transliteration of pointer manipulation:

| cJSON mechanism | Safe Rust representation |
| --- | --- |
| `cJSON` node plus `next`/`prev`/`child` | `Json` enum; `Vec<Json>` arrays and `Vec<(String, Json)>` objects |
| Base type and ownership flag bits | Enum variants, including distinct `False`, `True`, `Raw`, and `Invalid` |
| Manual `cJSON_Delete` and allocation hooks | Ownership, `Drop`, `String`, and `Vec` |
| Object linked list | Ordered vector, retaining insertion order and duplicate keys |
| `valueint` + `valuedouble` | One `f64`, with saturating `value_int()` projection |
| `cJSON_Duplicate` | `duplicate(bool)`, including shallow containers and the 10,000-level recursion guard |
| `cJSON_Compare` | `cjson_eq`, including relative float tolerance, object-order independence, and self-identity |
| `cJSON_Minify` in-place byte rewriting | Bounds-checked byte copying, then UTF-8-preserving `String` output |
| `sprintf("%g")` number output | Safe `%g` formatting with 15 digits and a 17-digit relative-round-trip fallback |
| Error pointer | `Error { offset, kind }` with byte offsets; successful parse end in `Parsed` |

The parser follows upstream control flow where it affects observable behavior: two-pass string scanning, whitespace bytes `<= 32`, the BOM's available-length check, `strtod`-style numeric prefixes, nesting limit 1,000, and even `parse_hex4`'s unusual conversion of non-hex digits to zero. Default `parse` permits trailing data, just as `cJSON_Parse` does; `parse_with_opts(..., true)` implements required NUL termination. `parse_bytes` does not invent a terminator.

The printer preserves compact and formatted layouts, escapes bytes below 32 as cJSON does, leaves UTF-8 intact, prints non-finite doubles as `null`, emits raw values verbatim, and honors C's NUL-prefix behavior for strings/raw values and key comparisons.

## Test coverage

Run everything with `cargo test -j 2` or `make test`. There are **52 Rust tests**, all passing on the reference machine.

### Upstream suite mapping

| Upstream test source | Rust port |
| --- | --- |
| `parse_value.c`, `parse_number.c`, `parse_string.c`, `parse_array.c`, `parse_object.c` | `tests/upstream_parse.rs` |
| `parse_hex4.c` | Exhaustive 65,536-value upper/lowercase unit test in `src/parser.rs` |
| `parse_with_opts.c`, `parse_examples.c` | Parse-option, explicit-length, BOM, error-offset, and all golden-file tests in `tests/upstream_parse.rs` |
| `print_value.c`, `print_number.c`, `print_string.c`, `print_array.c`, `print_object.c` | `tests/upstream_print.rs` |
| `cjson_add.c`, `misc_tests.c`, `compare_tests.c` | `tests/upstream_tree.rs` |
| `minify_tests.c` | `tests/upstream_minify.rs` |
| `readme_examples.c` | `tests/readme_examples.rs` |

Null-pointer calls, deliberately corrupted linked lists, overlapping mutable C strings, allocator-failure injection, and non-owning reference nodes do not have meaningful safe-Rust call sequences. Their relevant valid-input behavior is covered through `Option`, `Result`, owned mutation, cloning, and standard allocation. The recursion/circular duplication regression is tested with a deeply owned tree instead of a pointer cycle. `PrintBuffered`/`PrintPreallocated` are allocation strategies, not distinct JSON formats; Rust's growable `String` replaces them. Tests for the separate cJSON_Utils addon are outside the stated core-library scope.

### Differential and generated-input tests

`tests/c_oracle.c` builds the pinned C original through the `Makefile`. `tests/common/mod.rs` starts it as a subprocess and frames arbitrary bytes as hexadecimal, avoiding FFI entirely.

- `tests/differential.rs` compares accept/reject status, error offsets, parse-end offsets, compact output, and formatted output on curated malformed/valid inputs and all upstream example files.
- Number formatting is compared for special values plus **4,096 deterministic random `f64` bit patterns**.
- Minification is compared on comments, strings, unterminated inputs, UTF-8, slashes, and embedded NUL.
- `tests/property.rs` generates **400 nested values** and **1,000 character-mutated inputs**, comparing each in normal, explicit-length, and strict modes (4,200 parse comparisons), plus 400 generated/mutated minification comparisons. Fixed xorshift seeds make failures reproducible.
- The generated corpus covers nested arrays/objects, duplicate keys, raw and escaped controls, surrogate pairs, unusual numeric prefixes/exponents, UTF-8, and all cJSON whitespace bytes.

The differential harness found one bring-up bug: an invalid object key initially reported the key start, while cJSON reports one byte later because `parse_string` initializes its pointer before validating the opening quote. This was fixed in `src/parser.rs`; `differential_curated_parse_print_and_errors` (input `{"x":true,}`) prevents regression.

## Behavior differences and limits

### Supported UTF-8 behavior

No remaining output or parse-status differences are known for inputs and trees representable by the Rust API in the tested C-locale environment. In particular, permissive cJSON inputs are intentionally not replaced with strict RFC-only behavior.

### Non-UTF-8 strings: intentional, tested difference

cJSON strings and object keys are arbitrary NUL-terminated byte arrays. Rust `String` must be UTF-8, so byte input containing an invalid UTF-8 sequence inside a parsed string/key returns `ErrorKind::InvalidUtf8`; C accepts and reprints those bytes. The same limitation applies to constructing such a value through the Rust-native `String` API.

Tests:

- `upstream_parse::non_utf8_string_data_is_reported_explicitly`
- `differential::documented_non_utf8_difference_is_explicit`, which first verifies that C accepts the same bytes
- The mutation-property harness excludes only this specific, explicitly identified exception.

This is the sole known semantic difference on parse/print/minify behavior exercised by the suites. It does not affect valid Unicode JSON.

### Undefined or C-only operations

- Upstream's float-to-`int` conversion for NaN has no portable C behavior to reproduce. Rust defines `value_int()` as zero for NaN and saturates infinities; tested in `cjson_set_values_should_preserve_other_types`. Normal finite values match upstream exactly.
- Non-C locales with `ENABLE_LOCALES` are not emulated; the port always reads/writes JSON's `.` decimal point. The pinned oracle uses upstream's default direct-build C-locale behavior.
- No raw C ABI is exported. A thin ABI would require unsafe pointer dereferences and unsafe slice/string construction, violating the primary requirement. This is an interoperability omission, not a JSON behavior difference. The safe Rust API and the original C library in `upstream/` remain independently usable.

## Unsafe-free proof

The library and every Rust test/example target contain `#![forbid(unsafe_code)]`. There are no normal or development Rust dependencies and no build script. The following audit produces no unsafe blocks (the only general `unsafe` text in Rust sources is the `forbid(unsafe_code)` attributes and documentation):

```sh
grep -RIn --include='*.rs' -E '\bunsafe[[:space:]]*\{' src tests examples
cargo tree --edges normal       # only cjson-rs itself
cargo clippy -j 2 --all-targets -- -D warnings
```

`grep` was used instead of adding cargo-geiger and its dependency/toolchain overhead. The C oracle and C benchmark are test-only reference programs; they are not linked into the Rust library.

## Benchmarks

Command: `make benchmark ITERATIONS=3000 SAMPLES=5` (2-job Rust build). Both implementations use optimized builds: C `cc -O2 -std=c99`, Rust `--release` with thin LTO. The workload is the same 3,464-byte `benches/workload.json` (upstream `test4`). Parse timing includes C deletion/Rust drop; print timing includes allocation and release/drop. Each implementation does the same operations and emits matching checksums.

Reference environment: Linux x86_64 under gVisor, 2 available CPUs, GCC 16.2.1, rustc 1.100.1, 2026-12-14. Figures below are **median wall time per operation from five samples of 3,000 iterations**, not a cross-platform performance guarantee.

| Operation | C (µs/op) | Rust (µs/op) | C time / Rust time |
| --- | ---: | ---: | ---: |
| Parse + delete/drop | 10.144 | 13.099 | 1.29× slower in Rust |
| Compact print + free/drop | 3.886 | 7.839 | 2.02× slower in Rust |
| Formatted print + free/drop | 4.205 | 8.114 | 1.93× slower in Rust |

The port currently trades some speed for owned safe data structures, UTF-8 guarantees, and idiomatic results. No performance regression is hidden: C wins all three measured operations on this workload. Re-run the target to get host-specific numbers; raw output is written to ignored `benches/results.txt`.
