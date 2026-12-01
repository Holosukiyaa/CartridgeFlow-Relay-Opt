//! B3 严格 JSON 与摘要：统一全工程的严格 JSON 解析、安全整数检查、字段精确校验与规范化 SHA-256 摘要。

use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value};
use sha2::{Digest, Sha256};
use std::{cell::Cell, fmt};

pub const MAX_CARD_BYTES: usize = 262_144;
pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
pub const MAX_SAFE_NUMBER_F64: f64 = 9_007_199_254_740_991.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonErrorKind {
    TooLarge,
    InvalidUtf8,
    BomNotAllowed,
    IntegerOutOfRange,
    DepthExceeded,
    DuplicateKey,
    TrailingData,
    InvalidSyntax,
    SerializeFailed,
}

#[derive(Debug, Clone)]
pub struct JsonError {
    pub kind: JsonErrorKind,
    pub detail: String,
}

impl JsonError {
    pub fn new(kind: JsonErrorKind, detail: impl Into<String>) -> Self {
        Self { kind, detail: detail.into() }
    }

    pub fn is_limit(&self) -> bool {
        matches!(
            self.kind,
            JsonErrorKind::TooLarge | JsonErrorKind::IntegerOutOfRange | JsonErrorKind::DepthExceeded
        )
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

/// 词法预扫整数，防止超过 u64/安全整数范围的数字在反序列化时被静默舍入成 f64。
fn check_integer_lexemes(raw: &[u8]) -> Result<(), JsonError> {
    let (mut i, mut quoted) = (0, false);
    while i < raw.len() {
        match raw[i] {
            b'\\' if quoted => i += 2,
            b'"' => {
                quoted = !quoted;
                i += 1;
            }
            b'-' | b'0'..=b'9' if !quoted => {
                let start = i;
                i += 1;
                while i < raw.len() && matches!(raw[i], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-') {
                    i += 1;
                }
                let digits = &raw[start + usize::from(raw[start] == b'-')..i];
                if !digits.is_empty()
                    && digits.iter().all(u8::is_ascii_digit)
                    && (digits.len() > 16
                        || (digits.len() == 16 && digits > b"9007199254740991".as_slice()))
                {
                    return Err(JsonError::new(
                        JsonErrorKind::IntegerOutOfRange,
                        "整数超出 JS/JSON 安全整数上限 2^53 - 1",
                    ));
                }
            }
            _ => i += 1,
        }
    }
    Ok(())
}

struct StrictSeed<'a> {
    depth: usize,
    max_depth: usize,
    failure: &'a Cell<JsonErrorKind>,
}

impl<'de> DeserializeSeed<'de> for StrictSeed<'_> {
    type Value = Value;

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl StrictSeed<'_> {
    fn check_container<E: de::Error>(&self) -> Result<(), E> {
        if self.depth >= self.max_depth {
            self.failure.set(JsonErrorKind::DepthExceeded);
            return Err(E::custom("nesting depth limit exceeded"));
        }
        Ok(())
    }

    fn check_int<E: de::Error>(&self, magnitude: u64) -> Result<(), E> {
        if magnitude > MAX_SAFE_INTEGER {
            self.failure.set(JsonErrorKind::IntegerOutOfRange);
            return Err(E::custom("integer out of safe range"));
        }
        Ok(())
    }
}

impl<'de> Visitor<'de> for StrictSeed<'_> {
    type Value = Value;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a strict JSON value")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> { Ok(Value::Bool(v)) }
    fn visit_unit<E: de::Error>(self) -> Result<Value, E> { Ok(Value::Null) }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> { Ok(Value::String(v.into())) }
    fn visit_string<E: de::Error>(self, v: String) -> Result<Value, E> { Ok(Value::String(v)) }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
        self.check_int(v.unsigned_abs())?;
        Ok(Value::Number(v.into()))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
        self.check_int(v)?;
        Ok(Value::Number(v.into()))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
        Number::from_f64(v).map(Value::Number).ok_or_else(|| E::custom("non-finite float"))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        self.check_container()?;
        let mut items = Vec::new();
        while let Some(v) = access.next_element_seed(StrictSeed {
            depth: self.depth + 1,
            max_depth: self.max_depth,
            failure: self.failure,
        })? {
            items.push(v);
        }
        Ok(Value::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        self.check_container()?;
        let mut map = Map::new();
        while let Some(key) = access.next_key::<String>()? {
            if map.contains_key(&key) {
                self.failure.set(JsonErrorKind::DuplicateKey);
                return Err(de::Error::custom("duplicate object key"));
            }
            let v = access.next_value_seed(StrictSeed {
                depth: self.depth + 1,
                max_depth: self.max_depth,
                failure: self.failure,
            })?;
            map.insert(key, v);
        }
        Ok(Value::Object(map))
    }
}

