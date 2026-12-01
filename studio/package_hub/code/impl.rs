//! C2 目录卡带管理：统筹整包检查（inspect）与显式本机准备（prepare）。

use serde_json::Value;
use std::path::Path;

pub fn dispatch_inspect(root: &Path, run: impl FnOnce(&Path) -> Value) -> Value {
    run(root)
}

pub fn dispatch_prepare(
    source: &Path,
    digest: &str,
    local: &Path,
    out: &Path,
    run: impl FnOnce(&Path, &str, &Path, &Path) -> Value,
) -> Value {
    run(source, digest, local, out)
}
