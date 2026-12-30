//! The files of the WebAssembly module toolchain, for the page's compile worker: `gcc-wasm/*` and `gcc-wasm/inputs.bin` of the `Assets`, by name. Only
//! the names the assets list under `gcc-wasm/` are served; the files are build products, not in the repository.
use crate::assets::{AssetGroups, Assets};

/// The state of the background asset build, by group: the page waits for a building group instead of failing.
#[tauri::command(async)]
pub fn asset_status<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> AssetGroups {
    Assets::of(&app).status()
}

/// One toolchain file as raw bytes.
#[tauri::command]
pub async fn toolchain_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    name: String,
) -> Result<tauri::ipc::Response, String> {
    let assets = Assets::of(&app);
    tauri::async_runtime::spawn_blocking(move || {
        let path = assets.file(&format!("gcc-wasm/{name}"))?;
        std::fs::read(&path)
            .map(tauri::ipc::Response::new)
            .map_err(|e| format!("{}: {e}", path.display()))
    })
    .await
    .map_err(|e| e.to_string())?
}