pub fn parse_strict(raw: &[u8], max_bytes: usize, max_depth: usize) -> Result<Value, JsonError> {
    if raw.len() > max_bytes {
        return Err(JsonError::new(
            JsonErrorKind::TooLarge,
            format!("文档体积 {} 字节超过上限 {} 字节", raw.len(), max_bytes),
        ));
    }
    let text = std::str::from_utf8(raw)
        .map_err(|_| JsonError::new(JsonErrorKind::InvalidUtf8, "文档不是合法的 UTF-8 文本"))?;
    if text.starts_with('\u{feff}') {
        return Err(JsonError::new(JsonErrorKind::BomNotAllowed, "不允许包含 UTF-8 BOM 头"));
    }
    check_integer_lexemes(raw)?;
    let failure = Cell::new(JsonErrorKind::InvalidSyntax);
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let value = StrictSeed { depth: 0, max_depth, failure: &failure }
        .deserialize(&mut deserializer)
        .map_err(|err| JsonError::new(failure.get(), err.to_string()))?;
    deserializer
        .end()
        .map_err(|_| JsonError::new(JsonErrorKind::TrailingData, "JSON 主体后存在多余尾随内容"))?;
    Ok(value)
}

pub fn parse_card_json(raw: &[u8]) -> Result<Value, JsonError> {
    parse_strict(raw, MAX_CARD_BYTES, 32)
}

fn write_canonical(value: &Value, out: &mut Vec<u8>) -> serde_json::Result<()> {
    match value {
        Value::Object(object) => {
            out.push(b'{');
            let mut keys: Vec<_> = object.keys().collect();
            keys.sort_unstable();
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                serde_json::to_writer(&mut *out, key)?;
                out.push(b':');
                write_canonical(&object[key], out)?;
            }
            out.push(b'}');
        }
        Value::Array(array) => {
            out.push(b'[');
            for (index, item) in array.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_canonical(item, out)?;
            }
            out.push(b']');
        }
        _ => serde_json::to_writer(out, value)?,
    }
    Ok(())
}

pub fn canonical_bytes(value: &Value) -> Result<Vec<u8>, JsonError> {
    let mut bytes = Vec::new();
    write_canonical(value, &mut bytes)
        .map_err(|e| JsonError::new(JsonErrorKind::SerializeFailed, e.to_string()))?;
    Ok(bytes)
}

pub fn sha256_hex(raw: &[u8]) -> String {
    Sha256::digest(raw).iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn bytes_digest(raw: &[u8]) -> String {
    format!("sha256:{}", sha256_hex(raw))
}

pub fn canonical_digest(value: &Value) -> Result<String, JsonError> {
    Ok(bytes_digest(&canonical_bytes(value)?))
}

pub fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn is_sha256_digest(value: &Value) -> bool {
    value.as_str().and_then(|s| s.strip_prefix("sha256:")).is_some_and(is_sha256_hex)
}

/// 统一精确字段校验：消灭原工程 5 处重复手写的 exact/fields 函数。
pub fn check_exact_fields<'a>(
    value: &'a Value,
    required: &[&str],
    optional: &[&str],
) -> Result<&'a Map<String, Value>, String> {
    let Some(map) = value.as_object() else {
        return Err("期望是 JSON 对象".into());
    };
    for &req in required {
        if !map.contains_key(req) {
            return Err(format!("缺少必填字段 `{req}`"));
        }
    }
    for key in map.keys() {
        if !required.contains(&key.as_str()) && !optional.contains(&key.as_str()) {
            return Err(format!("包含未声明的多余字段 `{key}`"));
        }
    }
    Ok(map)
}
