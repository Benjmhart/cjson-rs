#![forbid(unsafe_code)]

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn oracle_path() -> &'static PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let status = Command::new("make")
            .args(["-j", "2", "target/cjson-oracle"])
            .current_dir(&root)
            .status()
            .expect("run make for the C oracle");
        assert!(status.success(), "failed to build the C oracle");
        root.join("target/cjson-oracle")
    })
}

pub fn run_hex(mode: &str, inputs: &[Vec<u8>]) -> Vec<String> {
    let lines: Vec<String> = inputs.iter().map(|input| hex(input)).collect();
    run_lines(mode, &lines)
}

pub fn run_lines(mode: &str, inputs: &[String]) -> Vec<String> {
    let mut child = Command::new(oracle_path())
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start C oracle");
    {
        let mut stdin = child.stdin.take().unwrap();
        for input in inputs {
            writeln!(stdin, "{input}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "C oracle failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), inputs.len(), "oracle output count in {mode}");
    lines
}

pub fn hex(bytes: &[u8]) -> String {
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
