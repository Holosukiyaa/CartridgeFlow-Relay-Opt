//! 运行台缩略图降采样缓存：
//! 将 2K/4K 原始截图在后台线程安全缩放到卡片实际显示尺寸并落盘缓存（FNV-1a 指纹 + mtime 自动失效），
//! 避免大厅房间封面与近期成品墙一次性将数十张 4K 原图解码进常驻内存/显存；
//! 点开大图灯箱（ImageLightbox）时仍直读原图，兼顾清晰度与低内存占用。

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{GenericImageView, Rgb, RgbImage};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 默认缩略图磁盘缓存目录（位于系统临时目录，不污染业务仓库）。
pub fn default_thumb_cache_dir() -> PathBuf {
    std::env::temp_dir().join("cf-relay-native-thumbs")
}

/// 生成确定性缩略图缓存文件名（基于路径、文件大小、修改时间与目标最大边长）。
pub fn thumb_cache_key_filename(src: &Path, len: u64, mtime_secs: u64, max_edge: u32) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
    };
    mix(src.to_string_lossy().as_bytes());
    mix(&len.to_le_bytes());
    mix(&mtime_secs.to_le_bytes());
    mix(&max_edge.to_le_bytes());
    format!("{hash:016x}_{max_edge}.jpg")
}

/// 零解码快速探测磁盘缓存命中：若缩略图已存在或原图本身已经小于目标边长，直接返回路径。
pub fn try_existing_thumb_fast(src: &Path, cache_dir: &Path, max_edge: u32) -> Option<PathBuf> {
    let meta = std::fs::metadata(src).ok()?;
    if !meta.is_file() {
        return None;
    }
    let len = meta.len();
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let fname = thumb_cache_key_filename(src, len, mtime_secs, max_edge);
    let cached = cache_dir.join(fname);
    if cached.is_file() {
        return Some(cached);
    }
    if let Ok((w, h)) = image::image_dimensions(src) {
        if w <= max_edge && h <= max_edge {
            return Some(src.to_path_buf());
        }
    }
    None
}

/// 生成或复用降采样缩略图文件（在后台线程执行，绝不阻塞 UI 线程）。
/// - 透明 PNG 自动与浅灰底 `#F5F6F8` 混合，避免转 JPEG 出现黑底；
/// - 写入临时文件后原子 rename，防止并发读到半截文件。
pub fn ensure_thumbnail_file(src: &Path, cache_dir: &Path, max_edge: u32) -> Option<PathBuf> {
    if let Some(hit) = try_existing_thumb_fast(src, cache_dir, max_edge) {
        return Some(hit);
    }
    let meta = std::fs::metadata(src).ok()?;
    if !meta.is_file() {
        return None;
    }
    let len = meta.len();
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = std::fs::create_dir_all(cache_dir);
    let fname = thumb_cache_key_filename(src, len, mtime_secs, max_edge);
    let target = cache_dir.join(&fname);
    if target.is_file() {
        return Some(target);
    }

    let dyn_img = image::open(src).ok()?;
    let (w, h) = dyn_img.dimensions();
    if w <= max_edge && h <= max_edge {
        return Some(src.to_path_buf());
    }

    let resized = dyn_img.resize(max_edge, max_edge, FilterType::Triangle);
    let rgba = resized.to_rgba8();
    let (rw, rh) = rgba.dimensions();
    let mut rgb = RgbImage::new(rw, rh);
    for (x, y, px) in rgba.enumerate_pixels() {
        let [r, g, b, a] = px.0;
        let out = if a == 255 {
            Rgb([r, g, b])
        } else {
            let af = a as u16;
            let inv = 255u16 - af;
            let blend = |fg: u8, bg: u8| -> u8 { ((fg as u16 * af + bg as u16 * inv) / 255) as u8 };
            Rgb([blend(r, 245), blend(g, 246), blend(b, 248)])
        };
        rgb.put_pixel(x, y, out);
    }

    let tmp = cache_dir.join(format!("{fname}.{}.tmp", std::process::id()));
    let mut buf = Vec::with_capacity((rw * rh / 4) as usize);
    let mut enc = JpegEncoder::new_with_quality(&mut buf, 85);
    enc.encode(rgb.as_raw(), rw, rh, image::ExtendedColorType::Rgb8)
        .ok()?;
    std::fs::write(&tmp, &buf).ok()?;
    if std::fs::rename(&tmp, &target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        if target.is_file() {
            return Some(target);
        }
        return None;
    }
    Some(target)
}
