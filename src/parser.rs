use crate::{CJSON_NESTING_LIMIT, Json};
use std::error::Error as StdError;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    InvalidSyntax,
    InvalidUnicode,
    InvalidUtf8,
    NestingLimit,
    TrailingCharacters,
    EmptyInput,
}

/// A parse failure with a byte offset into the original input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Error {
    pub offset: usize,
    pub kind: ErrorKind,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "cJSON parse error at byte {}: {:?}",
            self.offset, self.kind
        )
    }
}
impl StdError for Error {}

#[derive(Clone, Debug, PartialEq)]
pub struct Parsed {
    pub value: Json,
    /// Byte immediately after the parsed value (or the NUL/whitespace position
    /// when null termination was required).
    pub end: usize,
}

/// Equivalent to `cJSON_Parse`: trailing input is allowed and an implicit NUL
/// is available just past the Rust string.
pub fn parse(input: &str) -> Result<Json, Error> {
    parse_with_opts(input, false).map(|parsed| parsed.value)
}

/// Length-based parsing without adding an implicit terminator, corresponding
/// to `cJSON_ParseWithLength`.
pub fn parse_bytes(input: &[u8]) -> Result<Json, Error> {
    parse_bytes_with_opts(input, false).map(|parsed| parsed.value)
}

pub fn parse_with_opts(input: &str, require_null_terminated: bool) -> Result<Parsed, Error> {
    let bytes = input.as_bytes();
    let c_len = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    parse_impl(&bytes[..c_len], true, require_null_terminated)
}

pub fn parse_bytes_with_opts(input: &[u8], require_null_terminated: bool) -> Result<Parsed, Error> {
    parse_impl(input, false, require_null_terminated)
}

fn parse_impl(
    input: &[u8],
    implicit_nul: bool,
    require_null_terminated: bool,
) -> Result<Parsed, Error> {
    if input.is_empty() && !implicit_nul {
        return Err(Error {
            offset: 0,
            kind: ErrorKind::EmptyInput,
        });
    }
    let mut parser = Parser {
        input,
        length: input.len() + usize::from(implicit_nul),
        offset: 0,
        depth: 0,
    };
    // Upstream only recognizes a BOM when at least five buffer bytes are
    // addressable (including the terminator when one is present).
    if parser.can_access(4) && parser.input.starts_with(&[0xEF, 0xBB, 0xBF]) {
        parser.offset = 3;
    }
    parser.skip_whitespace();
    let value = match parser.parse_value() {
        Ok(value) => value,
        Err(mut error) => {
            error.offset = parser.offset.min(parser.length.saturating_sub(1));
            return Err(error);
        }
    };
    if require_null_terminated {
        parser.skip_whitespace();
        if parser.get(0) != Some(0) {
            let offset = parser.offset.min(parser.length.saturating_sub(1));
            return Err(Error {
                offset,
                kind: ErrorKind::TrailingCharacters,
            });
        }
    }
    Ok(Parsed {
        value,
        end: parser.offset,
    })
}

struct Parser<'a> {
    input: &'a [u8],
    length: usize,
    offset: usize,
    depth: usize,
}

