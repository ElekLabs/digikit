use super::super::document::problem;
use super::blocking::run;
use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub(crate) async fn workspace_pick(
    app: AppHandle,
    kind: String,
    name: Option<String>,
) -> Result<Option<PathBuf>, String> {
    let dialog = app.dialog().file();
    let pick = match kind.as_str() {
        "open" => {
            run(move || {
                Ok(dialog
                    .set_title("Open Workbench workspace.json")
                    .add_filter("Workspace", &["json"])
                    .blocking_pick_file())
            })
            .await?
        }
        "image" => {
            run(move || {
                Ok(dialog
                    .set_title("Choose card image")
                    .add_filter("Card image", &["img"])
                    .blocking_pick_file())
            })
            .await?
        }
        "folder" => {
            run(move || {
                Ok(dialog
                    .set_title("Choose +Drive folder")
                    .blocking_pick_folder())
            })
            .await?
        }
        "export" => {
            let name = name
                .unwrap_or_else(|| "Card".into())
                .replace(['/', '\\', ':'], "-");
            run(move || {
                Ok(dialog
                    .set_title("Export card image")
                    .add_filter("Card image", &["img"])
                    .set_file_name(name)
                    .blocking_save_file())
            })
            .await?
        }
        "save" => {
            let name = name
                .unwrap_or_else(|| "Untitled Workspace".into())
                .replace(['/', '\\', ':'], "-");
            let mut dialog = dialog
                .set_title("Create workspace folder")
                .set_file_name(name);
            if let Ok(music) = app.path().audio_dir() {
                // the folder of the older name keeps being the start folder until the new one exists
                let dir = music.join("Digikit Workspaces");
                let dir = if !dir.exists() && music.join("Digikit Sessions").is_dir() {
                    music.join("Digikit Sessions")
                } else {
                    dir
                };
                if fs::create_dir_all(&dir).is_ok() {
                    dialog = dialog.set_directory(dir);
                }
            }
            run(move || Ok(dialog.blocking_save_file())).await?
        }
        _ => return Err("unknown workspace picker".into()),
    };
    pick.map(|p| p.into_path().map_err(problem)).transpose()
}
