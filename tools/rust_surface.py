#!/usr/bin/env python3
"""纯标准库 Rust 词法扫描、越界宏检测与对外接口指纹提取器。

解决传统正则扫描的 3 个痛点：
1. 词法级识别注释、字符串与原始字符串（r#"..."#），注释或字符串里的 `#[path]` / `include!` 零误报；
2. 拦截任意空格的 `#[ path = ... ]`、`#[cfg_attr(..., path = ...)]` 与跨房 `include!` / `include_str!` / `include_bytes!`；
3. 计算每间房的「纯对外公开接口指纹」（忽略函数体、私有字段、私有方法、#[cfg(test)] 与文档注释），
   实现“改私有实现不逼改 ROOM.md，对外接口签名变了才强制同步文档”。
"""
from __future__ import annotations

from dataclasses import dataclass
import hashlib
from pathlib import Path
import re
from typing import Any


@dataclass(frozen=True)
class Tok:
    kind: str  # IDENT | STR | NUM | PUNCT
    val: str
    line: int


_TOKEN_CACHE: dict[str, list[Tok]] = {}

_RUST_TOK_RE = re.compile(
    r"""
      (?P<NL>\n)
    | (?P<WS>[ \t\r]+)
    | (?P<LCOM>//[^\n]*)
    | (?P<BCOM>/\*)
    | (?P<RSTR>(?:b|c)?r(?P<RH>\#*)"(?P<RB>[\s\S]*?)"(?P=RH))
    | (?P<STR>(?:b|c)?"(?P<SB>(?:\\[\s\S]|[^"\\])*)")
    | (?P<CHAR>b?'(?P<CB>\\[^'\n]+|[^'\\\n])')
    | (?P<IDENT>[A-Za-z_][A-Za-z0-9_]*)
    | (?P<NUM>[0-9][A-Za-z0-9_]*)
    | (?P<PUNCT>::|->|.)
    """,
    re.X,
)


def tokenize_rust(source: str) -> list[Tok]:
    """将 Rust 源码拆为词法 token 流（C 级正则分词 + 内存缓存，精确处理嵌套块注释与 r#\"...\"#）。"""
    cached = _TOKEN_CACHE.get(source)
    if cached is not None:
        return cached
    out: list[Tok] = []
    n = len(source)
    pos = 0
    line = 1
    match = _RUST_TOK_RE.match
    while pos < n:
        m = match(source, pos)
        if m is None:
            pos += 1
            continue
        kind = m.lastgroup
        pos = m.end()
        if kind == "WS" or kind == "LCOM":
            continue
        if kind == "NL":
            line += 1
            continue
        if kind == "BCOM":
            depth = 1
            while pos < n and depth > 0:
                if source[pos] == "\n":
                    line += 1
                    pos += 1
                elif source[pos] == "/" and pos + 1 < n and source[pos + 1] == "*":
                    depth += 1
                    pos += 2
                elif source[pos] == "*" and pos + 1 < n and source[pos + 1] == "/":
                    depth -= 1
                    pos += 2
                else:
                    pos += 1
            continue
        if kind == "RSTR":
            body = m.group("RB")
            out.append(Tok("STR", body, line))
            line += body.count("\n")
            continue
        if kind == "STR":
            body = m.group("SB")
            out.append(Tok("STR", body, line))
            line += body.count("\n")
            continue
        if kind == "CHAR":
            out.append(Tok("STR", m.group("CB"), line))
            continue
        out.append(Tok(kind, m.group(0), line))
    if len(_TOKEN_CACHE) > 512:
        _TOKEN_CACHE.clear()
    _TOKEN_CACHE[source] = out
    return out


def _match_bracket(toks: list[Tok], open_idx: int) -> int:
    pairs = {"{": "}", "(": ")", "[": "]"}
    opener = toks[open_idx].val
    closer = pairs[opener]
    depth = 0
    for k in range(open_idx, len(toks)):
        if toks[k].kind == "PUNCT":
            if toks[k].val == opener:
                depth += 1
            elif toks[k].val == closer:
                depth -= 1
                if depth == 0:
                    return k
    return len(toks) - 1


def _attr_is_cfg_test(toks: list[Tok], lbracket: int, rbracket: int) -> bool:
    inner = toks[lbracket + 1 : rbracket]
    if not inner or inner[0].kind != "IDENT" or inner[0].val != "cfg":
        return False
    return any(t.kind == "IDENT" and t.val == "test" for t in inner[1:])