impl Parser<'_> {
    fn get(&self, index: usize) -> Option<u8> {
        let absolute = self.offset.checked_add(index)?;
        if absolute < self.input.len() {
            Some(self.input[absolute])
        } else if absolute < self.length {
            Some(0)
        } else {
            None
        }
    }

    fn can_access(&self, index: usize) -> bool {
        self.offset
            .checked_add(index)
            .is_some_and(|position| position < self.length)
    }

    fn can_read(&self, count: usize) -> bool {
        self.offset
            .checked_add(count)
            .is_some_and(|end| end <= self.length)
    }

    fn skip_whitespace(&mut self) {
        if !self.can_access(0) {
            return;
        }
        while self.get(0).is_some_and(|byte| byte <= 32) {
            self.offset += 1;
        }
        if self.offset == self.length && self.length > 0 {
            self.offset -= 1;
        }
    }

    fn error(&self, kind: ErrorKind) -> Error {
        Error {
            offset: self.offset,
            kind,
        }
    }

    fn parse_value(&mut self) -> Result<Json, Error> {
        if self.can_read(4) && self.keyword(b"null") {
            self.offset += 4;
            return Ok(Json::Null);
        }
        if self.can_read(5) && self.keyword(b"false") {
            self.offset += 5;
            return Ok(Json::False);
        }
        if self.can_read(4) && self.keyword(b"true") {
            self.offset += 4;
            return Ok(Json::True);
        }
        match self.get(0) {
            Some(b'"') => self.parse_string().map(Json::String),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(Json::Number),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            _ => Err(self.error(ErrorKind::InvalidSyntax)),
        }
    }

    fn keyword(&self, keyword: &[u8]) -> bool {
        (0..keyword.len()).all(|index| self.get(index) == Some(keyword[index]))
    }

    fn parse_number(&mut self) -> Result<f64, Error> {
        let start = self.offset;
        let mut scanned = 0;
        while self
            .get(scanned)
            .is_some_and(|byte| matches!(byte, b'0'..=b'9' | b'+' | b'-' | b'e' | b'E' | b'.'))
        {
            scanned += 1;
        }
        let bytes = &self.input[start..start + scanned.min(self.input.len().saturating_sub(start))];
        let converted = strtod_prefix_len(bytes);
        if converted == 0 {
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        // All accepted characters are ASCII, so this conversion is infallible.
        let text = std::str::from_utf8(&bytes[..converted]).expect("number scanner emits ASCII");
        let number = text
            .parse::<f64>()
            .map_err(|_| self.error(ErrorKind::InvalidSyntax))?;
        self.offset += converted;
        Ok(number)
    }

    /// Parse a string using upstream's two-pass scan so failure offsets agree.
    fn parse_string(&mut self) -> Result<String, Error> {
        if self.get(0) != Some(b'"') {
            // upstream initializes input_pointer to offset + 1 before this
            // check and reports that pointer on failure (not the key start).
            self.offset = self.offset.saturating_add(1);
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        let start = self.offset;
        let mut input_pointer = start + 1;
        let mut input_end = start + 1;
        while input_end < self.length && self.byte_at(input_end) != Some(b'"') {
            if self.byte_at(input_end) == Some(b'\\') {
                if input_end + 1 >= self.length {
                    self.offset = input_pointer;
                    return Err(self.error(ErrorKind::InvalidUnicode));
                }
                input_end += 1;
            }
            input_end += 1;
        }
        if input_end >= self.length || self.byte_at(input_end) != Some(b'"') {
            self.offset = input_pointer;
            return Err(self.error(ErrorKind::InvalidSyntax));
        }

        let mut output = Vec::with_capacity(input_end.saturating_sub(start));
        while input_pointer < input_end {
            match self.byte_at(input_pointer) {
                Some(b'\\') => {
                    let escape = self.byte_at(input_pointer + 1);
                    match escape {
                        Some(b'b') => output.push(8),
                        Some(b'f') => output.push(12),
                        Some(b'n') => output.push(b'\n'),
                        Some(b'r') => output.push(b'\r'),
                        Some(b't') => output.push(b'\t'),
                        Some(b'"' | b'\\' | b'/') => output.push(escape.unwrap()),
                        Some(b'u') => {
                            let sequence_length = self
                                .decode_utf16(input_pointer, input_end, &mut output)
                                .ok_or_else(|| {
                                    self.offset = input_pointer;
                                    self.error(ErrorKind::InvalidUnicode)
                                })?;
                            input_pointer += sequence_length;
                            continue;
                        }
                        _ => {
                            self.offset = input_pointer;
                            return Err(self.error(ErrorKind::InvalidUnicode));
                        }
                    }
                    input_pointer += 2;
                }
                Some(byte) => {
                    output.push(byte);
                    input_pointer += 1;
                }
                None => {
                    self.offset = input_pointer;
                    return Err(self.error(ErrorKind::InvalidSyntax));
                }
            }
        }
        self.offset = input_end + 1;
        String::from_utf8(output).map_err(|_| {
            self.offset = start + 1;
            self.error(ErrorKind::InvalidUtf8)
        })
    }

    /// Returns the consumed source length (6 or 12), or None for bad surrogates.
    fn decode_utf16(&self, start: usize, end: usize, output: &mut Vec<u8>) -> Option<usize> {
        if end.checked_sub(start)? < 6 {
            return None;
        }
        let first = parse_hex4(self.input.get(start + 2..start + 6)?);
        if (0xDC00..=0xDFFF).contains(&first) {
            return None;
        }
        let (codepoint, length) = if (0xD800..=0xDBFF).contains(&first) {
            let second = start + 6;
            if end.checked_sub(second)? < 6
                || self.byte_at(second) != Some(b'\\')
                || self.byte_at(second + 1) != Some(b'u')
            {
                return None;
            }
            let low = parse_hex4(self.input.get(second + 2..second + 6)?);
            if !(0xDC00..=0xDFFF).contains(&low) {
                return None;
            }
            (0x10000 + (((first & 0x3FF) << 10) | (low & 0x3FF)), 12)
        } else {
            (first, 6)
        };
        let character = char::from_u32(codepoint)?;
        let mut encoded = [0; 4];
        output.extend_from_slice(character.encode_utf8(&mut encoded).as_bytes());
        Some(length)
    }

    fn byte_at(&self, position: usize) -> Option<u8> {
        if position < self.input.len() {
            Some(self.input[position])
        } else if position < self.length {
            Some(0)
        } else {
            None
        }
    }

    fn parse_array(&mut self) -> Result<Json, Error> {
        if self.depth >= CJSON_NESTING_LIMIT {
            return Err(self.error(ErrorKind::NestingLimit));
        }
        self.depth += 1;
        if self.get(0) != Some(b'[') {
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        self.offset += 1;
        self.skip_whitespace();
        let mut items = Vec::new();
        if self.get(0) == Some(b']') {
            self.depth -= 1;
            self.offset += 1;
            return Ok(Json::Array(items));
        }
        if !self.can_access(0) {
            self.offset = self.offset.saturating_sub(1);
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        self.offset -= 1;
        loop {
            self.offset += 1;
            self.skip_whitespace();
            items.push(self.parse_value()?);
            self.skip_whitespace();
            if self.get(0) != Some(b',') {
                break;
            }
        }
        if self.get(0) != Some(b']') {
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        self.depth -= 1;
        self.offset += 1;
        Ok(Json::Array(items))
    }

    fn parse_object(&mut self) -> Result<Json, Error> {
        if self.depth >= CJSON_NESTING_LIMIT {
            return Err(self.error(ErrorKind::NestingLimit));
        }
        self.depth += 1;
        if self.get(0) != Some(b'{') {
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        self.offset += 1;
        self.skip_whitespace();
        let mut items = Vec::new();
        if self.get(0) == Some(b'}') {
            self.depth -= 1;
            self.offset += 1;
            return Ok(Json::Object(items));
        }
        if !self.can_access(0) {
            self.offset = self.offset.saturating_sub(1);
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        self.offset -= 1;
        loop {
            if !self.can_access(1) {
                return Err(self.error(ErrorKind::InvalidSyntax));
            }
            self.offset += 1;
            self.skip_whitespace();
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.get(0) != Some(b':') {
                return Err(self.error(ErrorKind::InvalidSyntax));
            }
            self.offset += 1;
            self.skip_whitespace();
            let value = self.parse_value()?;
            items.push((key, value));
            self.skip_whitespace();
            if self.get(0) != Some(b',') {
                break;
            }
        }
        if self.get(0) != Some(b'}') {
            return Err(self.error(ErrorKind::InvalidSyntax));
        }
        self.depth -= 1;
        self.offset += 1;
        Ok(Json::Object(items))
    }
}

/// Invalid hexadecimal digits deliberately become zero in upstream parse_hex4.
fn parse_hex4(input: &[u8]) -> u32 {
    let mut value = 0;
    for byte in input.iter().take(4) {
        let digit = match byte {
            b'0'..=b'9' => (byte - b'0') as u32,
            b'A'..=b'F' => (byte - b'A') as u32 + 10,
            b'a'..=b'f' => (byte - b'a') as u32 + 10,
            _ => return 0,
        };
        value = (value << 4) | digit;
    }
    value
}

/// Length of the decimal prefix accepted by C strtod. The scanner has already
/// restricted the alphabet, so this primarily handles incomplete exponents.
fn strtod_prefix_len(input: &[u8]) -> usize {
    let mut cursor = usize::from(matches!(input.first(), Some(b'+' | b'-')));
    let integer_start = cursor;
    while matches!(input.get(cursor), Some(b'0'..=b'9')) {
        cursor += 1;
    }
    let mut digits = cursor - integer_start;
    if input.get(cursor) == Some(&b'.') {
        cursor += 1;
        let fraction_start = cursor;
        while matches!(input.get(cursor), Some(b'0'..=b'9')) {
            cursor += 1;
        }
        digits += cursor - fraction_start;
    }
    if digits == 0 {
        return 0;
    }
    let before_exponent = cursor;
    if matches!(input.get(cursor), Some(b'e' | b'E')) {
        cursor += 1;
        if matches!(input.get(cursor), Some(b'+' | b'-')) {
            cursor += 1;
        }
        let exponent_start = cursor;
        while matches!(input.get(cursor), Some(b'0'..=b'9')) {
            cursor += 1;
        }
        if cursor == exponent_start {
            return before_exponent;
        }
    }
    cursor
}

#[cfg(test)]
mod tests {
    use super::parse_hex4;
    #[test]
    fn hex4_matches_all_upstream_combinations_and_quirks() {
        for number in 0..=0xffff {
            assert_eq!(parse_hex4(format!("{number:04x}").as_bytes()), number);
            assert_eq!(parse_hex4(format!("{number:04X}").as_bytes()), number);
        }
        for mixed in [
            "beef", "beeF", "beEf", "beEF", "bEef", "bEeF", "bEEf", "bEEF", "Beef", "BeeF", "BeEf",
            "BeEF", "BEef", "BEeF", "BEEf", "BEEF",
        ] {
            assert_eq!(parse_hex4(mixed.as_bytes()), 0xbeef);
        }
        assert_eq!(parse_hex4(b"xyz!"), 0);
    }
}
