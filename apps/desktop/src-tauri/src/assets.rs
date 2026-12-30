//! The build outputs the app reads (the wasm modules, the toolchain files, the built services and port files), by one name each. A packaged app
//! bundles them as resources (`tauri.bundle.conf.json`), which are preferred; a run from a checkout reads the build outputs there.
use std::path::{Path, PathBuf};

/// The part of the background build (`tools/nx/wb-assets.mjs`) that makes an asset.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Group {
    App,
    Compiler,
}

/// Each name, where it is in the checkout (the bundled path is the name, relative to the resource folder) and its build group.
const TABLE: [(&str, &str, Group); 12] = [
    (
        "wasm/patchkit.wasm",
        "apps/web/public/patchkit.wasm",
        Group::App,
    ),
    (
        "wasm/dkprof.wasm",
        "apps/web/public/dkprof.wasm",
        Group::App,
    ),
    (
        "wasm/dksample.wasm",
        "apps/web/public/dksample.wasm",
        Group::App,
    ),
    (
        "gcc-wasm/cc1.wasm",
        "dist/gcc-wasm/cc1.wasm",
        Group::Compiler,
    ),
    ("gcc-wasm/as.wasm", "dist/gcc-wasm/as.wasm", Group::Compiler),
    ("gcc-wasm/ld.wasm", "dist/gcc-wasm/ld.wasm", Group::Compiler),
    ("gcc-wasm/nm.wasm", "dist/gcc-wasm/nm.wasm", Group::Compiler),
    (
        "gcc-wasm/objcopy.wasm",
        "dist/gcc-wasm/objcopy.wasm",
        Group::Compiler,
    ),
    (
        "gcc-wasm/toolchain.json",
        "dist/gcc-wasm/toolchain.json",
        Group::Compiler,
    ),
    (
        "gcc-wasm/inputs.bin",
        "dist/gcc-wasm-inputs/inputs.bin",
        Group::Compiler,
    ),
    ("ports", "dist/ports", Group::App),
    // `services/<device>` is not listed: see `lookup`
    ("services", "dist/modules", Group::App),
];

/// The checkout path and group of a name: the table's, or `dist/modules/<device>` for `services/<device>`.
fn lookup(name: &str) -> Option<(String, Group)> {
    if let Some((_, rel, group)) = TABLE.iter().find(|(n, _, _)| *n == name) {
        return (name != "services").then(|| (rel.to_string(), *group));
    }
    let device = name.strip_prefix("services/")?;
    (!device.is_empty()
        && device
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
    .then(|| (format!("{}/{device}", TABLE[11].1), TABLE[11].2))
}

const LOG: &str = "out/native/run/wb-assets.log";

/// The state of one build group.
#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum GroupStatus {
    Ready,
    Building,
    Failed {
        log: &'static str,
    },
    /// Not built, and no build runs or will: the background run does not build the compiler from source.
    Missing,
}

#[derive(serde::Serialize)]
pub struct AssetGroups {
    app: GroupStatus,
    compiler: GroupStatus,
}

/// The start time in `ps -o stat=,lstart=`; none for a zombie, which has ended.
fn start_in_ps(out: &str) -> Option<String> {
    let (stat, start) = out.trim().split_once(char::is_whitespace)?;
    (!stat.starts_with('Z')).then(|| start.trim().to_string())
}

/// When the process started, as `ps` says it; none when it does not run.
fn started(pid: u64) -> Option<String> {
    let out = std::process::Command::new("ps")
        .args(["-o", "stat=,lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    start_in_ps(&String::from_utf8_lossy(&out.stdout))
}

/// Whether the process of `{"pid", "started"}` runs: the same pid with the same start time.
fn runs(process: &serde_json::Value) -> bool {
    process["pid"]
        .as_u64()
        .and_then(started)
        .is_some_and(|s| Some(s.as_str()) == process["started"].as_str())
}

/// The group's state file (written by `tools/nx/wb-assets.mjs` alone). `building` counts only while its builder or its build process runs.
fn group_status(checkout: &Path, group: Group) -> GroupStatus {
    let name = match group {
        Group::App => "app",
        Group::Compiler => "compiler",
    };
    let file = checkout.join(format!("out/native/run/wb-assets-{name}.json"));
    let Some(state) = std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
    else {
        return GroupStatus::Ready;
    };
    match state["state"].as_str() {
        Some("failed") => GroupStatus::Failed { log: LOG },
        Some("missing") => GroupStatus::Missing,
        Some("building") if runs(&state) || runs(&state["child"]) => GroupStatus::Building,
        _ => GroupStatus::Ready,
    }
}

pub struct Assets {
    bundled: Option<PathBuf>,
    checkout: Option<PathBuf>,
}

impl Assets {
    pub fn new(bundled: Option<PathBuf>, checkout: Option<PathBuf>) -> Self {
        Self { bundled, checkout }
    }

    /// The app's resource folder and the checkout the app runs from, where there are such.
    pub fn of<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Self {
        use tauri::Manager;
        Self::new(
            app.path().resource_dir().ok(),
            digi_control::runtime_patch::find_root(None).ok(),
        )
    }

    /// The path of a file asset (`wasm/patchkit.wasm`, `gcc-wasm/cc1.wasm`, ...).
    pub fn file(&self, name: &str) -> Result<PathBuf, String> {
        self.resolve(name, false)
    }

    /// The path of a folder asset (`services/<device>`, `ports`).
    pub fn dir(&self, name: &str) -> Result<PathBuf, String> {
        self.resolve(name, true)
    }

    /// The state of the checkout's asset build (all ready without a checkout): a missing file of a building group is not absent, only not built yet.
    pub fn status(&self) -> AssetGroups {
        let of = |group| {
            self.checkout
                .as_deref()
                .map_or(GroupStatus::Ready, |c| group_status(c, group))
        };
        AssetGroups {
            app: of(Group::App),
            compiler: of(Group::Compiler),
        }
    }

    fn resolve(&self, name: &str, dir: bool) -> Result<PathBuf, String> {
        let (in_checkout, group) = lookup(name).ok_or_else(|| format!("not an asset: {name:?}"))?;
        let exists = |p: &Path| if dir { p.is_dir() } else { p.is_file() };
        if let Some(bundled) = self.bundled.as_ref().map(|b| b.join(name))
            && exists(&bundled)
        {
            return Ok(bundled);
        }
        let Some(checkout) = &self.checkout else {
            return Err(format!(
                "{name}: not bundled with the app and no checkout to read it from"
            ));
        };
        let status = group_status(checkout, group);
        if status == GroupStatus::Building {
            return Err(format!(
                "Workbench assets are still building (see {LOG}); try again when it finishes."
            ));
        }
        let hint = match group {
            Group::Compiler => "mise run wb:compiler",
            Group::App => "mise run wb:assets",
        };
        let path = checkout.join(in_checkout);
        // a `missing` group has no usable build: what is on disk is left over from another, and is not served
        if status != GroupStatus::Missing && exists(&path) {
            return Ok(path);
        }
        if let GroupStatus::Failed { log } = status {
            return Err(format!("{name}: the asset build failed, see {log}"));
        }
        Err(format!("{name}: not built (build it: {hint})"))
    }
}

#[cfg(test)]
mod tests;
