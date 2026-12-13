//! The native menu (macOS), drawn from a spec the page sends. The page owns the commands: this module knows no id, label or
//! accelerator. The page's items replace the top of the File and View menus each time it sends a spec; a click is sent back as the
//! item's command id and argument (`workbench-menu-command`). Other platforms have no native menu: the page handles the keys.

#[cfg(target_os = "macos")]
mod render;

#[cfg(target_os = "macos")]
pub(crate) use render::{State, build, dispatch};

#[cfg(target_os = "macos")]
#[tauri::command]
pub(crate) async fn workbench_menu_set(
    app: tauri::AppHandle,
    state: tauri::State<'_, State>,
    spec: render::Spec,
) -> Result<(), String> {
    render::set(&app, &state, spec)
}

/// No native menu off macOS: the app's own shortcut handler runs the commands.
#[cfg(not(target_os = "macos"))]
#[tauri::command]
pub(crate) async fn workbench_menu_set() -> Result<(), String> {
    Ok(())
}
