use std::process::Command;

fn main() -> std::io::Result<()> {
    let version = build_env("VERSION").unwrap_or_else(dev_version);
    println!("cargo::rustc-env=GROMI_VERSION={version}");
    for name in ["PUSH_RELAY_URL", "GATEWAY_DIAGNOSTICS"] {
        if let Some(value) = build_env(name) {
            println!("cargo::rustc-env=GROMI_{name}={value}");
        }
    }

    embed_info_plist();
    export_android_webrtc()?;
    grow_windows_main_stack();
    embed_windows_identity(&version)?;
    Ok(())
}

const LEGACY_PREFIX: &str = "DISCORDIA_";

/// `GROMI_<name>`, else the name a Discordia build pipeline set.
fn build_env(name: &str) -> Option<String> {
    let new = format!("GROMI_{name}");
    let old = format!("{LEGACY_PREFIX}{name}");
    println!("cargo::rerun-if-env-changed={new}");
    println!("cargo::rerun-if-env-changed={old}");
    [new, old]
        .into_iter()
        .filter_map(|var| std::env::var(var).ok())
        .map(|v| v.trim().to_string())
        .find(|v| !v.is_empty())
}

fn export_android_webrtc() -> std::io::Result<()> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return Ok(());
    }
    for function in ["__android_log_print", "__android_log_write"] {
        println!("cargo::rustc-link-arg=-Wl,--wrap={function}");
    }
    let path = std::env::var("DEP_WEBRTC_SYS_ANDROID_JNI_EXPORTS")
        .map_err(|error| std::io::Error::other(format!("WebRTC JNI metadata missing: {error}")))?;
    println!("cargo::rerun-if-changed={path}");
    let exports = std::fs::read_to_string(path)?;
    if exports.trim().is_empty() {
        return Err(std::io::Error::other("WebRTC JNI exports are empty"));
    }
    let mut global = String::from("{\n  global:\n");
    for symbol in exports.lines() {
        if !symbol.starts_with("Java_livekit_org_webrtc_")
            || !symbol
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err(std::io::Error::other("Invalid WebRTC JNI export"));
        }
        // Java resolves these by name; Rust references cannot retain or export them.
        println!("cargo::rustc-link-arg=-Wl,--undefined={symbol}");
        println!("cargo::rustc-link-arg=-Wl,--export-dynamic-symbol={symbol}");
        global.push_str(&format!("    {symbol};\n"));
    }
    // The native app's core is a cdylib, whose rustc version script hides every
    // symbol it did not name; lld lets a second script's exact names win.
    if std::env::var_os("CARGO_FEATURE_FFI").is_some() {
        global.push_str("};\n");
        let out = std::env::var("OUT_DIR").map_err(std::io::Error::other)?;
        let script = std::path::Path::new(&out).join("webrtc-jni.map");
        std::fs::write(&script, global)?;
        println!(
            "cargo::rustc-link-arg=-Wl,--version-script={}",
            script.display()
        );
    }
    Ok(())
}

fn embed_windows_identity(version: &str) -> std::io::Result<()> {
    println!("cargo::rerun-if-env-changed=DX_RUSTC");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    // dx already links its own icon and VERSIONINFO; adding ours duplicates resource IDs.
    if std::env::var_os("DX_RUSTC").is_some() {
        return Ok(());
    }
    println!("cargo::rerun-if-changed=assets/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icon.ico")
        .set("FileDescription", "Gromi")
        .set("ProductName", "Gromi")
        .set("InternalName", "Gromi")
        .set("OriginalFilename", "Gromi.exe")
        .set("CompanyName", "TehSoTo")
        .set("FileVersion", version)
        .set("ProductVersion", version)
        .compile()
}

/// Windows gives the main thread 1 MB where macOS and Linux give 8, and the UI,
/// the gateway loop and the voice engine all run on it: a debug build joining a
/// call overflowed there and nowhere else. Same 8 MB as the other platforms.
fn grow_windows_main_stack() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => {
            println!("cargo::rustc-link-arg-bins=/STACK:8388608");
            // Optional CUDA must not prevent startup on machines without an NVIDIA driver.
            println!("cargo::rustc-link-arg=/DELAYLOAD:nvcuda.dll");
            println!("cargo::rustc-link-arg=/DELAYLOAD:mfplat.dll");
        }
        Ok("gnu") => println!("cargo::rustc-link-arg-bins=-Wl,--stack,8388608"),
        _ => {}
    }
}

/// macOS reads ATS and the TCC usage strings from the app's `Info.plist`, and a
/// bare `cargo run` has no bundle to carry one: ATS then stays at its default
/// and the webview cannot open the self-hosted `ws://` SFU at all. Linking the
/// file into the binary gives the unbundled build the same keys; a `.app` reads
/// its own copy and ignores this section.
fn embed_info_plist() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") else {
        return;
    };
    let plist = std::path::Path::new(&dir).join("Info.plist");
    println!("cargo::rerun-if-changed={}", plist.display());
    println!(
        "cargo::rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}",
        plist.display()
    );
}

fn dev_version() -> String {
    let pkg = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    match git_short_sha() {
        Some(sha) => format!("{pkg}-dev+{sha}"),
        None => format!("{pkg}-dev"),
    }
}

fn git_short_sha() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let sha = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!sha.is_empty()).then_some(sha)
}
