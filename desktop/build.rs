use serde_json::Value;
use std::{env, fs, path::PathBuf};

fn icon() -> std::io::Result<PathBuf> {
    // 32x32 crisp minimal monochrome studio icon (BMP rows are stored bottom-up)
    let size: u32 = 32;
    let img_bytes = size * size * 4;
    let mask_bytes = size * ((size + 31) / 32) * 4;
    let dib_bytes = img_bytes + mask_bytes;
    let mut bytes = Vec::with_capacity((22 + 40 + dib_bytes) as usize);
    for value in [0_u16, 1, 1] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([size as u8, size as u8, 0, 0]);
    for value in [1_u16, 32] {
        bytes.extend(value.to_le_bytes());
    }
    for value in [40 + dib_bytes, 22, 40, size, size * 2] {
        bytes.extend(value.to_le_bytes());
    }
    for value in [1_u16, 32] {
        bytes.extend(value.to_le_bytes());
    }
    for value in [0_u32, dib_bytes, 0, 0, 0, 0] {
        bytes.extend(value.to_le_bytes());
    }
    for row in 0..size {
        // Flip y so visual coordinates have y=0 at the top
        let y = (size - 1) - row;
        for x in 0..size {
            let rx = (x as i32 - 16).abs();
            let ry = (y as i32 - 16).abs();
            let inside_round = !(rx > 11 && ry > 11 && (rx - 11) * (rx - 11) + (ry - 11) * (ry - 11) > 16);
            if !inside_round {
                bytes.extend([0, 0, 0, 0]);
                continue;
            }
            // Minimal geometric 2-step flow emblem in crisp off-white
            let box_a = (6..=13).contains(&x) && (11..=20).contains(&y);
            let box_a_cut = (8..=11).contains(&x) && (13..=18).contains(&y);
            let box_b = (18..=25).contains(&x) && (11..=20).contains(&y);
            let bridge = (13..=18).contains(&x) && (15..=16).contains(&y);
            let mark = (box_a && !box_a_cut) || box_b || bridge;
            if mark {
                bytes.extend([238, 240, 241, 255]); // BGRA: crisp warm white
            } else {
                bytes.extend([22, 24, 24, 255]); // BGRA: #181816 charcoal
            }
        }
    }
    bytes.resize((22 + 40 + dib_bytes) as usize, 0);
    let path = PathBuf::from(env::var_os("OUT_DIR").expect("desktop.out_dir")).join("relay.ico");
    fs::write(&path, bytes)?;
    Ok(path)
}

fn main() {
    println!("cargo:rerun-if-env-changed=TAURI_CONFIG");
    for path in [
        "build.rs",
        "tauri.conf.json",
        "tauri.author.conf.json",
        "tauri.runtime.conf.json",
        "capabilities/author.json",
        "capabilities/runtime.json",
        "web/dist",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }

    if env::var_os("CARGO_FEATURE_WEB_DEV").is_some()
        && env::var_os("CARGO_FEATURE_AUTHOR").is_none()
        && env::var_os("CARGO_FEATURE_RUNTIME").is_none()
    {
        return;
    }

    let role = match (
        env::var_os("CARGO_FEATURE_AUTHOR").is_some(),
        env::var_os("CARGO_FEATURE_RUNTIME").is_some(),
    ) {
        (true, false) => "author",
        (false, true) => "runtime",
        _ => panic!("desktop.role_invalid: select exactly one feature (author or runtime)"),
    };
    let expected: Value = serde_json::from_slice(
        &fs::read(format!("tauri.{role}.conf.json")).expect("desktop.role_config_missing"),
    )
    .expect("desktop.role_config_invalid");
    let actual: Value = serde_json::from_str(
        &env::var("TAURI_CONFIG").expect("desktop.config_missing: provide role JSON body in TAURI_CONFIG"),
    )
    .expect("desktop.config_invalid: expected JSON body");
    assert_eq!(actual, expected, "desktop.role_config_mismatch");

    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&[
            "desktop_request",
            "sync_window_theme",
            "open_external_path",
            "read_local_text_file",
        ]))
        .windows_attributes(
            tauri_build::WindowsAttributes::new().window_icon_path(icon().expect("desktop.icon")),
        );
    tauri_build::try_build(attributes).expect("desktop.build_failed");
}
