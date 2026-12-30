//! The pinned toolchains, found under `out/tools/` (tools/patchkit/pk_toolchains.py installs them), and child processes.

use crate::error::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// tools/patchkit/toolchain/pins.toml: the pins and the shared include directories.
const PINS_TOML: &str = include_str!("../../../../tools/patchkit/toolchain/pins.toml");
/// The Rust target of the ColdFire build (hashed into the source hash of a crate).
pub const RUST_TARGET_JSON: &[u8] =
    include_bytes!("../../../../tools/patchkit/toolchain/m68k-cf-none-elf-a2.json");
pub const RUST_TARGET_NAME: &str = "m68k-cf-none-elf-a2.json";

pub const CFLAGS: [&str; 16] = [
    "-mcpu=54418",
    "-std=c11",
    "-Os",
    "-ffreestanding",
    "-fno-builtin",
    "-nostdlib",
    "-fno-pic",
    "-fno-pie",
    "-ffunction-sections",
    "-fdata-sections",
    "-fno-asynchronous-unwind-tables",
    "-fno-unwind-tables",
    "-fno-stack-protector",
    "-Wall",
    "-Wextra",
    "-Werror",
];
/// Added to [`CFLAGS`] in the side build of `patchkit lines` only (the shipped objects never carry them): the gcc counterpart of clang's
/// `-gline-tables-only`, the line number tables without type or variable information.
pub const LINES_CFLAGS: [&str; 1] = ["-g1"];
pub const ASFLAGS: [&str; 1] = ["-mcpu=54418"];
pub const LIBGCC_CF_NAME: &str = "libgcc-cf54418.a";

#[derive(Deserialize)]
pub struct Pins {
    pub rust_nightly: String,
    pub cg_rev: String,
    pub gcc_jit_rev: String,
    include: IncludeDirs,
}

#[derive(Deserialize)]
struct IncludeDirs {
    cf: Vec<String>,
    sharc: Vec<String>,
}

pub fn pins() -> &'static Pins {
    static P: OnceLock<Pins> = OnceLock::new();
    P.get_or_init(|| toml::from_str(PINS_TOML).expect("tools/patchkit/toolchain/pins.toml"))
}

/// The directories of the module-independent include path, relative to the repository root.
pub fn global_include_dirs(cf: bool) -> &'static [String] {
    if cf {
        &pins().include.cf
    } else {
        &pins().include.sharc
    }
}

/// The repository: where the tools and the caches are.
pub struct Env {
    pub root: PathBuf,
    /// `out/tools`, resolved (a lane's `out/` is a link to the main tree's).
    pub tools: PathBuf,
    /// Build defines (`DK_TRACE`): `-D` for the C sources, `#ifdef` names for the SHARC+ sources. They are part of the object's cache key.
    pub defines: Vec<String>,
    version: OnceLock<std::result::Result<Vec<(String, String)>, String>>,
}

/// The Rust triple of this host, for the hosts the toolchain builds on.
fn host_triple() -> Option<&'static str> {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("aarch64-apple-darwin")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("x86_64-apple-darwin")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("x86_64-unknown-linux-gnu")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("aarch64-unknown-linux-gnu")
    } else {
        None
    }
}

pub fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

impl Env {
    pub fn new(root: &Path) -> Env {
        let root = canon(root);
        let tools = canon(&root.join("out/tools"));
        Env {
            root,
            tools,
            defines: vec![],
            version: OnceLock::new(),
        }
    }

    /// The same environment building with `defines`.
    pub fn with_defines(mut self, defines: &[String]) -> Env {
        self.defines = defines.to_vec();
        self
    }

    pub fn m68k_prefix(&self) -> PathBuf {
        self.tools.join("m68k-elf")
    }

    pub fn m68k(&self, name: &str) -> Result<PathBuf> {
        let p = self
            .m68k_prefix()
            .join("bin")
            .join(format!("m68k-elf-{name}"));
        if p.exists() {
            Ok(p)
        } else {
            Err(err!(
                "m68k-elf toolchain not installed (uv run python -m tools.patchkit.pk_toolchains m68k)"
            ))
        }
    }

