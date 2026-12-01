//! C0 卡带与创作台总入口：统筹卡带规则校验与目录卡带检查/准备。

use serde_json::Value;

pub fn forward<F: FnOnce() -> Value>(action: F) -> Value {
    action()
}
