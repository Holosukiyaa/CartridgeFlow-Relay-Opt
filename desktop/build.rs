use serde_json::Value;
use std::{env, fs, path::PathBuf};

fn icon() -> std::io::Result<PathBuf> {
    let mut bytes = Vec::new();
    for value in [0_u16, 1, 1] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend([16, 16, 0, 0]);
    for value in [1_u16, 32] {
        bytes.extend(value.to_le_bytes());
    }
    for value in [1128_u32, 22, 40, 16, 32] {
        bytes.extend(value.to_le_bytes());
    }
    for value in [1_u16, 32] {
        bytes.extend(value.to_le_bytes());
    }
    for value in [0_u32, 1024, 0, 0, 0, 0] {
        bytes.extend(value.to_le_bytes());
    }
    for y in 0..16 {
        for x in 0..16 {
            let cross = ((7..9).contains(&x) && (3..13).contains(&y))
                || ((3..13).contains(&x) && (7..9).contains(&y));
            bytes.extend(if cross {
                [255, 255, 255, 255]
            } else {
                [213, 95, 76, 255] // BGRA: #4c5fd5 indigo
            });
        }
    }
    bytes.resize(1150, 0);
    let path = PathBuf::from(env::var_os("OUT_DIR").expect("desktop.out_dir")).join("relay.ico");
    fs::write(&path, bytes)?;
    Ok(path)
}

fn sync_room_ui_assets() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir.parent().unwrap();
    let ui_dir = manifest_dir.join("ui");
    fs::create_dir_all(&ui_dir).expect("create desktop/ui");

    let sources = [
        (
            repo_root.join("runtime/client_desk/code/ui/runtime.html"),
            ui_dir.join("runtime.html"),
        ),
        (
            repo_root.join("runtime/client_desk/code/ui/common.css"),
            ui_dir.join("common.css"),
        ),
        (
            repo_root.join("runtime/client_desk/code/ui/runtime_icons.js"),
            ui_dir.join("runtime_icons.js"),
        ),
        (
            repo_root.join("runtime/client_desk/single_run_ui/code/impl.js"),
            ui_dir.join("runtime_single_impl.js"),
        ),
        (
            repo_root.join("runtime/client_desk/single_run_ui/ports/entry.js"),
            ui_dir.join("runtime_single.js"),
        ),
        (
            repo_root.join("runtime/client_desk/instances_ui/code/impl.js"),
            ui_dir.join("runtime_instances_impl.js"),
        ),
        (
            repo_root.join("runtime/client_desk/instances_ui/ports/entry.js"),
            ui_dir.join("runtime_instances.js"),
        ),
        (
            repo_root.join("runtime/client_desk/ports/ui_entry.js"),
            ui_dir.join("runtime.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/code/author.html"),
            ui_dir.join("author.html"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/code/author.css"),
            ui_dir.join("author.css"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/code/icons.js"),
            ui_dir.join("author_icons.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/canvas/code/impl.js"),
            ui_dir.join("author_canvas_impl.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/canvas/ports/entry.js"),
            ui_dir.join("author_canvas.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/inspector/code/impl.js"),
            ui_dir.join("author_inspector_impl.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/inspector/ports/entry.js"),
            ui_dir.join("author_inspector.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/test_dock/code/impl.js"),
            ui_dir.join("author_test_dock_impl.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/test_dock/ports/entry.js"),
            ui_dir.join("author_test_dock.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/modals/code/impl.js"),
            ui_dir.join("author_modals_impl.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/modals/ports/entry.js"),
            ui_dir.join("author_modals.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/steward_hub/code/impl.js"),
            ui_dir.join("author_steward_hub_impl.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/steward_hub/ports/entry.js"),
            ui_dir.join("author_steward_hub.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/code/impl.js"),
            ui_dir.join("author_shell_impl.js"),
        ),
        (
            repo_root.join("studio/author_desk/author_ui/ports/entry.js"),
            ui_dir.join("author.js"),
        ),
    ];
    for (src, dst) in sources {
        println!("cargo:rerun-if-changed={}", src.display());
        let data = fs::read(&src).unwrap_or_else(|e| panic!("missing room ui asset {}: {e}", src.display()));
        let need_write = fs::read(&dst).map(|old| old != data).unwrap_or(true);
        if need_write {
            fs::write(&dst, data).expect("sync room ui asset");
        }
    }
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
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    sync_room_ui_assets();

    let role = match (
        env::var_os("CARGO_FEATURE_AUTHOR").is_some(),
        env::var_os("CARGO_FEATURE_RUNTIME").is_some(),
    ) {
        (true, false) => "author",
        (false, true) => "runtime",
        _ => panic!("desktop.role_invalid: select exactly one role"),
    };
    let expected: Value = serde_json::from_slice(
        &fs::read(format!("tauri.{role}.conf.json")).expect("desktop.role_config_missing"),
    )
    .expect("desktop.role_config_invalid");
    let actual: Value = serde_json::from_str(
        &env::var("TAURI_CONFIG").expect("desktop.config_missing: provide role JSON body"),
    )
    .expect("desktop.config_invalid: expected JSON body");
    assert_eq!(actual, expected, "desktop.role_config_mismatch");
    let attributes = tauri_build::Attributes::new()
        .app_manifest(tauri_build::AppManifest::new().commands(&["desktop_request"]))
        .windows_attributes(
            tauri_build::WindowsAttributes::new().window_icon_path(icon().expect("desktop.icon")),
        );
    tauri_build::try_build(attributes).expect("desktop.build_failed");
}
