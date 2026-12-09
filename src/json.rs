//! Minimal JSON parser (dependency-free).
//!
//! Produces `Json` values: null, bool, number, string, array, object.
//! Sufficient for Vulkan ICD/layer manifests and similar flat JSON.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_object(&self) -> Option<&BTreeMap<String, Json>> {
        match self {
            Json::Obj(m) => Some(m),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum JsonError {
    /// Unexpected character at byte offset.
    Unexpected { offset: usize, ch: char },
    /// Unterminated string/array/object.
    Unterminated { offset: usize },
    /// Trailing garbage after top-level value.
    Trailing { offset: usize },
}

pub fn parse(text: &str) -> Result<Json, JsonError> {
    let b = text.as_bytes();
    let mut pos = 0usize;
    let v = parse_value(b, &mut pos)?;
    skip_ws(b, &mut pos);
    if pos != b.len() {
        return Err(JsonError::Trailing { offset: pos });
    }
    Ok(v)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && matches!(b[*pos], b' ' | b'\t' | b'\n' | b'\r') {
        *pos += 1;
    }
}

fn parse_value(b: &[u8], pos: &mut usize) -> Result<Json, JsonError> {
    skip_ws(b, pos);
    if *pos >= b.len() {
        return Err(JsonError::Unterminated { offset: *pos });
    }
    match b[*pos] {
        b'{' => parse_object(b, pos),
        b'[' => parse_array(b, pos),
        b'"' => Ok(Json::Str(parse_string(b, pos)?)),
        b't' => parse_lit(b, pos, "true", Json::Bool(true)),
        b'f' => parse_lit(b, pos, "false", Json::Bool(false)),
        b'n' => parse_lit(b, pos, "null", Json::Null),
        b'-' | b'0'..=b'9' => parse_number(b, pos),
        c => Err(JsonError::Unexpected {
            offset: *pos,
            ch: c as char,
        }),
    }
}

fn parse_lit(b: &[u8], pos: &mut usize, lit: &str, val: Json) -> Result<Json, JsonError> {
    if b[*pos..].starts_with(lit.as_bytes()) {
        *pos += lit.len();
        Ok(val)
    } else {
        Err(JsonError::Unexpected {
            offset: *pos,
            ch: b[*pos] as char,
        })
    }
}

fn parse_object(b: &[u8], pos: &mut usize) -> Result<Json, JsonError> {
    *pos += 1; // '{'
    let mut m = BTreeMap::new();
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b'}' {
        *pos += 1;
        return Ok(Json::Obj(m));
    }
    loop {
        skip_ws(b, pos);
        if *pos >= b.len() || b[*pos] != b'"' {
            return Err(JsonError::Unexpected {
                offset: *pos,
                ch: b.get(*pos).copied().unwrap_or(0) as char,
            });
        }
        let key = parse_string(b, pos)?;
        skip_ws(b, pos);
        if *pos >= b.len() || b[*pos] != b':' {
            return Err(JsonError::Unexpected {
                offset: *pos,
                ch: b.get(*pos).copied().unwrap_or(0) as char,
            });
        }
        *pos += 1;
        let val = parse_value(b, pos)?;
        m.insert(key, val);
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b',') => *pos += 1,
            Some(b'}') => {
                *pos += 1;
                return Ok(Json::Obj(m));
            }
            _ => return Err(JsonError::Unterminated { offset: *pos }),
        }
    }
}

fn parse_array(b: &[u8], pos: &mut usize) -> Result<Json, JsonError> {
    *pos += 1; // '['
    let mut a = Vec::new();
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b']' {
        *pos += 1;
        return Ok(Json::Arr(a));
    }
    loop {
        let v = parse_value(b, pos)?;
        a.push(v);
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b',') => *pos += 1,
            Some(b']') => {
                *pos += 1;
                return Ok(Json::Arr(a));
            }
            _ => return Err(JsonError::Unterminated { offset: *pos }),
        }
    }
}

