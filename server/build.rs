use std::env;
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

// Versions before 1.13.6 discard LAN candidates with an explicit node_ip.
const DEFAULT_VERSION: &str = "1.13.9";

const DIGEST_NAME: &str = "livekit-server.sha";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=LIVEKIT_BUNDLE_VERSION");
    println!("cargo:rerun-if-env-changed=LIVEKIT_BUNDLE_SKIP");
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let target_os = env::var("CARGO_CFG_TARGET_OS")?;
    let bin_name = if target_os == "windows" {
        "livekit-server.exe"
    } else {
        "livekit-server"
    };
    let bin_path = out_dir.join(bin_name);
    ensure_binary(&out_dir, &target_os, &bin_path);
    let bytes = fs::read(&bin_path)?;
    fs::write(out_dir.join(DIGEST_NAME), short_digest(&bytes))?;
    use sha2::{Digest, Sha256};
    fs::write(
        out_dir.join("livekit-server.sha256"),
        Sha256::digest(&bytes),
    )?;
    fs::write(out_dir.join("livekit-server.size"), bytes.len().to_string())?;
    let compressed = if bytes.is_empty() {
        Vec::new()
    } else {
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
        encoder.write_all(&bytes)?;
        encoder.finish()?
    };
    fs::write(out_dir.join("livekit-server.gz"), compressed)?;
    Ok(())
}

fn short_digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn ensure_binary(out_dir: &Path, target_os: &str, bin_path: &Path) {
    if env::var("LIVEKIT_BUNDLE_SKIP").is_ok() {
        println!(
            "cargo:warning=LIVEKIT_BUNDLE_SKIP set — self-host voice will not work in this build"
        );
        fs::write(bin_path, b"").unwrap();
        return;
    }

    let version = env::var("LIVEKIT_BUNDLE_VERSION").unwrap_or_else(|_| DEFAULT_VERSION.into());
    let version_path = out_dir.join("livekit-bundle.version");
    if fs::read_to_string(&version_path).ok().as_deref() == Some(version.as_str())
        && bin_path.exists()
        && fs::metadata(bin_path).map(|m| m.len() > 0).unwrap_or(false)
    {
        return;
    }

    // A failed replacement must not leave its bytes certified as the old version.
    if version_path.exists() {
        fs::remove_file(&version_path).expect("invalidate bundled LiveKit version");
    }

    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let result = shared_binary(out_dir, target_os, &target_arch, &version, bin_path);

    if let Err(e) = result {
        panic!(
            "livekit bundle failed: {e}\n\
             Self-host voice needs this binary, so the build stops here rather \
             than producing one that silently cannot host voice.\n\
             Set LIVEKIT_BUNDLE_SKIP=1 to build without it on purpose."
        );
    }

    #[cfg(unix)]
    if bin_path.exists() {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(bin_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(bin_path, perms).unwrap();
    }
    fs::write(version_path, version).expect("record bundled LiveKit version");
}

/// One copy per version under `target/`, shared by every build of this crate: each new
/// fingerprint gets its own OUT_DIR, and a CI job cloning livekit once per step got refused.
fn shared_dir(out_dir: &Path, target_os: &str, target_arch: &str, version: &str) -> PathBuf {
    let build = out_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"));
    let root = build
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map_or_else(|| out_dir.to_path_buf(), Path::to_path_buf);
    root.join("livekit-bundle")
        .join(format!("v{version}-{target_os}-{target_arch}"))
}

fn shared_binary(
    out_dir: &Path,
    target_os: &str,
    target_arch: &str,
    version: &str,
    bin_path: &Path,
) -> Result<(), String> {
    let shared = shared_dir(out_dir, target_os, target_arch, version);
    let file_name = bin_path.file_name().ok_or("binary has no file name")?;
    let cached = shared.join(file_name);
    let usable = |path: &Path| fs::metadata(path).is_ok_and(|m| m.len() > 0);
    if !usable(&cached) {
        fs::create_dir_all(&shared).map_err(|e| format!("create {}: {e}", shared.display()))?;
        // Built under a name of its own and renamed, so a parallel build never reads half a binary.
        let partial = shared.join(format!(
            "{}.{}.partial",
            file_name.to_string_lossy(),
            std::process::id()
        ));
        let made = match target_os {
            "macos" => build_from_source(&shared, version, &partial),
            _ => download_release(target_os, target_arch, version, &partial),
        };
        if let Err(e) = made {
            let _ = fs::remove_file(&partial);
            return Err(e);
        }
        if !usable(&cached) {
            fs::rename(&partial, &cached).map_err(|e| format!("keep the bundle: {e}"))?;
        } else {
            let _ = fs::remove_file(&partial);
        }
    }
    fs::copy(&cached, bin_path).map_err(|e| format!("copy the bundle: {e}"))?;
    Ok(())
}

fn download_release(
    target_os: &str,
    target_arch: &str,
    version: &str,
    bin_path: &Path,
) -> Result<(), String> {
    let (platform_str, archive_ext) = match (target_os, target_arch) {
        ("linux", "x86_64") => ("linux_amd64", "tar.gz"),
        ("linux", "aarch64") => ("linux_arm64", "tar.gz"),
        ("linux", "arm") => ("linux_armv7", "tar.gz"),
        ("windows", "x86_64") => ("windows_amd64", "zip"),
        ("windows", "aarch64") => ("windows_arm64", "zip"),
        _ => return Err(format!("no prebuilt for {target_os}/{target_arch}")),
    };

    let url = format!(
        "https://github.com/livekit/livekit/releases/download/v{version}/livekit_{version}_{platform_str}.{archive_ext}"
    );
    println!("cargo:warning=downloading {url}");

    let bytes = download_bytes(&url)?;
    let binary = match archive_ext {
        "tar.gz" => extract_tar_gz(&bytes, "livekit-server")?,
        "zip" => extract_zip(&bytes, "livekit-server.exe")?,
        _ => unreachable!(),
    };
    fs::write(bin_path, &binary).map_err(|e| format!("write: {e}"))?;
    Ok(())
}

fn download_bytes(url: &str) -> Result<Vec<u8>, String> {
    let response = ureq::get(url).call().map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    Ok(body)
}

fn extract_tar_gz(bytes: &[u8], target: &str) -> Result<Vec<u8>, String> {
    let decoder = flate2::read::GzDecoder::new(Cursor::new(bytes));
    let mut archive = tar::Archive::new(decoder);
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.to_path_buf();
        if path.file_name().and_then(|n| n.to_str()) == Some(target) {
            let mut buf = Vec::new();
            entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            return Ok(buf);
        }
    }
    Err(format!("{target} not found in tar archive"))
}