def _attr_is_doc(toks: list[Tok], lbracket: int, rbracket: int) -> bool:
    inner = toks[lbracket + 1 : rbracket]
    return bool(inner and inner[0].kind == "IDENT" and inner[0].val == "doc")


def strip_cfg_test_items(toks: list[Tok]) -> list[Tok]:
    """跳过带有 #[cfg(test)] 属性的完整条目（mod / fn / impl / struct 等）。"""
    out: list[Tok] = []
    i = 0
    n = len(toks)
    while i < n:
        if toks[i].kind == "PUNCT" and toks[i].val == "#":
            j = i + 1
            is_inner = j < n and toks[j].kind == "PUNCT" and toks[j].val == "!"
            if is_inner:
                j += 1
            if j < n and toks[j].kind == "PUNCT" and toks[j].val == "[":
                rb = _match_bracket(toks, j)
                if not is_inner and _attr_is_cfg_test(toks, j, rb):
                    # 跳过紧随的连续属性，然后跳过整条 item（到 ; 或配对的 }）
                    k = rb + 1
                    while k < n and toks[k].kind == "PUNCT" and toks[k].val == "#":
                        kk = k + 1
                        if kk < n and toks[kk].kind == "PUNCT" and toks[kk].val == "[":
                            k = _match_bracket(toks, kk) + 1
                        else:
                            break
                    while k < n:
                        if toks[k].kind == "PUNCT" and toks[k].val == ";":
                            k += 1
                            break
                        if toks[k].kind == "PUNCT" and toks[k].val == "{":
                            k = _match_bracket(toks, k) + 1
                            break
                        if toks[k].kind == "PUNCT" and toks[k].val in ("(", "["):
                            k = _match_bracket(toks, k) + 1
                            continue
                        k += 1
                    i = k
                    continue
        out.append(toks[i])
        i += 1
    return out


def extract_rust_crate_refs(source: str, mod_map: dict[str, Path]) -> list[Path]:
    """基于 token 流提取真实跨模块 `crate::<mod>` / `crate::{a, b::X}` 引用，跳过注释、字符串与 #[cfg(test)]。"""
    if "crate::" not in source:
        return []
    toks = strip_cfg_test_items(tokenize_rust(source))
    targets: list[Path] = []
    seen: set[Path] = set()
    i = 0
    n = len(toks)
    while i < n:
        if toks[i].kind == "IDENT" and toks[i].val == "crate" and i + 2 < n and toks[i + 1].val == "::":
            nxt = toks[i + 2]
            if nxt.kind == "IDENT" and nxt.val in mod_map:
                p = mod_map[nxt.val]
                if p not in seen:
                    seen.add(p)
                    targets.append(p)
            elif nxt.kind == "PUNCT" and nxt.val == "{":
                rb = _match_bracket(toks, i + 2)
                # 遍历顶层逗号分隔项的首标识符
                depth = 0
                expect_head = True
                for k in range(i + 3, rb):
                    t = toks[k]
                    if t.kind == "PUNCT" and t.val == "{":
                        depth += 1
                    elif t.kind == "PUNCT" and t.val == "}":
                        depth -= 1
                    elif depth == 0 and t.kind == "PUNCT" and t.val == ",":
                        expect_head = True
                    elif depth == 0 and expect_head and t.kind == "IDENT":
                        if t.val in mod_map and mod_map[t.val] not in seen:
                            seen.add(mod_map[t.val])
                            targets.append(mod_map[t.val])
                        expect_head = False
                i = rb + 1
                continue
        i += 1
    return targets


def _unescape_rust_str(raw: str) -> str:
    return raw.replace("\\\\", "\\").replace('\\"', '"')


def _normalize_path(p: Path) -> Path:
    parts: list[str] = []
    anchor = p.anchor
    for part in p.parts:
        if part == anchor:
            continue
        if part == ".":
            continue
        if part == "..":
            if parts:
                parts.pop()
        else:
            parts.append(part)
    return Path(anchor, *parts) if anchor else Path(*parts)


