//! B3 严格 JSON 与摘要 · 连接入口。

#[path = "../code/impl.rs"]
mod actual;

pub use actual::{
    JsonError, JsonErrorKind, MAX_CARD_BYTES, MAX_SAFE_INTEGER, MAX_SAFE_NUMBER_F64, bytes_digest,
    canonical_bytes, canonical_digest, check_exact_fields, is_sha256_digest, is_sha256_hex,
    parse_card_json, parse_strict, sha256_hex,
};
