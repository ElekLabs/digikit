//! The DSP baseline in the app: one run at a time off the UI thread, the last result of each module on disk, and its files.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    thread,
};

use dsp_quality::{
    BaselineOptions, Control, Declaration, Format, Look, ReportSet, RunProgress, TestPlan,
};
use serde::Serialize;
use tauri::ipc::Channel;
use tauri_plugin_dialog::DialogExt;

use super::valid_module_id;
use crate::state_dirs::StateDirs;

/// A result file holds its sound: a few MB each.
const FILE_LIMIT: u64 = 64 * 1024 * 1024;

/// The run that is going on.
#[derive(Default)]
pub struct BaselineJob(Mutex<Option<Arc<Control>>>);

impl BaselineJob {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Arc<Control>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, control: Arc<Control>) -> Result<(), String> {
        let mut held = self.lock();
        if held.is_some() {
            return Err("A baseline run is in progress.".into());
        }
        *held = Some(control);
        Ok(())
    }
}

/// The last result of a module, in the folder of the runs.
fn stored(runs: &Path, module: &str) -> PathBuf {
    runs.join("dsp-baseline")
        .join(format!("{}.json", module.replace('/', "__")))
}

fn read_limited(path: &Path) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(FILE_LIMIT + 1).read_to_end(&mut data))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if data.len() as u64 > FILE_LIMIT {
        return Err(format!("{}: the file is too large.", path.display()));
    }
    Ok(data)
}

/// What the app's test files may ask about the module; the UI makes the plans from it.
#[tauri::command]
pub async fn dsp_baseline_declare(module: String, quick: bool) -> Result<Vec<Declaration>, String> {
    if !valid_module_id(&module) {
        return Err("Choose a lowercase module ID in author/name form.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let root = digi_control::runtime_patch::find_root(None)?;
        dsp_quality::declare(&root, &[module], quick)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn run(
    runs: &Path,
    module: &str,
    quick: bool,
    plans: &[TestPlan],
    control: &Control,
) -> Result<String, String> {
    let root = digi_control::runtime_patch::find_root(None)?;
    // a share of the cores: the machine stays usable
    let jobs = thread::available_parallelism().map_or(1, |n| (n.get() / 3).clamp(1, 4));
    let options = BaselineOptions {
        quick,
        modules: 1,
        jobs,
        ..BaselineOptions::default()
    };
    let reports = dsp_quality::run_baseline(&root, &[module.into()], plans, options, control)?;
    let set = ReportSet::new(reports);
    let json = dsp_quality::emit(&set, Format::Json, None, Look::default())?;
    let path = stored(runs, module);
    let folder = path.parent().expect("a stored result has a folder");
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // whole or not at all: the earlier result stays until the new one is written
    let part = path.with_extension("part");
    fs::write(&part, &json)
        .and_then(|()| fs::rename(&part, &path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(json)
}

#[tauri::command]
pub async fn dsp_baseline_run(
    dirs: tauri::State<'_, StateDirs>,
    job: tauri::State<'_, BaselineJob>,
    module: String,
    quick: bool,
    plans: String,
    progress: Channel<RunProgress>,
) -> Result<String, String> {
    if !valid_module_id(&module) {
        return Err("Choose a lowercase module ID in author/name form.".into());
    }
    let plans = dsp_quality::read_plans(plans.as_bytes())?;
    let control = Arc::new(Control::listening(move |step| {
        // a closed window hears nothing; the run goes on to its result
        let _ = progress.send(step);
    }));
    job.start(control.clone())?;
    let runs = dirs.runs();
    let done =
        tauri::async_runtime::spawn_blocking(move || run(&runs, &module, quick, &plans, &control))
            .await
            .map_err(|e| e.to_string());
    *job.lock() = None;
    done?
}

#[tauri::command]
pub fn dsp_baseline_cancel(job: tauri::State<'_, BaselineJob>) {
    if let Some(control) = job.lock().as_ref() {
        control.cancel();
    }
}

/// The stored result of a module, checked.
#[tauri::command]
pub async fn dsp_baseline_load(
    dirs: tauri::State<'_, StateDirs>,
    module: String,
) -> Result<Option<String>, String> {
    if !valid_module_id(&module) {
        return Ok(None);
    }
    let runs = dirs.runs();
    tauri::async_runtime::spawn_blocking(move || {
        let path = stored(&runs, &module);
        if !path.is_file() {
            return Ok(None);
        }
        let data = read_limited(&path)?;
        let set = dsp_quality::read_set(&data)?;
        if !set.reports.iter().any(|report| report.module() == module) {
            return Err(format!("{}: no result of {module}.", path.display()));
        }
        String::from_utf8(data).map(Some).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The digest that a run of `plans` would store now; a result with another one is outdated.
#[tauri::command]
pub async fn dsp_baseline_digest(module: String, plans: String) -> Result<Option<String>, String> {
    if !valid_module_id(&module) {
        return Ok(None);
    }
    let plans = dsp_quality::read_plans(plans.as_bytes())?;
    tauri::async_runtime::spawn_blocking(move || {
        let root = digi_control::runtime_patch::find_root(None)?;
        dsp_quality::source_digest(&root, &module, &plans)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub struct OpenedResult {
    name: String,
    json: String,
}

/// A result file of the user's choice, checked; `None` when the dialog is cancelled.
#[tauri::command]
pub async fn dsp_baseline_open(app: tauri::AppHandle) -> Result<Option<OpenedResult>, String> {
    let dialog = app
        .dialog()
        .file()
        .set_title("Open a DSP result")
        .add_filter("DSP result", &["json"]);
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = dialog.blocking_pick_file().and_then(|p| p.into_path().ok()) else {
            return Ok(None);
        };
        let data = read_limited(&path)?;
        dsp_quality::read_set(&data)?;
        let json = String::from_utf8(data).map_err(|e| e.to_string())?;
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        Ok(Some(OpenedResult { name, json }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Save a shown result as a file; `template` is the report page built with the app. The path, or `None` when cancelled.
#[tauri::command]
pub async fn dsp_baseline_export(
    app: tauri::AppHandle,
    json: String,
    format: String,
    template: Option<String>,
    theme: String,
    palette: String,
    name: String,
) -> Result<Option<String>, String> {
    let format = Format::parse(&format)?;
    tauri::async_runtime::spawn_blocking(move || {
        let set = dsp_quality::read_set(json.as_bytes())?;
        let look = Look {
            theme: &theme,
            palette: &palette,
        };
        let text = dsp_quality::emit(&set, format, template.as_deref(), look)?;
        let dialog = app
            .dialog()
            .file()
            .set_title("Export the DSP result")
            .set_file_name(format!("{name}.{}", format.name()))
            .add_filter(format.name(), &[format.name()]);
        let Some(path) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else {
            return Ok(None);
        };
        fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}