def scan_rust_boundary_violations(
    source: str,
    rs_path: Path,
    room_dir: Path,
    root: Path,
    rel_to_id: dict[str, str],
    own_rid: str,
    is_ports: bool,
    allowed_child_rids: set[str],
) -> list[str]:
    """词法级扫描越界 `#[path]`、`#[cfg_attr(..., path = ...)]` 与 `include!` / `include_str!` / `include_bytes!`。"""
    if "path" not in source and "include" not in source:
        return []
    toks = tokenize_rust(source)
    violations: list[str] = []
    room_norm = _normalize_path(room_dir.resolve())
    root_norm = _normalize_path(root.resolve())
    rel_src = rs_path.relative_to(root).as_posix()

    def owner_of(target: Path) -> str | None:
        try:
            parts = target.relative_to(root_norm).parts
        except ValueError:
            return None
        for k in range(len(parts), 0, -1):
            cand = "/".join(parts[:k])
            if cand in rel_to_id:
                return rel_to_id[cand]
        return None

    i = 0
    n = len(toks)
    while i < n:
        t = toks[i]
        # 1. #[path = "..."] 与 #[cfg_attr(..., path = "...")]
        if t.kind == "PUNCT" and t.val == "#":
            j = i + 1
            if j < n and toks[j].kind == "PUNCT" and toks[j].val == "!":
                j += 1
            if j < n and toks[j].kind == "PUNCT" and toks[j].val == "[":
                rb = _match_bracket(toks, j)
                inner = toks[j + 1 : rb]
                if inner and inner[0].kind == "IDENT" and inner[0].val == "path":
                    str_tok = next((x for x in inner[1:] if x.kind == "STR"), None)
                    if str_tok is None:
                        violations.append(f"{rel_src}:{t.line} 使用了非常量 #[path]")
                    else:
                        target = _normalize_path(rs_path.parent.resolve() / _unescape_rust_str(str_tok.val))
                        target_rid = owner_of(target)
                        if not target.is_relative_to(room_norm) or (target_rid and target_rid != own_rid):
                            violations.append(
                                f"{rel_src}:{t.line} 越界 #[path = \"{str_tok.val}\"] 指向其他房间"
                            )
                        elif not is_ports and not target.is_relative_to(_normalize_path((room_dir / "code").resolve())):
                            violations.append(
                                f"{rel_src}:{t.line} code/ 内的 #[path = \"{str_tok.val}\"] 不能指向 code/ 以外"
                            )
                elif inner and inner[0].kind == "IDENT" and inner[0].val == "cfg_attr":
                    for k in range(1, len(inner) - 1):
                        if inner[k].kind == "IDENT" and inner[k].val == "path" and inner[k + 1].val == "=":
                            violations.append(
                                f"{rel_src}:{t.line} 禁止使用 #[cfg_attr(..., path = ...)] 绕过房间边界"
                            )
                            break
                i = rb + 1
                continue

        # 2. include! / include_str! / include_bytes!
        if (
            t.kind == "IDENT"
            and t.val in {"include", "include_str", "include_bytes"}
            and i + 2 < n
            and toks[i + 1].kind == "PUNCT"
            and toks[i + 1].val == "!"
            and toks[i + 2].kind == "PUNCT"
            and toks[i + 2].val in ("(", "[", "{")
        ):
            rb = _match_bracket(toks, i + 2)
            arg_toks = toks[i + 3 : rb]
            if len(arg_toks) == 1 and arg_toks[0].kind == "STR":
                raw_path = _unescape_rust_str(arg_toks[0].val)
                target = _normalize_path(rs_path.parent.resolve() / raw_path)
                target_rid = owner_of(target)
                # 允许：本房内、非房间共享资源目录（如 schema/）、以及 ports/ 嵌入自己声明的子房前端资产
                if target_rid and target_rid != own_rid:
                    if not (is_ports and target_rid in allowed_child_rids and target.is_relative_to(room_norm)):
                        violations.append(
                            f"{rel_src}:{t.line} 越界 {t.val}!(\"{raw_path}\") 指向其他房间 [{target_rid}]"
                        )
            elif any(x.kind == "STR" and x.val == "OUT_DIR" for x in arg_toks):
                pass
            else:
                violations.append(
                    f"{rel_src}:{t.line} {t.val}! 只能使用字面量路径或 concat!(env!(\"OUT_DIR\"), ...)"
                )
            i += 1
            continue
        i += 1
    return violations


