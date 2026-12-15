//! Direct zero-copy-slice JSON (`&str` -> `babbel_core::Value`) fast parser.
//!
//! Bypasses `dyn ISource` virtual dispatch, `json::Node`, `HashMap` hashing,
//! and `Node -> Value` double-AST conversion for `JsonEngine::parse_str`.

#[cfg(not(feature = "std"))]
use alloc::{string::String, vec::Vec};

use babbel_core::{BabbelError, Value};

const MAX_DEPTH: usize = 128;

/// Parses a JSON string directly into a [`Value`] without intermediate AST or HashMap overhead.
pub fn parse_str_to_value(input: &str) -> Result<Value, BabbelError> {
    let mut parser = FastValueParser {
        input,
        bytes: input.as_bytes(),
        pos: 0,
        depth: 0,
    };
    parser.skip_ws();
    let val = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(
            BabbelError::syntax("Unexpected trailing characters in JSON").with_format("json"),
        );
    }
    Ok(val)
}

struct FastValueParser<'a> {
    input: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> FastValueParser<'a> {
    #[inline]
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    #[inline]
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<Value, BabbelError> {
        let b = self
            .peek()
            .ok_or_else(|| BabbelError::eof("Unexpected end of JSON input").with_format("json"))?;
        match b {
            b'"' => self.parse_string().map(Value::String),
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b't' => self.parse_true(),
            b'f' => self.parse_false(),
            b'n' => self.parse_null(),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(BabbelError::syntax("Unexpected character in JSON").with_format("json")),
        }
    }

    #[inline]
    fn parse_true(&mut self) -> Result<Value, BabbelError> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(Value::Bool(true))
        } else {
            Err(BabbelError::syntax("Invalid literal, expected 'true'").with_format("json"))
        }
    }

    #[inline]
    fn parse_false(&mut self) -> Result<Value, BabbelError> {
        if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(Value::Bool(false))
        } else {
            Err(BabbelError::syntax("Invalid literal, expected 'false'").with_format("json"))
        }
    }

    #[inline]
    fn parse_null(&mut self) -> Result<Value, BabbelError> {
        if self.bytes[self.pos..].starts_with(b"null") {
            self.pos += 4;
            Ok(Value::Null)
        } else {
            Err(BabbelError::syntax("Invalid literal, expected 'null'").with_format("json"))
        }
    }

    fn parse_string(&mut self) -> Result<String, BabbelError> {
        // Consume opening '"'
        self.pos += 1;
        let start = self.pos;

        // Fast path: scan contiguous unescaped bytes
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                let s = String::from(&self.input[start..self.pos]);
                self.pos += 1;
                return Ok(s);
            }
            if b == b'\\' {
                return self.parse_string_escaped(start);
            }
            if b < 0x20 {
                return Err(
                    BabbelError::syntax("Unescaped control character in JSON string")
                        .with_format("json"),
                );
            }
            self.pos += 1;
        }
        Err(BabbelError::eof("Unterminated JSON string").with_format("json"))
    }

    fn parse_string_escaped(&mut self, start: usize) -> Result<String, BabbelError> {
        let mut out = String::with_capacity((self.pos - start) + 16);
        out.push_str(&self.input[start..self.pos]);

        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| BabbelError::eof("Unterminated escape").with_format("json"))?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0C'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if !self.bytes[self.pos..].starts_with(b"\\u") {
                                return Err(BabbelError::syntax(
                                    "Unpaired high surrogate in JSON string",
                                )
                                .with_format("json"));
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(BabbelError::syntax(
                                    "Invalid low surrogate in JSON string",
                                )
                                .with_format("json"));
                            }
                            let cp =
                                0x10000 + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            let ch = char::from_u32(cp).ok_or_else(|| {
                                BabbelError::syntax("Invalid Unicode scalar").with_format("json")
                            })?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(BabbelError::syntax(
                                "Unpaired low surrogate in JSON string",
                            )
                            .with_format("json"));
                        } else {
                            let ch = char::from_u32(code as u32).ok_or_else(|| {
                                BabbelError::syntax("Invalid Unicode escape").with_format("json")
                            })?;
                            out.push(ch);
                        }
                    }
                    _ => {
                        return Err(
                            BabbelError::syntax("Invalid escape sequence in JSON string")
                                .with_format("json"),
                        );
                    }
                }
            } else if b < 0x20 {
                return Err(
                    BabbelError::syntax("Unescaped control character in JSON string")
                        .with_format("json"),
                );
            } else {
                let run_start = self.pos;
                self.pos += 1;
                while self.pos < self.bytes.len() {
                    let nb = self.bytes[self.pos];
                    if nb == b'"' || nb == b'\\' || nb < 0x20 {
                        break;
                    }
                    self.pos += 1;
                }
                out.push_str(&self.input[run_start..self.pos]);
            }
        }
        Err(BabbelError::eof("Unterminated JSON string").with_format("json"))
    }

    fn parse_hex4(&mut self) -> Result<u16, BabbelError> {
        if self.pos + 4 > self.bytes.len() {
            return Err(BabbelError::eof("Incomplete \\uXXXX escape").with_format("json"));
        }
        let mut val: u16 = 0;
        for &b in &self.bytes[self.pos..self.pos + 4] {
            let d = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => {
                    return Err(
                        BabbelError::syntax("Invalid hex digit in \\u escape").with_format("json")
                    );
                }
            };
            val = (val << 4) | d;
        }
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<Value, BabbelError> {
        let start = self.pos;
        let neg = if self.peek() == Some(b'-') {
            self.pos += 1;
            true
        } else {
            false
        };

        let first = self
            .peek()
            .ok_or_else(|| BabbelError::syntax("Incomplete number").with_format("json"))?;

        let mut int_val: u64 = 0;
        let mut int_overflow = false;

        if first == b'0' {
            self.pos += 1;
            if let Some(b'0'..=b'9') = self.peek() {
                return Err(
                    BabbelError::syntax("Leading zeros are not permitted in JSON")
                        .with_format("json"),
                );
            }
        } else if first.is_ascii_digit() {
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    if !int_overflow {
                        if let Some(next) = int_val
                            .checked_mul(10)
                            .and_then(|v| v.checked_add((b - b'0') as u64))
                        {
                            int_val = next;
                        } else {
                            int_overflow = true;
                        }
                    }
                    self.pos += 1;
                } else {
                    break;
                }
            }
        } else {
            return Err(BabbelError::syntax("Invalid number syntax").with_format("json"));
        }

        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == frac_start {
                return Err(
                    BabbelError::syntax("Expected digit after decimal point").with_format("json")
                );
            }
        }

        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                return Err(BabbelError::syntax("Expected digit in exponent").with_format("json"));
            }
        }

        if !is_float && !int_overflow {
            let signed = if neg {
                -(int_val as i128)
            } else {
                int_val as i128
            };
            return Ok(Value::Integer(signed));
        }

        let slice = &self.input[start..self.pos];
        if !is_float {
            if let Ok(i) = slice.parse::<i128>() {
                return Ok(Value::Integer(i));
            }
        }
        let f = slice.parse::<f64>().map_err(|_| {
            BabbelError::syntax("Invalid floating-point number").with_format("json")
        })?;
        if !f.is_finite() {
            return Err(BabbelError::syntax("Number out of finite f64 range").with_format("json"));
        }
        Ok(Value::Float(f))
    }

    fn parse_array(&mut self) -> Result<Value, BabbelError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(
                BabbelError::syntax("JSON maximum recursion depth exceeded").with_format("json")
            );
        }
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Value::Array(items));
        }
        loop {
            let item = self.parse_value()?;
            items.push(item);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws();
                }
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(Value::Array(items));
                }
                _ => {
                    return Err(BabbelError::syntax("Expected ',' or ']' in JSON array")
                        .with_format("json"));
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, BabbelError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(
                BabbelError::syntax("JSON maximum recursion depth exceeded").with_format("json")
            );
        }
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Value::Object(entries));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err(
                    BabbelError::syntax("Expected string key in JSON object").with_format("json")
                );
            }
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(
                    BabbelError::syntax("Expected ':' after object key").with_format("json")
                );
            }
            self.pos += 1;
            self.skip_ws();
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                    self.skip_ws();
                }
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(Value::Object(entries));
                }
                _ => {
                    return Err(BabbelError::syntax("Expected ',' or '}' in JSON object")
                        .with_format("json"));
                }
            }
        }
    }
}
