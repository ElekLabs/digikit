//! The development action that trains the PGO profile: it runs `wb pgo train` (tools/devtools/wb_pgo.mjs, the one trainer) in the checkout and
//! streams its output lines to the page. The running app keeps the build it started with; the next `mise run wb` picks up the new profile.
//! Only a debug build trains (a packaged app has no checkout), and only one training runs at a time.
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::Channel;

/// The training targets of `wb pgo train --device`.
const DEVICES: [&str; 4] = ["dn2", "dt2", "both", "all"];

/// Whether a training is running.
#[derive(Default)]
pub struct Training(AtomicBool);

impl Training {
    /// Take the single place; false when a training already runs.
    fn begin(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    fn end(&self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The arguments of `node` for a training of `device`.
fn arguments(device: &str) -> Result<Vec<String>, String> {
    if !DEVICES.contains(&device) {
        return Err(format!("device is one of {}", DEVICES.join(", ")));
    }
    Ok(
        ["tools/devtools/wb.mjs", "pgo", "train", "--device", device]
            .map(String::from)
            .into(),
    )
}

fn pipe(
    reader: impl std::io::Read + Send + 'static,
    lines: Channel<String>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            if lines.send(line).is_err() {
                break;
            }
        }
    })
}

/// Train the PGO profile of `device` (`dn2`, `dt2`, `both` or `all`); the exit status of `wb pgo train`. Its output lines arrive on `lines`.
#[tauri::command]
pub async fn dev_pgo_train(
    training: tauri::State<'_, Training>,
    device: String,
    lines: Channel<String>,
) -> Result<i32, String> {
    if !cfg!(debug_assertions) {
        return Err(
            "Training the PGO profile is a development action: run it from a checkout.".into(),
        );
    }
    let arguments = arguments(&device)?;
    if !training.begin() {
        return Err("A PGO training is already running.".into());
    }
    let done = tauri::async_runtime::spawn_blocking(move || {
        let root = digi_control::runtime_patch::find_root(None)?;
        let mut child = Command::new("node")
            .args(&arguments)
            .current_dir(&root)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("node: {e}"))?;
        let readers = [
            child.stdout.take().map(|out| pipe(out, lines.clone())),
            child.stderr.take().map(|err| pipe(err, lines.clone())),
        ];
        let status = child.wait().map_err(|e| e.to_string())?;
        for reader in readers.into_iter().flatten() {
            let _ = reader.join();
        }
        Ok::<i32, String>(status.code().unwrap_or(-1))
    })
    .await
    .map_err(|e| e.to_string())?;
    training.end();
    done
}

#[cfg(test)]
mod tests;