def _is_bare_pub(toks: list[Tok], idx: int) -> bool:
    """区分真正的对外 `pub` 与 `pub(crate)` / `pub(super)` / `pub(in ...)`。"""
    if toks[idx].kind != "IDENT" or toks[idx].val != "pub":
        return False
    return not (idx + 1 < len(toks) and toks[idx + 1].kind == "PUNCT" and toks[idx + 1].val == "(")


def _skip_attrs_at(toks: list[Tok], i: int) -> tuple[int, bool]:
    """跳过位置 i 起连续的 #[...] 属性，返回 (属性后下标, 是否含 #[macro_export])。"""
    n = len(toks)
    macro_export = False
    while i < n and toks[i].kind == "PUNCT" and toks[i].val == "#":
        if i + 1 < n and toks[i + 1].kind == "PUNCT" and toks[i + 1].val == "[":
            rb = _match_bracket(toks, i + 1)
            inner = toks[i + 2 : rb]
            if inner and inner[0].kind == "IDENT" and inner[0].val == "macro_export":
                macro_export = True
            i = rb + 1
        elif i + 2 < n and toks[i + 1].val == "!" and toks[i + 2].val == "[":
            i = _match_bracket(toks, i + 2) + 1
        else:
            break
    return i, macro_export


def _extract_use_names(use_toks: list[Tok]) -> tuple[list[str], list[str], bool]:
    """从 `pub use ...;` 的内部 token 中提取 (对外导出名列表, 原始符号名列表, 是否含 glob *)。"""
    exported: list[str] = []
    sources: list[str] = []
    has_glob = False

    def parse_tree(sub: list[Tok]) -> None:
        nonlocal has_glob
        if not sub:
            return
        # 顶层逗号拆分
        depth = 0
        start = 0
        chunks: list[list[Tok]] = []
        for idx, tk in enumerate(sub):
            if tk.kind == "PUNCT" and tk.val == "{":
                depth += 1
            elif tk.kind == "PUNCT" and tk.val == "}":
                depth -= 1
            elif depth == 0 and tk.kind == "PUNCT" and tk.val == ",":
                chunks.append(sub[start:idx])
                start = idx + 1
        chunks.append(sub[start:])
        if len(chunks) > 1:
            for ch in chunks:
                parse_tree(ch)
            return
        # 单个路径或路径::{group}
        for idx, tk in enumerate(sub):
            if tk.kind == "PUNCT" and tk.val == "{":
                rb = _match_bracket(sub, idx)
                parse_tree(sub[idx + 1 : rb])
                return
        if sub[-1].kind == "PUNCT" and sub[-1].val == "*":
            has_glob = True
            return
        if len(sub) >= 3 and sub[-2].kind == "IDENT" and sub[-2].val == "as" and sub[-1].kind == "IDENT":
            exported.append(sub[-1].val)
            if sub[-3].kind == "IDENT" and sub[-3].val != "self":
                sources.append(sub[-3].val)
            return
        if sub[-1].kind == "IDENT" and sub[-1].val != "self":
            exported.append(sub[-1].val)
            sources.append(sub[-1].val)

    parse_tree(use_toks)
    return exported, sources, has_glob


def _render_struct_pub_fields(toks: list[Tok], lb: int, rb: int) -> str:
    """只保留 struct { ... } 里的 pub 字段签名，隐藏私有字段。"""
    body = toks[lb + 1 : rb]
    fields: list[str] = []
    depth = 0
    start = 0
    for idx, tk in enumerate(body):
        if tk.kind == "PUNCT" and tk.val in ("{", "(", "[", "<"):
            depth += 1
        elif tk.kind == "PUNCT" and tk.val in ("}", ")", "]", ">"):
            depth = max(0, depth - 1)
        elif depth == 0 and tk.kind == "PUNCT" and tk.val == ",":
            seg = body[start:idx]
            start = idx + 1
            p_idx, _ = _skip_attrs_at(seg, 0)
            if p_idx < len(seg) and _is_bare_pub(seg, p_idx):
                fields.append(" ".join(x.val for x in seg[p_idx:]))
    if start < len(body):
        seg = body[start:]
        p_idx, _ = _skip_attrs_at(seg, 0)
        if p_idx < len(seg) and _is_bare_pub(seg, p_idx):
            fields.append(" ".join(x.val for x in seg[p_idx:]))
    return "{ " + ", ".join(fields) + " }"


