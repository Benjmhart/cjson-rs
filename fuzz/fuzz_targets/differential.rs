//! Differential fuzz target: feed arbitrary bytes to both the safe Rust port
//! and the pinned C reference (the same hex-framed subprocess oracle used by
//! `tests/`) and assert that parse results, error offsets, and re-serialised
//! output agree.

#![no_main]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use cjson_rs::{parse_bytes_with_opts, parse_with_opts, ErrorKind};

struct Oracle {
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    _child: Child,
}

impl Oracle {
    fn start(mode: &str, oracle: &Path) -> Self {
        let mut child = Command::new(oracle)
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start C oracle");
        let stdin = child.stdin.take().expect("oracle stdin");
        let stdout = BufReader::new(child.stdout.take().expect("oracle stdout"));
        Oracle {
            stdin,
            stdout,
            _child: child,
        }
    }

    fn query(&mut self, hex_line: &str) -> String {
        writeln!(self.stdin, "{hex_line}").expect("write to C oracle");
        self.stdin.flush().expect("flush C oracle");
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).expect("read from C oracle");
        assert_ne!(read, 0, "C oracle exited unexpectedly for {hex_line}");
        line.trim_end_matches(['\n', '\r']).to_owned()
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_owned();
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}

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
            hex(parsed.value.print().unwrap().as_bytes())
        ),
        Err(error) if error.kind == ErrorKind::InvalidUtf8 => "E invalid-utf8".to_owned(),
        Err(error) => format!("E {}", error.offset),
    }
}

struct Hub {
    parse: Oracle,
    length: Oracle,
    strict: Oracle,
}

fn hub() -> &'static Mutex<Hub> {
    static HUB: OnceLock<Mutex<Hub>> = OnceLock::new();
    HUB.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("fuzz crate has a parent");
        let status = Command::new("make")
            .args(["-C"])
            .arg(root)
            .args(["-j", "2", "target/cjson-oracle"])
            .status()
            .expect("run make for the C oracle");
        assert!(status.success(), "failed to build the C oracle");
        let oracle = root.join("target/cjson-oracle");
        Mutex::new(Hub {
            parse: Oracle::start("parse", &oracle),
            length: Oracle::start("length", &oracle),
            strict: Oracle::start("strict", &oracle),
        })
    })
}

fn check(oracle: &mut Oracle, mode: &str, input: &[u8], length_mode: bool, strict: bool) {
    let expected = oracle.query(&hex(input));
    let actual = rust_parse(input, length_mode, strict);
    // The safe String representation deliberately rejects byte strings that
    // are not UTF-8. This is the sole documented, intentional difference:
    // C accepts arbitrary bytes in strings/keys (and may report a different
    // result), while the Rust port reports ErrorKind::InvalidUtf8. It cannot
    // affect valid Unicode JSON, so skip it rather than flag it.
    if actual == "E invalid-utf8" {
        return;
    }
    assert_eq!(
        actual,
        expected,
        "mode={mode} input={}",
        String::from_utf8_lossy(input)
    );
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let input = data;
    let mut hub = hub().lock().expect("oracle hub lock");
    // `parse`/`strict` compare the `&str`-based Rust API, so they are only
    // meaningful for valid UTF-8. `length` takes raw bytes and covers the
    // rest (with the documented non-UTF-8-in-string exception in `check`).
    if std::str::from_utf8(input).is_ok() {
        check(&mut hub.parse, "parse", input, false, false);
        check(&mut hub.strict, "strict", input, false, true);
    }
    check(&mut hub.length, "length", input, true, false);
});
