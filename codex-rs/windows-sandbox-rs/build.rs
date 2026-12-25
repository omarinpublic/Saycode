use std::env;
use std::path::PathBuf;
use std::process::Command;

const SETUP_BIN: &str = "codex-windows-sandbox-setup";
const SETUP_MANIFEST: &str = "codex-windows-sandbox-setup.manifest";
const FENCE_PIPES: &str = "saycode/fence_pipes.rs";

fn main() -> Result<(), String> {
    println!("cargo:rerun-if-changed={SETUP_MANIFEST}");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return Ok(());
    }
    compile_fence_pipes()?;

    let manifest_dir = env::var_os("CARGO_MANIFEST_DIR")
        .ok_or_else(|| "CARGO_MANIFEST_DIR should be set for build scripts".to_string())?;
    let manifest_path = PathBuf::from(manifest_dir).join(SETUP_MANIFEST);
    let manifest_path = manifest_path.display();

    // Keep this scoped to the setup helper so Codex binaries that link the
    // library do not inherit any resource metadata from this package.
    match (
        env::var("CARGO_CFG_TARGET_ENV").as_deref(),
        env::var("CARGO_CFG_TARGET_ABI").as_deref(),
    ) {
        (Ok("msvc"), _) => {
            println!("cargo:rustc-link-arg-bin={SETUP_BIN}=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg-bin={SETUP_BIN}=/MANIFESTINPUT:{manifest_path}");
        }
        (Ok("gnu"), Ok("llvm")) => {
            println!("cargo:rustc-link-arg-bin={SETUP_BIN}=-Wl,-Xlink=/manifest:embed");
            println!(
                "cargo:rustc-link-arg-bin={SETUP_BIN}=-Wl,-Xlink=/manifestinput:{manifest_path}"
            );
        }
        _ => {}
    }

    Ok(())
}

/// SayCode patch (PATCHES.md #11): the small library src/saycode_fence.rs carries inside the program. rustc alone
/// builds it, so there is no second crate and no second file to ship.
fn compile_fence_pipes() -> Result<(), String> {
    println!("cargo:rerun-if-changed={FENCE_PIPES}");
    let variable = |name: &str| env::var_os(name).ok_or_else(|| format!("{name} is not set"));
    let mut command = Command::new(variable("RUSTC")?);
    command
        .arg(PathBuf::from(variable("CARGO_MANIFEST_DIR")?).join(FENCE_PIPES))
        .args(["--crate-name", "saycode_fence_pipes"])
        .args(["--crate-type", "cdylib", "--edition", "2021"])
        .args(["-C", "opt-level=s", "-C", "panic=abort"])
        .args(["-C", "strip=symbols", "-C", "target-feature=+crt-static"])
        .arg("--target")
        .arg(variable("TARGET")?)
        .arg("-o")
        .arg(PathBuf::from(variable("OUT_DIR")?).join("saycode_fence_pipes.dll"));
    if let Some(linker) = env::var_os("RUSTC_LINKER") {
        let mut option = std::ffi::OsString::from("linker=");
        option.push(linker);
        command.arg("-C").arg(option);
    }
    let status = command
        .status()
        .map_err(|error| format!("start rustc for {FENCE_PIPES}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("rustc could not compile {FENCE_PIPES}: {status}"))
    }
}