def _extract_top_level_surface(
    source: str,
) -> tuple[dict[str, list[str]], list[tuple[str | None, str | None, list[str]]], list[str], list[str], list[str], bool]:
    """提取单个 Rust 文件的对外接口签名条目（剥离函数体、私有成员、#[cfg(test)] 与文档注释）。

    返回：
    - named_sigs: {符号名: [规范化签名串]}
    - impl_sigs: [(self_ty_ident, trait_ident_or_None, [公开方法/常量签名串])]
    - pub_uses: [规范化 `pub use ...` 串]
    - exported_names: 本文件直接 `pub` 声明或 `pub use` 导出的符号名
    - reexport_sources: `pub use` 指向的内部源符号名
    - has_glob_reexport: 是否存在 `pub use ...::*`
    """
    toks = strip_cfg_test_items(tokenize_rust(source))
    named: dict[str, list[str]] = {}
    impls: list[tuple[str | None, str | None, list[str]]] = []
    pub_uses: list[str] = []
    exported_names: list[str] = []
    reexport_sources: list[str] = []
    has_glob = False

    def add_named(name: str, sig: str) -> None:
        named.setdefault(name, []).append(sig)

    i = 0
    n = len(toks)
    while i < n:
        i, is_macro_export = _skip_attrs_at(toks, i)
        if i >= n:
            break

        # 处理顶层 impl 块
        if toks[i].kind == "IDENT" and toks[i].val == "unsafe" and i + 1 < n and toks[i + 1].val == "impl":
            i += 1
        if toks[i].kind == "IDENT" and toks[i].val == "impl":
            # 找到匹配 '{'
            k = i + 1
            while k < n and not (toks[k].kind == "PUNCT" and toks[k].val == "{"):
                if toks[k].kind == "PUNCT" and toks[k].val in ("(", "["):
                    k = _match_bracket(toks, k) + 1
                else:
                    k += 1
            if k >= n:
                break
            rb = _match_bracket(toks, k)
            header = toks[i:k]
            # 识别 `impl ... Trait for Type` vs `impl ... Type`
            for_pos = None
            angle = 0
            for hi, ht in enumerate(header):
                if ht.val == "<":
                    angle += 1
                elif ht.val == ">":
                    angle = max(0, angle - 1)
                elif angle == 0 and ht.kind == "IDENT" and ht.val == "for":
                    for_pos = hi
                    break
            where_pos = next((hi for hi, ht in enumerate(header) if ht.kind == "IDENT" and ht.val == "where"), len(header))

            def last_type_ident(seq: list[Tok]) -> str | None:
                ang = 0
                cand = None
                for x in seq:
                    if x.val == "<":
                        ang += 1
                    elif x.val == ">":
                        ang = max(0, ang - 1)
                    elif ang == 0 and x.kind == "IDENT" and x.val not in ("impl", "unsafe", "dyn", "mut"):
                        cand = x.val
                return cand

            head_str = " ".join(x.val for x in header)
            if for_pos is not None:
                tr_id = last_type_ident(header[1:for_pos])
                ty_id = last_type_ident(header[for_pos + 1 : where_pos])
                impls.append((ty_id, tr_id, [head_str]))
            else:
                ty_id = last_type_ident(header[1:where_pos])
                methods: list[str] = []
                mi = k + 1
                while mi < rb:
                    mi, _ = _skip_attrs_at(toks, mi)
                    if mi >= rb:
                        break
                    if _is_bare_pub(toks, mi):
                        mj = mi + 1
                        while mj < rb and toks[mj].kind == "IDENT" and toks[mj].val in ("async", "const", "unsafe", "extern"):
                            mj += 1
                        if mj < rb and toks[mj].kind == "IDENT" and toks[mj].val == "fn":
                            end_sig = mj + 1
                            while end_sig < rb and toks[end_sig].val not in ("{", ";"):
                                if toks[end_sig].val in ("(", "["):
                                    end_sig = _match_bracket(toks, end_sig) + 1
                                else:
                                    end_sig += 1
                            methods.append(f"{head_str} :: " + " ".join(x.val for x in toks[mi:end_sig]))
                            mi = (_match_bracket(toks, end_sig) + 1) if (end_sig < rb and toks[end_sig].val == "{") else (end_sig + 1)
                            continue
                        if mj < rb and toks[mj].kind == "IDENT" and toks[mj].val == "const":
                            end_c = mj + 1
                            while end_c < rb and toks[end_c].val not in ("=", ";"):
                                end_c += 1
                            methods.append(f"{head_str} :: " + " ".join(x.val for x in toks[mi:end_c]))
                            while end_c < rb and toks[end_c].val != ";":
                                if toks[end_c].val in ("{", "(", "["):
                                    end_c = _match_bracket(toks, end_c) + 1
                                else:
                                    end_c += 1
                            mi = end_c + 1
                            continue
                    # 跳过私有 impl 项
                    while mi < rb:
                        if toks[mi].val == ";":
                            mi += 1
                            break
                        if toks[mi].val == "{":
                            mi = _match_bracket(toks, mi) + 1
                            break
                        if toks[mi].val in ("(", "["):
                            mi = _match_bracket(toks, mi) + 1
                            continue
                        mi += 1
                if methods:
                    impls.append((ty_id, None, methods))
            i = rb + 1
            continue

        # 处理 #[macro_export] macro_rules! name { ... }
        if is_macro_export and toks[i].kind == "IDENT" and toks[i].val == "macro_rules":
            if i + 3 < n and toks[i + 1].val == "!" and toks[i + 2].kind == "IDENT" and toks[i + 3].val in ("{", "(", "["):
                rb = _match_bracket(toks, i + 3)
                mname = toks[i + 2].val
                exported_names.append(mname)
                add_named(mname, " ".join(x.val for x in toks[i : rb + 1]))
                i = rb + 1
                continue

        # 处理顶层 pub 项
        if _is_bare_pub(toks, i):
            p_start = i
            j = i + 1
            while j < n and toks[j].kind == "IDENT" and toks[j].val in ("async", "const", "unsafe", "extern"):
                if toks[j].val == "extern" and j + 1 < n and toks[j + 1].kind == "STR":
                    j += 2
                    continue
                if toks[j].val == "const" and j + 1 < n and toks[j + 1].val not in ("fn", "unsafe"):
                    break
                j += 1
            if j >= n:
                break
            kw = toks[j].val if toks[j].kind == "IDENT" else ""

            if kw == "use":
                end_u = j + 1
                while end_u < n and toks[end_u].val != ";":
                    if toks[end_u].val == "{":
                        end_u = _match_bracket(toks, end_u) + 1
                    else:
                        end_u += 1
                use_body = toks[j + 1 : end_u]
                pub_uses.append("pub use " + " ".join(x.val for x in use_body))
                ex, srcs, g = _extract_use_names(use_body)
                exported_names.extend(ex)
                reexport_sources.extend(srcs)
                has_glob = has_glob or g
                i = end_u + 1
                continue

            if kw == "fn" and j + 1 < n and toks[j + 1].kind == "IDENT":
                fname = toks[j + 1].val
                end_s = j + 2
                while end_s < n and toks[end_s].val not in ("{", ";"):
                    if toks[end_s].val in ("(", "["):
                        end_s = _match_bracket(toks, end_s) + 1
                    else:
                        end_s += 1
                exported_names.append(fname)
                add_named(fname, " ".join(x.val for x in toks[p_start:end_s]))
                i = (_match_bracket(toks, end_s) + 1) if (end_s < n and toks[end_s].val == "{") else (end_s + 1)
                continue

            if kw == "struct" and j + 1 < n and toks[j + 1].kind == "IDENT":
                sname = toks[j + 1].val
                end_h = j + 2
                while end_h < n and toks[end_h].val not in ("{", "(", ";"):
                    end_h += 1
                exported_names.append(sname)
                if end_h < n and toks[end_h].val == "{":
                    rb = _match_bracket(toks, end_h)
                    sig = " ".join(x.val for x in toks[p_start:end_h]) + " " + _render_struct_pub_fields(toks, end_h, rb)
                    add_named(sname, sig)
                    i = rb + 1
                elif end_h < n and toks[end_h].val == "(":
                    rb = _match_bracket(toks, end_h)
                    # 元组结构体：只保留 pub 位置字段
                    inner = toks[end_h + 1 : rb]
                    tfields = []
                    d = 0
                    st = 0
                    for idx, tk in enumerate(inner):
                        if tk.val in ("(", "[", "<"):
                            d += 1
                        elif tk.val in (")", "]", ">"):
                            d = max(0, d - 1)
                        elif d == 0 and tk.val == ",":
                            seg = inner[st:idx]
                            st = idx + 1
                            pi, _ = _skip_attrs_at(seg, 0)
                            if pi < len(seg) and _is_bare_pub(seg, pi):
                                tfields.append(" ".join(x.val for x in seg[pi:]))
                    if st < len(inner):
                        seg = inner[st:]
                        pi, _ = _skip_attrs_at(seg, 0)
                        if pi < len(seg) and _is_bare_pub(seg, pi):
                            tfields.append(" ".join(x.val for x in seg[pi:]))
                    semi = rb + 1
                    while semi < n and toks[semi].val != ";":
                        semi += 1
                    add_named(sname, " ".join(x.val for x in toks[p_start:end_h]) + " ( " + ", ".join(tfields) + " )")
                    i = semi + 1
                else:
                    add_named(sname, " ".join(x.val for x in toks[p_start:end_h]))
                    i = end_h + 1
                continue

            if kw == "enum" and j + 1 < n and toks[j + 1].kind == "IDENT":
                ename = toks[j + 1].val
                end_h = j + 2
                while end_h < n and toks[end_h].val != "{":
                    end_h += 1
                if end_h < n:
                    rb = _match_bracket(toks, end_h)
                    exported_names.append(ename)
                    add_named(ename, " ".join(x.val for x in toks[p_start : rb + 1]))
                    i = rb + 1
                    continue

            if kw == "trait" and j + 1 < n and toks[j + 1].kind == "IDENT":
                tname = toks[j + 1].val
                end_h = j + 2
                while end_h < n and toks[end_h].val != "{":
                    end_h += 1
                if end_h < n:
                    rb = _match_bracket(toks, end_h)
                    exported_names.append(tname)
                    # 剥掉 trait 内默认方法体，只留方法与关联类型签名
                    parts = [" ".join(x.val for x in toks[p_start:end_h]), "{"]
                    ti = end_h + 1
                    while ti < rb:
                        ti, _ = _skip_attrs_at(toks, ti)
                        if ti >= rb:
                            break
                        ts = ti
                        while ti < rb and toks[ti].val not in ("{", ";"):
                            if toks[ti].val in ("(", "["):
                                ti = _match_bracket(toks, ti) + 1
                            else:
                                ti += 1
                        parts.append(" ".join(x.val for x in toks[ts:ti]) + ";")
                        ti = (_match_bracket(toks, ti) + 1) if (ti < rb and toks[ti].val == "{") else (ti + 1)
                    parts.append("}")
                    add_named(tname, " ".join(parts))
                    i = rb + 1
                    continue

            if kw in ("const", "static", "type") and j + 1 < n and toks[j + 1].kind == "IDENT":
                cname = toks[j + 1].val
                end_c = j + 2
                stop_at = (";",) if kw == "type" else ("=", ";")
                while end_c < n and toks[end_c].val not in stop_at:
                    if toks[end_c].val in ("(", "[", "{"):
                        end_c = _match_bracket(toks, end_c) + 1
                    else:
                        end_c += 1
                exported_names.append(cname)
                add_named(cname, " ".join(x.val for x in toks[p_start:end_c]))
                while end_c < n and toks[end_c].val != ";":
                    if toks[end_c].val in ("{", "(", "["):
                        end_c = _match_bracket(toks, end_c) + 1
                    else:
                        end_c += 1
                i = end_c + 1
                continue

        # 其他顶层非公开条目：整体跳过到 ; 或配对的 }
        while i < n:
            if toks[i].val == ";":
                i += 1
                break
            if toks[i].val == "{":
                i = _match_bracket(toks, i) + 1
                break
            if toks[i].val in ("(", "["):
                i = _match_bracket(toks, i) + 1
                continue
            i += 1

    return named, impls, pub_uses, exported_names, reexport_sources, has_glob