fn parse_string(b: &[u8], pos: &mut usize) -> Result<String, JsonError> {
    debug_assert_eq!(b[*pos], b'"');
    *pos += 1;
    let mut out = String::new();
    while *pos < b.len() {
        let c = b[*pos];
        match c {
            b'"' => {
                *pos += 1;
                return Ok(out);
            }
            b'\\' => {
                *pos += 1;
                if *pos >= b.len() {
                    return Err(JsonError::Unterminated { offset: *pos });
                }
                let e = b[*pos];
                *pos += 1;
                match e {
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    b'b' => out.push('\u{8}'),
                    b'f' => out.push('\u{c}'),
                    b'/' => out.push('/'),
                    b'\\' => out.push('\\'),
                    b'"' => out.push('"'),
                    b'u' => {
                        if *pos + 4 > b.len() {
                            return Err(JsonError::Unterminated { offset: *pos });
                        }
                        let hex = std::str::from_utf8(&b[*pos..*pos + 4]).map_err(|_| {
                            JsonError::Unexpected {
                                offset: *pos,
                                ch: 'u',
                            }
                        })?;
                        let cp =
                            u32::from_str_radix(hex, 16).map_err(|_| JsonError::Unexpected {
                                offset: *pos,
                                ch: 'u',
                            })?;
                        // handle surrogate pairs minimally
                        if (0xD800..0xDC00).contains(&cp)
                            && *pos + 10 <= b.len()
                            && b[*pos + 4] == b'\\'
                            && b[*pos + 5] == b'u'
                        {
                            let hex2 = std::str::from_utf8(&b[*pos + 6..*pos + 10]).unwrap_or("0");
                            if let Ok(lo) = u32::from_str_radix(hex2, 16) {
                                if (0xDC00..0xE000).contains(&lo) {
                                    let c = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                    out.push(char::from_u32(c).unwrap_or('\u{FFFD}'));
                                    *pos += 10;
                                    continue;
                                }
                            }
                        }
                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        *pos += 4;
                    }
                    _ => out.push(e as char),
                }
            }
            _ => {
                // collect UTF-8 bytes until quote/backslash
                let start = *pos;
                while *pos < b.len() && b[*pos] != b'"' && b[*pos] != b'\\' {
                    *pos += 1;
                }
                out.push_str(std::str::from_utf8(&b[start..*pos]).map_err(|_| {
                    JsonError::Unexpected {
                        offset: start,
                        ch: '?',
                    }
                })?);
            }
        }
    }
    Err(JsonError::Unterminated { offset: *pos })
}

fn parse_number(b: &[u8], pos: &mut usize) -> Result<Json, JsonError> {
    let start = *pos;
    if b[*pos] == b'-' {
        *pos += 1;
    }
    while *pos < b.len()
        && (b[*pos].is_ascii_digit() || matches!(b[*pos], b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        *pos += 1;
    }
    let s = std::str::from_utf8(&b[start..*pos]).map_err(|_| JsonError::Unexpected {
        offset: start,
        ch: '?',
    })?;
    s.parse::<f64>()
        .map(Json::Num)
        .map_err(|_| JsonError::Unexpected {
            offset: start,
            ch: '?',
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_objects() {
        let j = parse(r#"{"a":1,"b":[true,null,"x"],"c":{"d":-2.5}}"#).unwrap();
        assert_eq!(j.get("a"), Some(&Json::Num(1.0)));
        assert_eq!(j.get("b").unwrap().as_array().unwrap().len(), 3);
        assert_eq!(j.get("c").unwrap().get("d"), Some(&Json::Num(-2.5)));
    }

    #[test]
    fn parses_strings_escapes() {
        let j = parse(r#""a\nb\u0041\\""#).unwrap();
        assert_eq!(j.as_str(), Some("a\nbA\\"));
    }

    #[test]
    fn errors() {
        assert!(parse("{").is_err());
        assert!(parse("[1,2").is_err());
        assert!(parse("{}x").is_err());
        assert!(parse("\"unterm").is_err());
    }
}