    /// For tests that need the m68k toolchain: true when it is installed. When it is missing this prints `SKIP` and returns
    /// false, except with `DIGI_REQUIRE_TOOLCHAINS=1` (the Nx gate), where it panics.
    pub fn m68k_or_skip(&self) -> bool {
        if self.m68k("gcc").is_ok() {
            return true;
        }
        let install = "uv run python -m tools.patchkit.pk_toolchains m68k";
        if std::env::var("DIGI_REQUIRE_TOOLCHAINS").as_deref() == Ok("1") {
            panic!(
                "the m68k toolchain is missing at {}: run {install}",
                self.m68k_prefix().display()
            );
        }
        patchkit_firmware::test_input::skip(&format!("the m68k-elf toolchain ({install})"));
        false
    }

    /// [`Env::codegen_gcc_ready`] for tests: a toolchain that is not built is a skip (`test_input::skip`).
    pub fn codegen_gcc_or_skip(&self) -> bool {
        let ready = self.codegen_gcc_ready();
        if !ready {
            patchkit_firmware::test_input::skip(
                "the codegen-gcc back end (uv run python -m tools.patchkit.pk_toolchains codegen-gcc)",
            );
        }
        ready
    }

    pub fn libgcc_cf(&self) -> Option<PathBuf> {
        let p = self.m68k_prefix().join("lib").join(LIBGCC_CF_NAME);
        p.exists().then_some(p)
    }

    pub fn cg_dir(&self) -> PathBuf {
        self.tools.join("codegen-gcc")
    }

    pub fn codegen_backend(&self) -> PathBuf {
        // the back end is a shared library: .dylib on macOS, .so on Linux (pk_toolchains.codegen_gcc_backend)
        let lib = if cfg!(target_os = "macos") {
            "librustc_codegen_gcc.dylib"
        } else {
            "librustc_codegen_gcc.so"
        };
        self.cg_dir()
            .join("rustc_codegen_gcc/target/debug")
            .join(lib)
    }

    pub fn codegen_gcc_ready(&self) -> bool {
        self.codegen_backend().exists()
            && self.cg_dir().join("jitlib/libgccjit.so").exists()
            && self.m68k_prefix().join("bin/m68k-elf-as").exists()
    }

    /// Environment for the pinned nightly Cargo with the GCC back end for -mcpu=54418.
    pub fn codegen_gcc_env(&self, extra_rustflags: &str) -> Vec<(String, String)> {
        // The native gate pins stable compiler paths. Let the explicit nightly invocation select
        // its own compiler and documentation tool instead of inheriting those overrides.
        let mut env: Vec<(String, String)> = std::env::vars()
            .filter(|(k, _)| !matches!(k.as_str(), "RUSTUP_TOOLCHAIN" | "RUSTC" | "RUSTDOC"))
            .collect();
        let path = std::env::var("PATH").unwrap_or_default();
        let new_path = format!("{}:{path}", self.m68k_prefix().join("bin").display());
        let flags = format!(
            "-Zcodegen-backend={} -Cllvm-args=-mcpu=54418 -Cpanic=abort {extra_rustflags}",
            self.codegen_backend().display()
        );
        let set = |env: &mut Vec<(String, String)>, k: &str, v: String| {
            env.retain(|(a, _)| a != k);
            env.push((k.into(), v));
        };
        set(&mut env, "PATH", new_path);
        // libgccjit runs its built-in gcc driver to assemble, and the driver holds the absolute `--with-as` path of
        // the install. COMPILER_PATH lets it find `as` in the m68k-elf tooldir, so out/tools still works after a move.
        set(
            &mut env,
            "COMPILER_PATH",
            self.m68k_prefix()
                .join("m68k-elf/bin")
                .display()
                .to_string(),
        );
        set(
            &mut env,
            "CG_GCCJIT_LIBRARY_PATH",
            self.cg_dir()
                .join("jitlib/libgccjit.so")
                .display()
                .to_string(),
        );
        // The host's `cc` reads COMPILER_PATH too and would link the host build scripts with the m68k `ld`: they link through a
        // wrapper that drops it (`out/tools/host-cc`, the one tools/patchkit/pk_toolchains.py writes).
        if let (Some(host), Some(cc)) = (host_triple(), self.host_linker()) {
            set(
                &mut env,
                &format!("CARGO_TARGET_{}_LINKER", host.to_uppercase().replace('-', "_")),
                cc.display().to_string(),
            );
        }
        set(&mut env, "RUSTFLAGS", flags.trim().to_string());
        // kache keys a compile through the backend by the dylib's content, not by the libgccjit and
        // assembler it loads. KACHE_KEY_ENV_VARS (tools/devtools/kache_env.sh) names this variable, so a
        // changed libgccjit or m68k assembler is a new key.
        set(
            &mut env,
            "DK_CODEGEN_TOOLCHAIN_SHA256",
            self.codegen_runtime_sha256(),
        );
        env
    }