def _extract_js_port_exports(ports_dir: Path) -> list[str]:
    entry_js = ports_dir / "entry.js"
    if not entry_js.is_file():
        return []
    text = entry_js.read_text(encoding="utf-8-sig", errors="ignore")
    m = re.search(r"\bconst\s+port\s*=\s*\{([^}]*)\}", text, re.S)
    if not m:
        return []
    names = re.findall(r"^\s*([A-Za-z_][A-Za-z0-9_]*)\s*(?::|,|$)", m.group(1), re.M)
    return sorted(set(names))


def compute_room_surface(room_dir: Path, meta: dict[str, Any]) -> tuple[list[str], str]:
    """计算一间房的 (公开导出符号列表, 纯对外接口 SHA-256 指纹前 16 位)。

    规则（复刻 ai-room-starter/rust）：
    - 从 ports/*.rs 的公开声明与 `pub use` 出发，追踪签名中引用的本房公开类型及其 pub 方法/trait impl；
    - 忽略函数体、私有字段、私有方法、未导出的 code/ 辅助函数、#[cfg(test)] 与文档注释；
    - 同时把 ports/room.json 声明的连接目标纳入接口指纹（连接变化属于对外契约变化）。
    """
    ports_dir = room_dir / "ports"
    code_dir = room_dir / "code"

    port_rs = sorted(p for p in ports_dir.glob("*.rs") if p.is_file()) if ports_dir.is_dir() else []
    code_rs = sorted(p for p in code_dir.rglob("*.rs") if p.is_file()) if code_dir.is_dir() else []

    conns = sorted({f"{c.get('kind', 'call')}:{c['to']}" for c in meta.get("connections", []) if isinstance(c, dict) and c.get("to")})
    surface_lines: list[str] = [f"conns={','.join(conns)}"]

    if not port_rs:
        # JS 前端房间（如 R5a / R5b）
        js_exports = _extract_js_port_exports(ports_dir)
        surface_lines.append("js_exports=" + ",".join(js_exports))
        digest = hashlib.sha256("\n".join(surface_lines).encode("utf-8")).hexdigest()[:16]
        return js_exports, digest

    all_named: dict[str, list[str]] = {}
    all_impls: list[tuple[str | None, str | None, list[str]]] = []
    exported_order: list[str] = []
    exported_seen: set[str] = set()
    queue: list[str] = []
    has_glob = False

    def merge_named(d: dict[str, list[str]]) -> None:
        for k, v in d.items():
            all_named.setdefault(k, []).extend(v)

    for p in port_rs:
        named, impls, pub_uses, ex_names, re_srcs, g = _extract_top_level_surface(p.read_text(encoding="utf-8-sig"))
        merge_named(named)
        all_impls.extend(impls)
        surface_lines.extend(pub_uses)
        has_glob = has_glob or g
        for nm in ex_names:
            if nm not in exported_seen:
                exported_seen.add(nm)
                exported_order.append(nm)
            queue.append(nm)
        queue.extend(re_srcs)

    for p in code_rs:
        named, impls, _, _, _, _ = _extract_top_level_surface(p.read_text(encoding="utf-8-sig"))
        merge_named(named)
        all_impls.extend(impls)

    if has_glob:
        queue.extend(all_named.keys())

    # 传递闭包：从导出符号出发，收集签名文本与签名中引用的本房类型及 impl
    visited: set[str] = set()
    impl_done = [False] * len(all_impls)
    ident_re = re.compile(r"\b[A-Za-z_][A-Za-z0-9_]*\b")
    while True:
        while queue:
            sym = queue.pop()
            if sym in visited:
                continue
            visited.add(sym)
            for sig in all_named.get(sym, []):
                surface_lines.append(sig)
                for ref in ident_re.findall(sig):
                    if ref in all_named and ref not in visited:
                        queue.append(ref)
        progressed = False
        for idx, (ty_id, tr_id, sigs) in enumerate(all_impls):
            if impl_done[idx]:
                continue
            if (ty_id and ty_id in visited) or (tr_id and tr_id in visited):
                impl_done[idx] = True
                progressed = True
                for sig in sigs:
                    surface_lines.append(sig)
                    for ref in ident_re.findall(sig):
                        if ref in all_named and ref not in visited:
                            queue.append(ref)
        if not progressed and not queue:
            break

    surface_lines.sort()
    digest = hashlib.sha256("\n".join(surface_lines).encode("utf-8")).hexdigest()[:16]
    return exported_order, digest
