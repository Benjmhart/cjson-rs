/// Remove JSON whitespace and C/C++ comments with cJSON_Minify semantics.
/// Whitespace inside strings and escaped quotes are preserved.
pub fn minify(input: &str) -> String {
    // Every output byte is copied from the valid UTF-8 input, and removal only
    // occurs at ASCII boundaries, so this conversion cannot fail.
    String::from_utf8(minify_bytes(input.as_bytes())).expect("minify preserves UTF-8")
}

pub fn minify_in_place(input: &mut String) {
    *input = minify(input);
}

pub(crate) fn minify_bytes(input: &[u8]) -> Vec<u8> {
    let end = input
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(input.len());
    let input = &input[..end];
    let mut output = Vec::with_capacity(input.len());
    let mut cursor = 0;
    while cursor < input.len() {
        match input[cursor] {
            b' ' | b'\t' | b'\r' | b'\n' => cursor += 1,
            b'/' if input.get(cursor + 1) == Some(&b'/') => {
                cursor += 2;
                while cursor < input.len() {
                    let byte = input[cursor];
                    cursor += 1;
                    if byte == b'\n' {
                        break;
                    }
                }
            }
            b'/' if input.get(cursor + 1) == Some(&b'*') => {
                cursor += 2;
                while cursor < input.len() {
                    if input[cursor] == b'*' && input.get(cursor + 1) == Some(&b'/') {
                        cursor += 2;
                        break;
                    }
                    cursor += 1;
                }
            }
            // This apparently surprising deletion is upstream's behavior.
            b'/' => cursor += 1,
            b'"' => {
                output.push(b'"');
                cursor += 1;
                while cursor < input.len() {
                    let byte = input[cursor];
                    output.push(byte);
                    cursor += 1;
                    if byte == b'"' {
                        break;
                    }
                    if byte == b'\\' && input.get(cursor) == Some(&b'"') {
                        output.push(b'"');
                        cursor += 1;
                    }
                }
            }
            byte => {
                output.push(byte);
                cursor += 1;
            }
        }
    }
    output
}