    /// `out/tools/host-cc`: `cc` without COMPILER_PATH, written when missing; None when it cannot be written.
    fn host_linker(&self) -> Option<PathBuf> {
        let path = self.tools.join("host-cc");
        let text = "#!/bin/sh\nunset COMPILER_PATH\nexec cc \"$@\"\n";
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
            std::fs::create_dir_all(&self.tools).ok()?;
            std::fs::write(&path, text).ok()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).ok()?;
            }
        }
        Some(path)
    }

    /// Digest of the libraries and tools the GCC back end loads at run time (libgccjit, the m68k assembler).
    fn codegen_runtime_sha256(&self) -> String {
        static DIGEST: OnceLock<String> = OnceLock::new();
        DIGEST
            .get_or_init(|| {
                use sha2::{Digest, Sha256};
                let mut h = Sha256::new();
                for p in [
                    self.cg_dir().join("jitlib/libgccjit.so"),
                    self.m68k_prefix().join("bin/m68k-elf-as"),
                ] {
                    h.update(std::fs::read(&p).unwrap_or_default());
                }
                format!("{:x}", h.finalize())
            })
            .clone()
    }

    /// `gcc`, `as` and `ld` version lines and the CFLAGS: the `toolchain` record of a C or assembly object.
    pub fn toolchain_version(&self) -> Result<Vec<(String, String)>> {
        self.version
            .get_or_init(|| {
                let mut out = vec![];
                for n in ["gcc", "as", "ld"] {
                    let p = self.m68k(n).map_err(|e| e.0)?;
                    let o = Command::new(&p)
                        .arg("--version")
                        .output()
                        .map_err(|e| format!("{}: {e}", p.display()))?;
                    let text = String::from_utf8_lossy(&o.stdout);
                    let line = text
                        .lines()
                        .next()
                        .ok_or_else(|| format!("{}: no version", p.display()))?;
                    out.push((n.to_string(), line.to_string()));
                }
                out.push(("cflags".into(), CFLAGS.join(" ")));
                Ok(out)
            })
            .clone()
            .map_err(Error)
    }

    /// The same record as one string, which the source hash covers.
    pub fn toolchain_id(&self) -> Result<String> {
        let v = self.toolchain_version()?;
        Ok(v.iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("\n"))
    }
}

pub struct Ran {
    pub stdout: String,
    pub stderr: String,
}

/// Run a child process; fails with its output when it exits non-zero.
pub fn run(prog: &Path, args: &[String], cwd: Option<&Path>) -> Result<Ran> {
    let mut c = Command::new(prog);
    c.args(args);
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let o = c.output().map_err(|e| err!("{}: {e}", prog.display()))?;
    let r = Ran {
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    };
    if !o.status.success() {
        return Err(err!(
            "{} failed:\n{}{}",
            prog.file_name()
                .map(|n| n.to_string_lossy())
                .unwrap_or_default(),
            r.stdout,
            r.stderr
        ));
    }
    Ok(r)
}

pub fn strs<S: AsRef<str>>(a: &[S]) -> Vec<String> {
    a.iter().map(|s| s.as_ref().to_string()).collect()
}

/// A directory removed on drop.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new(prefix: &str) -> Result<TempDir> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let p = std::env::temp_dir().join(format!(
            "{prefix}{}-{}-{nanos}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).map_err(|e| err!("{}: {e}", p.display()))?;
        Ok(TempDir(canon(&p)))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn read(p: &Path) -> Result<Vec<u8>> {
    std::fs::read(p).map_err(|e| err!("{}: {e}", p.display()))
}

pub fn read_text(p: &Path) -> Result<String> {
    std::fs::read_to_string(p).map_err(|e| err!("{}: {e}", p.display()))
}