fn extract_zip(bytes: &[u8], target: &str) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        if file.name().is_ok_and(|name| name.ends_with(target)) {
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            return Ok(buf);
        }
    }
    Err(format!("{target} not found in zip archive"))
}

fn build_from_source(shared: &Path, version: &str, bin_path: &Path) -> Result<(), String> {
    let go = find_executable("go").ok_or_else(|| {
        "go not found in PATH or common install dirs. `brew install go`, or set LIVEKIT_BUNDLE_SKIP=1 to skip voice bundling.".to_string()
    })?;
    // Keyed by version: an existing tree is reused as-is, so a bump must not find the old one.
    let src_dir = shared.join(format!("livekit-src-{version}"));
    // A cache that keeps `target/` can keep this directory and prune what is in it.
    let complete = src_dir.join("go.mod").is_file() && src_dir.join("cmd/server").is_dir();
    if !complete {
        let _ = fs::remove_dir_all(&src_dir);
        println!("cargo:warning=downloading livekit v{version} source (one-time)");
        download_source(version, &src_dir)?;
    }

    println!("cargo:warning=building livekit-server from source (~2-3 min one-time)");
    let status = Command::new(&go)
        .current_dir(&src_dir)
        // The tree has no .git of its own; stamping would read the enclosing repository's.
        .args(["build", "-buildvcs=false", "-ldflags", "-s -w", "-o"])
        .arg(bin_path)
        .arg("./cmd/server")
        .status()
        .map_err(|e| format!("go build: {e}"))?;
    if !status.success() {
        return Err("go build failed (see output above)".into());
    }
    if !bin_path.exists() {
        return Err("go build succeeded but produced no binary".into());
    }
    Ok(())
}

/// The tag's source tarball over HTTPS, as the other platforms download a release: a macOS
/// runner's anonymous `git clone` was refused again and again, while downloads never were.
fn download_source(version: &str, src_dir: &Path) -> Result<(), String> {
    let url = format!("https://github.com/livekit/livekit/archive/refs/tags/v{version}.tar.gz");
    let mut name = src_dir
        .file_name()
        .ok_or("source has no name")?
        .to_os_string();
    name.push(format!(".partial-{}", std::process::id()));
    let partial = src_dir.with_file_name(name);
    let mut last = String::new();
    for pause in [0u64, 10, 30] {
        if pause > 0 {
            println!("cargo:warning=livekit source download failed ({last}); retrying in {pause}s");
            std::thread::sleep(std::time::Duration::from_secs(pause));
        }
        let _ = fs::remove_dir_all(&partial);
        match download_bytes(&url).and_then(|bytes| unpack_tree(&bytes, &partial)) {
            Ok(()) => {
                if fs::rename(&partial, src_dir).is_err() && !src_dir.exists() {
                    return Err("could not keep the livekit source".into());
                }
                let _ = fs::remove_dir_all(&partial);
                return Ok(());
            }
            Err(e) => last = e,
        }
    }
    let _ = fs::remove_dir_all(&partial);
    Err(format!(
        "livekit v{version} source download failed after 3 attempts: {last}"
    ))
}

/// Every entry under the archive's one top directory, which is dropped; nothing may climb out.
fn unpack_tree(bytes: &[u8], dest: &Path) -> Result<(), String> {
    use std::path::Component;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(Cursor::new(bytes)));
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        let mut parts = path.components();
        parts.next();
        let inner: PathBuf = parts.collect();
        if inner.as_os_str().is_empty() {
            continue;
        }
        if inner
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(format!(
                "unsafe path in the source archive: {}",
                path.display()
            ));
        }
        let target = dest.join(&inner);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        entry
            .unpack(&target)
            .map_err(|e| format!("unpack {}: {e}", inner.display()))?;
    }
    if !dest.join("go.mod").is_file() {
        return Err("the source archive has no go.mod".into());
    }
    Ok(())
}

fn find_executable(name: &str) -> Option<PathBuf> {
    if Command::new(name).arg("--version").output().is_ok() {
        return Some(PathBuf::from(name));
    }
    if Command::new(name).arg("version").output().is_ok() {
        return Some(PathBuf::from(name));
    }

    let mut candidates: Vec<PathBuf> = vec![
        PathBuf::from("/opt/homebrew/bin").join(name),
        PathBuf::from("/usr/local/bin").join(name),
        PathBuf::from("/usr/bin").join(name),
        PathBuf::from("/usr/local/go/bin").join(name),
    ];
    if let Ok(home) = env::var("HOME") {
        candidates.push(PathBuf::from(&home).join("go/bin").join(name));
        candidates.push(PathBuf::from(&home).join(".cargo/bin").join(name));
    }
    candidates.into_iter().find(|p| p.exists() && p.is_file())
}
